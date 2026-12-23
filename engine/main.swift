// goxlr-route: the audio engine inside GoXLR Split.
//
// Per-app routing, the way Windows offers it and macOS does not: catch one
// app's sound with a CoreAudio process tap (which also mutes the original),
// and play it on the GoXLR channel pair the user picked.
//
//   goxlr-route apps [--no-icon id,...] [bundle id ...]
//                                      print the running apps that use sound, plus the named
//                                      apps whether running or not, as JSON, and exit. Apps
//                                      after --no-icon come without their icon: the caller has it.
//   goxlr-route info <path to .app>    print that one app, as JSON, and exit
//   goxlr-route run    read {"rules":[...]} and {"meters":true} lines on stdin,
//                      and {"output":"<device uid>"} before the Mac's output moves there: answered
//                      with {"ready":"<device uid>"} once the routes wait on that device.
//                      write {"rules":[...]} state lines and {"levels":[...]} meter lines on stdout.
//                      While an app reads Chat Mic (GoXLR), also feed it the GoXLR's Chat Mic.
//
// `run` exits when stdin closes, so it can never outlive the app that started
// it. Its taps and devices are private to this process and vanish with it,
// which un-mutes every app.

import AppKit
import CoreAudio
import Foundation

let goxlrMarker = "TC-Helicon:GoXLR"
let ourPrefix = "goxlr-fix::"
let systemObject = AudioObjectID(kAudioObjectSystemObject)

// MARK: - CoreAudio helpers

func address(_ selector: AudioObjectPropertySelector,
             _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}

func objectList(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector,
                _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> [AudioObjectID] {
    var addr = address(selector, scope)
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(object, &addr, 0, nil, &size) == 0, size > 0 else { return [] }
    var ids = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(object, &addr, 0, nil, &size, &ids) == 0 else { return [] }
    return ids
}

func stringProperty(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector) -> String? {
    var addr = address(selector)
    var value: Unmanaged<CFString>?
    var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    guard AudioObjectGetPropertyData(object, &addr, 0, nil, &size, &value) == 0 else { return nil }
    return value?.takeRetainedValue() as String?
}

/// The physical GoXLR, not one of the split devices that wrap it. Right after an unplug it can
/// still be in the device list for a moment while no longer alive: that counts as gone.
func goxlrUID() -> String? {
    for device in objectList(systemObject, kAudioHardwarePropertyDevices) {
        guard let uid = stringProperty(device, kAudioDevicePropertyDeviceUID),
              uid.contains(goxlrMarker), !uid.hasPrefix(ourPrefix) else { continue }
        return isAlive(device) ? uid : nil
    }
    return nil
}

func isAlive(_ device: AudioObjectID) -> Bool {
    var addr = address(kAudioDevicePropertyDeviceIsAlive)
    var alive: UInt32 = 0
    var size = UInt32(MemoryLayout<UInt32>.size)
    return AudioObjectGetPropertyData(device, &addr, 0, nil, &size, &alive) == 0 && alive != 0
}

/// Plugging the GoXLR in changes the device list several times in a row. Nothing is built on it
/// until the list has been quiet this long, so no device is made on a GoXLR that is still appearing.
let goxlrSettle = 0.5

/// Whether the GoXLR is there and settled enough to build on.
final class GoXLRPresence {
    private var present = goxlrUID() != nil
    private var settledAt = DispatchTime.now()

    /// Call on every device list change. Returns true when the GoXLR is gone.
    func deviceListChanged() -> Bool {
        let now = goxlrUID() != nil
        // Any change while it arrives starts the wait again.
        if now, !present || settling { settledAt = .now() + goxlrSettle }
        present = now
        return !now
    }

    var settling: Bool { present && DispatchTime.now() < settledAt }
    var settledTime: DispatchTime { settledAt }

    /// The GoXLR to build on, or nil while it is gone or still settling.
    var usableUID: String? { settling ? nil : goxlrUID() }
}

func deviceID(forUID uid: String) -> AudioObjectID? {
    objectList(systemObject, kAudioHardwarePropertyDevices)
        .first { stringProperty($0, kAudioDevicePropertyDeviceUID) == uid }
}

// MARK: - Which processes belong to which app

struct AudioProcess {
    let object: AudioObjectID
    let bundleID: String
    let pid: pid_t
}

/// CoreAudio's process objects: every process that has touched audio.
func audioProcesses() -> [AudioProcess] {
    objectList(systemObject, kAudioHardwarePropertyProcessObjectList).compactMap { object in
        guard let id = stringProperty(object, kAudioProcessPropertyBundleID), !id.isEmpty else { return nil }
        var pid: pid_t = 0
        var size = UInt32(MemoryLayout<pid_t>.size)
        var addr = address(kAudioProcessPropertyPID)
        AudioObjectGetPropertyData(object, &addr, 0, nil, &size, &pid)
        return AudioProcess(object: object, bundleID: id, pid: pid)
    }
}

/// The process macOS holds responsible for another one. Safari's sound comes from
/// com.apple.WebKit.GPU, whose ID says nothing about Safari, but macOS knows Safari
/// answers for it. Not a public API; it has been in libSystem for many releases.
@_silgen_name("responsibility_get_pid_responsible_for_pid")
func responsiblePID(for pid: pid_t) -> pid_t

func isPlaying(_ process: AudioProcess) -> Bool {
    var running: UInt32 = 0
    var size = UInt32(MemoryLayout<UInt32>.size)
    var addr = address(kAudioProcessPropertyIsRunningOutput)
    return AudioObjectGetPropertyData(process.object, &addr, 0, nil, &size, &running) == 0 && running != 0
}

func isUsingMic(_ process: AudioProcess) -> Bool {
    var running: UInt32 = 0
    var size = UInt32(MemoryLayout<UInt32>.size)
    var addr = address(kAudioProcessPropertyIsRunningInput)
    return AudioObjectGetPropertyData(process.object, &addr, 0, nil, &size, &running) == 0 && running != 0
}

func category(ofAppAt url: URL?) -> String? {
    guard let url, let bundle = Bundle(url: url) else { return nil }
    let value = bundle.object(forInfoDictionaryKey: "LSApplicationCategoryType") as? String
    return value?.isEmpty == false ? value : nil
}

func pids(ofApp bundleID: String) -> [pid_t] {
    NSRunningApplication.runningApplications(withBundleIdentifier: bundleID).map(\.processIdentifier)
}

/// An app's sound often comes from a helper. A process belongs to an app when its ID
/// is the app's ID or starts with it and a dot (com.spotify.client.helper), or when
/// macOS holds the app responsible for it.
func belongs(_ process: AudioProcess, to appBundleID: String, appPIDs: [pid_t]) -> Bool {
    if process.bundleID == appBundleID || process.bundleID.hasPrefix(appBundleID + ".") { return true }
    return process.pid > 0 && appPIDs.contains(responsiblePID(for: process.pid))
}

struct AppInfo: Codable {
    let bundleId: String
    let name: String
    let running: Bool
    /// True while one of its processes is sending sound to a device right now.
    let playing: Bool
    /// True while one of its processes has a microphone open. Sound out plus mic in is a call.
    let usingMic: Bool
    /// What the app says it is: its LSApplicationCategoryType, such as public.app-category.music.
    let category: String?
    /// A small PNG, base64 encoded, so the window can show the app's real icon.
    let icon: String?
}

let iconPixels = 64

func iconPNG(_ image: NSImage?) -> String? {
    guard let image,
          let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: iconPixels, pixelsHigh: iconPixels,
                                        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
    bitmap.size = NSSize(width: iconPixels, height: iconPixels)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    image.draw(in: NSRect(x: 0, y: 0, width: iconPixels, height: iconPixels))
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])?.base64EncodedString()
}

/// Bundle IDs whose icon the caller already holds. Drawing icons is most of the cost of a scan.
var iconless: Set<String> = []

func appInfo(at url: URL, running: Bool) -> AppInfo? {
    guard let bundle = Bundle(url: url), let id = bundle.bundleIdentifier else { return nil }
    let name = bundle.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String
        ?? bundle.object(forInfoDictionaryKey: "CFBundleName") as? String
        ?? url.deletingPathExtension().lastPathComponent
    return AppInfo(bundleId: id, name: name, running: running, playing: false, usingMic: false,
                   category: category(ofAppAt: url),
                   icon: iconless.contains(id) ? nil : iconPNG(NSWorkspace.shared.icon(forFile: url.path)))
}

/// Running apps that use sound, then `alsoWanted` (the routed apps) even when they are not running.
func appsUsingSound(alsoWanted: [String]) -> [AppInfo] {
    let processes = audioProcesses()
    let own = Bundle.main.bundleIdentifier
    let runningApps = NSWorkspace.shared.runningApplications.filter { $0.activationPolicy == .regular }
    var result: [AppInfo] = runningApps.compactMap { app in
        guard let id = app.bundleIdentifier, id != own, let name = app.localizedName else { return nil }
        let owned = processes.filter { belongs($0, to: id, appPIDs: [app.processIdentifier]) }
        guard alsoWanted.contains(id) || !owned.isEmpty else { return nil }
        return AppInfo(bundleId: id, name: name, running: true, playing: owned.contains(where: isPlaying),
                       usingMic: owned.contains(where: isUsingMic), category: category(ofAppAt: app.bundleURL),
                       icon: iconless.contains(id) ? nil : iconPNG(app.icon))
    }
    for id in alsoWanted where !result.contains(where: { $0.bundleId == id }) {
        if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id),
           let info = appInfo(at: url, running: false) {
            result.append(info)
        }
    }
    return result.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
}

struct PlaybackTarget: Equatable {
    let uid: String
    let left: Int
    let right: Int
}

/// The stereo pair an app playing "stereo" into this device lands on.
func playbackTarget(on device: AudioObjectID) -> PlaybackTarget? {
    guard let uid = stringProperty(device, kAudioDevicePropertyDeviceUID) else { return nil }
    var pair: [UInt32] = [1, 2]
    var size = UInt32(MemoryLayout<UInt32>.size * 2)
    var addr = address(kAudioDevicePropertyPreferredChannelsForStereo, kAudioObjectPropertyScopeOutput)
    AudioObjectGetPropertyData(device, &addr, 0, nil, &size, &pair)
    return PlaybackTarget(uid: uid, left: Int(pair[0]), right: Int(pair[1]))
}

/// The device an app is playing to, and the stereo pair it lands on there (1-based).
/// An app playing "stereo" into System (GoXLR) is really writing channels 1-2 of ten.
func playbackTarget(of processes: [AudioObjectID]) -> PlaybackTarget? {
    for process in processes {
        if let device = objectList(process, kAudioProcessPropertyDevices, kAudioObjectPropertyScopeOutput).first,
           let target = playbackTarget(on: device) { return target }
    }
    return nil
}

/// Where an app with no output yet will play: the Mac's default output.
func defaultPlaybackTarget() -> PlaybackTarget? {
    var addr = address(kAudioHardwarePropertyDefaultOutputDevice)
    var device = AudioObjectID(kAudioObjectUnknown)
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(systemObject, &addr, 0, nil, &size, &device) == 0,
          device != kAudioObjectUnknown else { return nil }
    return playbackTarget(on: device)
}

/// Sound sent here ends up on the GoXLR: the GoXLR itself or one of the split devices that wrap it.
func reachesGoXLR(_ uid: String, goxlrUID: String) -> Bool {
    uid == goxlrUID || uid.hasPrefix(ourPrefix)
}

/// Turns streams of one IO callback on or off. A stream that is off is never read from the
/// hardware, so the GoXLR's 23 inputs cost nothing and the Mac does not count us as using the mic.
func setStreamUsage(_ device: AudioObjectID, _ proc: AudioDeviceIOProcID, scope: AudioObjectPropertyScope, on: [Bool]) {
    guard !on.isEmpty else { return }
    let flagsOffset = MemoryLayout<AudioHardwareIOProcStreamUsage>.offset(of: \.mStreamIsOn) ?? 16
    let size = flagsOffset + on.count * MemoryLayout<UInt32>.size
    let raw = UnsafeMutableRawPointer.allocate(byteCount: max(size, MemoryLayout<AudioHardwareIOProcStreamUsage>.size),
                                               alignment: MemoryLayout<AudioHardwareIOProcStreamUsage>.alignment)
    defer { raw.deallocate() }
    let usage = raw.bindMemory(to: AudioHardwareIOProcStreamUsage.self, capacity: 1)
    usage.pointee.mIOProc = unsafeBitCast(proc, to: UnsafeMutableRawPointer.self)
    usage.pointee.mNumberStreams = UInt32(on.count)
    let flags = (raw + flagsOffset).assumingMemoryBound(to: UInt32.self)
    for (i, isOn) in on.enumerated() { flags[i] = isOn ? 1 : 0 }
    var addr = address(kAudioDevicePropertyIOProcStreamUsage, scope)
    AudioObjectSetPropertyData(device, &addr, 0, nil, UInt32(size), raw)
}

// MARK: - Diagnostics

/// Touch this file, change a route, and the engine measures itself for a few
/// seconds: counters, buffer layout, a capture of what the tap delivered, and what
/// the GoXLR sent back on that channel. Written to /tmp/goxlr-*-<bundle id>.*
let debugFlag = "/tmp/goxlr-route-debug"
let debugSeconds = 5
let debugRate = 48000

final class Probe {
    // [0] callbacks  [1] tap frames  [2] output frames  [3] callbacks where they differ
    // [4] input buffer count  [5] tap channels  [6] callbacks with an all-zero tap  [7] captured frames
    // [8...] channels and bytes of the first eight input buffers, [24...] of the first four output buffers
    let counters = UnsafeMutablePointer<Int64>.allocate(capacity: 40)
    let capacity = debugSeconds * debugRate
    let capture: UnsafeMutablePointer<Float>
    /// What the GoXLR reports back on the routed channel, for measuring the delay.
    let loopback: UnsafeMutablePointer<Float>

    init() {
        counters.initialize(repeating: 0, count: 40)
        capture = .allocate(capacity: capacity * 2)
        capture.initialize(repeating: 0, count: capacity * 2)
        loopback = .allocate(capacity: capacity)
        loopback.initialize(repeating: 0, count: capacity)
    }

    func report(_ rule: Rule, tapFormat: String, streams: Int, source: String) {
        let c = counters
        var lines = [
            "rule \(rule.bundleId) -> \(rule.left)-\(rule.right)",
            "tap format: \(tapFormat)",
            "source: \(source)",
            "goxlr input streams counted: \(streams)",
            "callbacks \(c[0])  tap frames \(c[1])  output frames \(c[2])  size mismatches \(c[3])",
            "input buffers \(c[4])  tap channels \(c[5])  all-zero tap callbacks \(c[6])  captured frames \(c[7])",
        ]
        for i in 0..<8 where c[8 + i * 2] > 0 { lines.append("  in[\(i)]  channels \(c[8 + i * 2])  bytes \(c[9 + i * 2])") }
        for i in 0..<4 where c[24 + i * 2] > 0 { lines.append("  out[\(i)] channels \(c[24 + i * 2])  bytes \(c[25 + i * 2])") }
        try? lines.joined(separator: "\n").write(toFile: "/tmp/goxlr-route-stats-\(rule.bundleId).txt", atomically: true, encoding: .utf8)
        let data = Data(bytes: capture, count: Int(c[7]) * 2 * MemoryLayout<Float>.size)
        try? data.write(to: URL(fileURLWithPath: "/tmp/goxlr-tap-\(rule.bundleId).f32"))
        let back = Data(bytes: loopback, count: Int(c[7]) * MemoryLayout<Float>.size)
        try? back.write(to: URL(fileURLWithPath: "/tmp/goxlr-loopback-\(rule.bundleId).f32"))
    }
}

// MARK: - One routed app

struct Rule: Codable, Equatable {
    let bundleId: String
    /// 1-based channel numbers on the GoXLR, as its own channel names count them.
    let left: Int
    let right: Int
}

struct RouteError: Error {
    let message: String
}

/// How long a new route may take to catch an app before it takes over anyway.
let takeOverLimit = 2.0

final class Route {
    let rule: Rule
    let processes: [AudioObjectID]
    private var tap = AudioObjectID(kAudioObjectUnknown)
    private var aggregate = AudioObjectID(kAudioObjectUnknown)
    private var ioProc: AudioDeviceIOProcID?
    /// The device the app was playing to when the tap was made. If it moves, the route is rebuilt.
    let source: PlaybackTarget
    /// Loudest sample since the meter last looked. Written by the audio thread, read and
    /// cleared by the main thread; a torn read only costs one wrong frame of a level bar.
    private let peak = UnsafeMutablePointer<Float>.allocate(capacity: 1)
    /// Whether this route may play, and whether its audio has started. The audio thread reads the
    /// first and sets the second.
    private let mayPlay = UnsafeMutablePointer<Bool>.allocate(capacity: 1)
    private let hasStarted = UnsafeMutablePointer<Bool>.allocate(capacity: 1)
    /// The route this one takes over from. It catches the app until this one does.
    private var replacing: Route?
    private var deviceListeners: [(AudioObjectID, AudioObjectPropertyListenerBlock)] = []
    private let probe: Probe? = FileManager.default.fileExists(atPath: debugFlag) ? Probe() : nil

    /// With `old`, that route keeps playing until this one has caught the app, and is stopped then.
    /// Stopping it first would let the app be heard on its own output in between.
    init(rule: Rule, processes: [AudioObjectID], source: PlaybackTarget, goxlrUID: String, replacing old: Route?,
         onSourceMoved: @escaping () -> Void) throws {
        self.rule = rule
        self.processes = processes
        self.source = source
        peak.initialize(to: 0)
        mayPlay.initialize(to: old == nil)
        hasStarted.initialize(to: false)

        // Not a stereo mixdown: macOS scales that by the device's channel count, and
        // into a ten-channel device that measured 20 dB too quiet. Tapping the device
        // stream gives the samples untouched, and we pick the app's two channels out.
        let description = CATapDescription(processes: processes, deviceUID: source.uid, stream: 0)
        let sourceLeft = source.left - 1, sourceRight = source.right - 1
        description.name = "GoXLR Split: \(rule.bundleId)"
        description.uuid = UUID()
        description.isPrivate = true
        // The app goes silent on its own output for as long as we are reading the tap.
        description.muteBehavior = .mutedWhenTapped
        var status = AudioHardwareCreateProcessTap(description, &tap)
        guard status == 0 else { throw RouteError(message: "macOS refused the tap (error \(status))") }

        // The GoXLR is the clock and the output; the tap is the only input we read.
        let aggregateDescription: [String: Any] = [
            kAudioAggregateDeviceNameKey: "GoXLR Split route",
            kAudioAggregateDeviceUIDKey: "\(ourPrefix)route::\(UUID().uuidString)",
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false,
            kAudioAggregateDeviceMainSubDeviceKey: goxlrUID,
            kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: goxlrUID]],
            kAudioAggregateDeviceTapAutoStartKey: true,
            kAudioAggregateDeviceTapListKey: [[
                kAudioSubTapUIDKey: description.uuid.uuidString,
                kAudioSubTapDriftCompensationKey: true,
            ]],
        ]
        status = AudioHardwareCreateAggregateDevice(aggregateDescription as CFDictionary, &aggregate)
        guard status == 0 else {
            stop()
            throw RouteError(message: "macOS refused the routing device (error \(status))")
        }

        // The GoXLR's own input streams come first in the input list; the tap's come after.
        let goxlrInputStreams = deviceID(forUID: goxlrUID)
            .map { objectList($0, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput).count } ?? 0
        let left = rule.left - 1, right = rule.right - 1
        let counters = probe?.counters, capture = probe?.capture, capacity = probe?.capacity ?? 0
        let loopback = probe?.loopback
        // The GoXLR sends back what arrives on each output: System on inputs 9-10, then Game, Chat, Music, Sample.
        let loopbackChannel = 8 + left
        let peak = self.peak, mayPlay = self.mayPlay, hasStarted = self.hasStarted

        status = AudioDeviceCreateIOProcIDWithBlock(&ioProc, aggregate, nil) { _, inputData, _, outputData, _ in
            // Real-time thread: no allocation, no locks, no Swift arrays.
            let output = UnsafeMutableAudioBufferListPointer(outputData)
            for buffer in output {
                if let data = buffer.mData { memset(data, 0, Int(buffer.mDataByteSize)) }
            }
            let input = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inputData))
            guard input.count > goxlrInputStreams else { return }

            let first = input[goxlrInputStreams]
            guard let firstData = first.mData?.assumingMemoryBound(to: Float.self) else { return }
            let tapChannels = max(Int(first.mNumberChannels), 1)
            let frames = Int(first.mDataByteSize) / (MemoryLayout<Float>.size * tapChannels)

            if let counters, let capture {
                counters[0] += 1
                counters[1] += Int64(frames)
                counters[4] = Int64(input.count)
                counters[5] = Int64(tapChannels)
                for i in 0..<min(input.count, 8) {
                    counters[8 + i * 2] = Int64(input[i].mNumberChannels)
                    counters[9 + i * 2] = Int64(input[i].mDataByteSize)
                }
                for i in 0..<min(output.count, 4) {
                    counters[24 + i * 2] = Int64(output[i].mNumberChannels)
                    counters[25 + i * 2] = Int64(output[i].mDataByteSize)
                }
                if output.count > 0, output[0].mNumberChannels > 0 {
                    let outFrames = Int(output[0].mDataByteSize) / (MemoryLayout<Float>.size * Int(output[0].mNumberChannels))
                    counters[2] += Int64(outFrames)
                    if outFrames != frames { counters[3] += 1 }
                }
                var silent = true
                let start = Int(counters[7])
                if let loopback, goxlrInputStreams > 0, let device = input[0].mData?.assumingMemoryBound(to: Float.self) {
                    let deviceChannels = Int(input[0].mNumberChannels)
                    if loopbackChannel < deviceChannels {
                        for frame in 0..<frames where start + frame < capacity {
                            loopback[start + frame] = device[frame * deviceChannels + loopbackChannel]
                        }
                    }
                }
                for frame in 0..<frames {
                    let l = firstData[frame * tapChannels + min(sourceLeft, tapChannels - 1)]
                    let r = firstData[frame * tapChannels + min(sourceRight, tapChannels - 1)]
                    if l != 0 || r != 0 { silent = false }
                    if start + frame < capacity {
                        capture[(start + frame) * 2] = l
                        capture[(start + frame) * 2 + 1] = r
                    }
                }
                counters[7] = Int64(min(start + frames, capacity))
                if silent { counters[6] += 1 }
            }

            // Interleaved stereo in one buffer, or left and right in two.
            let leftOffset = min(sourceLeft, tapChannels - 1)
            var rightData = firstData, rightStride = tapChannels, rightOffset = min(sourceRight, tapChannels - 1)
            if tapChannels == 1, input.count > goxlrInputStreams + 1,
               let second = input[goxlrInputStreams + 1].mData?.assumingMemoryBound(to: Float.self) {
                rightData = second
                rightStride = 1
                rightOffset = 0
            }

            var loudest = peak.pointee
            for frame in 0..<frames {
                loudest = max(loudest, abs(firstData[frame * tapChannels + leftOffset]),
                              abs(rightData[frame * rightStride + rightOffset]))
            }
            peak.pointee = loudest

            hasStarted.pointee = true
            guard mayPlay.pointee else { return }
            var firstChannel = 0
            for buffer in output {
                let channels = Int(buffer.mNumberChannels)
                defer { firstChannel += channels }
                guard channels > 0, let out = buffer.mData?.assumingMemoryBound(to: Float.self) else { continue }
                let count = min(frames, Int(buffer.mDataByteSize) / (MemoryLayout<Float>.size * channels))
                if left >= firstChannel, left < firstChannel + channels {
                    let target = left - firstChannel
                    for frame in 0..<count { out[frame * channels + target] = firstData[frame * tapChannels + leftOffset] }
                }
                if right >= firstChannel, right < firstChannel + channels {
                    let target = right - firstChannel
                    for frame in 0..<count { out[frame * channels + target] = rightData[frame * rightStride + rightOffset] }
                }
            }
        }
        guard status == 0, ioProc != nil else {
            stop()
            throw RouteError(message: "macOS refused the audio callback (error \(status))")
        }
        // Only the tap is read. The GoXLR's own inputs stay off, unless the probe wants the loopback.
        if probe == nil, let ioProc {
            let inputs = objectList(aggregate, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput).count
            setStreamUsage(aggregate, ioProc, scope: kAudioObjectPropertyScopeInput,
                           on: (0..<inputs).map { $0 >= goxlrInputStreams })
        }
        status = AudioDeviceStart(aggregate, ioProc)
        guard status == 0 else {
            stop()
            throw RouteError(message: "The route would not start (error \(status))")
        }

        if let old {
            replacing = old
            takeOver(limit: .now() + takeOverLimit)
        }

        // An app can be pointed at another output while it runs. Its tap reads one device, so it must follow.
        for process in processes {
            var addr = address(kAudioProcessPropertyDevices)
            let block: AudioObjectPropertyListenerBlock = { _, _ in onSourceMoved() }
            if AudioObjectAddPropertyListenerBlock(process, &addr, DispatchQueue.main, block) == 0 {
                deviceListeners.append((process, block))
            }
        }
        // It may have moved before the listeners were in place.
        if let now = playbackTarget(of: processes), now != source { onSourceMoved() }

        if let probe {
            var format = AudioStreamBasicDescription()
            var size = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
            var addr = address(kAudioTapPropertyFormat)
            AudioObjectGetPropertyData(tap, &addr, 0, nil, &size, &format)
            let text = "\(format.mSampleRate) Hz, \(format.mChannelsPerFrame) ch, \(format.mBitsPerChannel) bit, flags \(format.mFormatFlags), bytes/frame \(format.mBytesPerFrame)"
            DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(debugSeconds + 1)) {
                probe.report(rule, tapFormat: text, streams: goxlrInputStreams,
                             source: "\(source.uid) channels \(source.left)-\(source.right)")
            }
        }
    }

    /// The audio only starts while the app plays. A quiet app has nothing to lose at the limit.
    private func takeOver(limit: DispatchTime) {
        guard let old = replacing else { return }
        if hasStarted.pointee || DispatchTime.now() >= limit {
            replacing = nil
            // Handed over before the old one is taken down, which can take a while on a busy Mac.
            old.mayPlay.pointee = false
            mayPlay.pointee = true
            old.stop()
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.01) { [weak self] in self?.takeOver(limit: limit) }
    }

    /// The loudest sample since the last call, 0...1.
    func takePeak() -> Float {
        let value = peak.pointee
        peak.pointee = 0
        return value
    }

    func stop() {
        replacing?.stop()
        replacing = nil
        for (process, block) in deviceListeners {
            var addr = address(kAudioProcessPropertyDevices)
            AudioObjectRemovePropertyListenerBlock(process, &addr, DispatchQueue.main, block)
        }
        deviceListeners.removeAll()
        if aggregate != kAudioObjectUnknown {
            if let ioProc {
                AudioDeviceStop(aggregate, ioProc)
                AudioDeviceDestroyIOProcID(aggregate, ioProc)
            }
            AudioHardwareDestroyAggregateDevice(aggregate)
            aggregate = AudioObjectID(kAudioObjectUnknown)
        }
        if tap != kAudioObjectUnknown {
            AudioHardwareDestroyProcessTap(tap)
            tap = AudioObjectID(kAudioObjectUnknown)
        }
        ioProc = nil
    }
}

/// Keeps apps silent wherever they play, until stopped. macOS mutes an app only while its tap
/// is being read, so this reads it and throws the sound away. Routes still get the sound.
final class Hush {
    private var tap = AudioObjectID(kAudioObjectUnknown)
    private var reader = AudioObjectID(kAudioObjectUnknown)
    private var ioProc: AudioDeviceIOProcID?

    init?(processes: [AudioObjectID]) {
        let description = CATapDescription(stereoMixdownOfProcesses: processes)
        description.name = "GoXLR Split: moving"
        description.uuid = UUID()
        description.isPrivate = true
        description.muteBehavior = .mutedWhenTapped
        guard AudioHardwareCreateProcessTap(description, &tap) == 0 else { return nil }
        let readerDescription: [String: Any] = [
            kAudioAggregateDeviceNameKey: "GoXLR Split move",
            kAudioAggregateDeviceUIDKey: "\(ourPrefix)move::\(UUID().uuidString)",
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceTapListKey: [[kAudioSubTapUIDKey: description.uuid.uuidString]],
        ]
        guard AudioHardwareCreateAggregateDevice(readerDescription as CFDictionary, &reader) == 0,
              AudioDeviceCreateIOProcIDWithBlock(&ioProc, reader, nil, { _, _, _, _, _ in }) == 0,
              AudioDeviceStart(reader, ioProc) == 0 else {
            stop()
            return nil
        }
    }

    func stop() {
        if reader != kAudioObjectUnknown {
            if let ioProc {
                AudioDeviceStop(reader, ioProc)
                AudioDeviceDestroyIOProcID(reader, ioProc)
            }
            AudioHardwareDestroyAggregateDevice(reader)
            reader = AudioObjectID(kAudioObjectUnknown)
        }
        if tap != kAudioObjectUnknown {
            AudioHardwareDestroyProcessTap(tap)
            tap = AudioObjectID(kAudioObjectUnknown)
        }
        ioProc = nil
    }
}

// MARK: - The Chat Mic for apps that read only channels 1-2

/// The Chat Mic aggregate wraps the whole GoXLR and only marks channels 3-4 as its pair; Discord and
/// other Chromium apps read channels 1-2 anyway, which carry the Stream Mix. The Chat Mic driver
/// adds a mic with nothing else on it. This copies the GoXLR's Chat Mic into the driver's hidden
/// feed, and only while some app is reading that mic.
let chatMicUID = "goxlr-split::ChatMic"
let chatMicFeedUID = "goxlr-split::ChatMicFeed"
/// 0-based channels of the GoXLR's input that carry the Chat Mic: inputs 3 and 4, as the Chat Mic
/// aggregate also picks them.
let goxlrChatMicChannels = (2, 3)

/// Finds hidden devices too, which the device list leaves out.
func translateUID(_ uid: String) -> AudioObjectID? {
    var addr = address(kAudioHardwarePropertyTranslateUIDToDevice)
    var cfUID = uid as CFString
    var device = AudioObjectID(kAudioObjectUnknown)
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    let status = withUnsafeMutablePointer(to: &cfUID) { qualifier in
        AudioObjectGetPropertyData(systemObject, &addr, UInt32(MemoryLayout<CFString>.size), qualifier, &size, &device)
    }
    return status == 0 && device != kAudioObjectUnknown ? device : nil
}

func isRunningSomewhere(_ device: AudioObjectID) -> Bool {
    var addr = address(kAudioDevicePropertyDeviceIsRunningSomewhere)
    var running: UInt32 = 0
    var size = UInt32(MemoryLayout<UInt32>.size)
    return AudioObjectGetPropertyData(device, &addr, 0, nil, &size, &running) == 0 && running != 0
}

/// The chat mic copy's buffer, in frames.
let micBufferFrames: UInt32 = 128

/// One private device: the GoXLR as clock and source, the feed as output. Copies two channels.
final class MicCopy {
    private var aggregate = AudioObjectID(kAudioObjectUnknown)
    private var ioProc: AudioDeviceIOProcID?

    init(goxlrUID: String) throws {
        let description: [String: Any] = [
            kAudioAggregateDeviceNameKey: "GoXLR Split chat mic",
            kAudioAggregateDeviceUIDKey: "\(ourPrefix)chatmic::\(UUID().uuidString)",
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false,
            kAudioAggregateDeviceMainSubDeviceKey: goxlrUID,
            kAudioAggregateDeviceSubDeviceListKey: [
                [kAudioSubDeviceUIDKey: goxlrUID],
                // The driver keeps its own clock; this keeps it in step with the GoXLR's.
                [kAudioSubDeviceUIDKey: chatMicFeedUID, kAudioSubDeviceDriftCompensationKey: true],
            ],
        ]
        var status = AudioHardwareCreateAggregateDevice(description as CFDictionary, &aggregate)
        guard status == 0 else { throw RouteError(message: "macOS refused the chat mic device (error \(status))") }

        let goxlr = deviceID(forUID: goxlrUID)
        let goxlrOutputs = goxlr.map { objectList($0, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput).count } ?? 0
        let outputs = objectList(aggregate, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput).count
        guard outputs > goxlrOutputs else {
            stop()
            throw RouteError(message: "The chat mic feed is missing from its device.")
        }
        let (left, right) = goxlrChatMicChannels

        status = AudioDeviceCreateIOProcIDWithBlock(&ioProc, aggregate, nil) { _, inputData, _, outputData, _ in
            // Real-time thread: no allocation, no locks, no Swift arrays.
            let output = UnsafeMutableAudioBufferListPointer(outputData)
            for buffer in output {
                if let data = buffer.mData { memset(data, 0, Int(buffer.mDataByteSize)) }
            }
            let input = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inputData))
            // Where the two mic channels sit among the GoXLR's input buffers.
            var leftData: UnsafeMutablePointer<Float>?, leftStride = 1, leftAt = 0
            var rightData: UnsafeMutablePointer<Float>?, rightStride = 1, rightAt = 0
            var frames = 0
            var first = 0
            for buffer in input {
                let channels = Int(buffer.mNumberChannels)
                defer { first += channels }
                guard channels > 0, let data = buffer.mData?.assumingMemoryBound(to: Float.self) else { continue }
                if left >= first, left < first + channels {
                    leftData = data; leftStride = channels; leftAt = left - first
                    frames = Int(buffer.mDataByteSize) / (MemoryLayout<Float>.size * channels)
                }
                if right >= first, right < first + channels {
                    rightData = data; rightStride = channels; rightAt = right - first
                }
            }
            guard let leftData, let rightData, output.count > goxlrOutputs,
                  let out = output[goxlrOutputs].mData?.assumingMemoryBound(to: Float.self) else { return }
            let feed = output[goxlrOutputs]
            let channels = max(Int(feed.mNumberChannels), 1)
            let count = min(frames, Int(feed.mDataByteSize) / (MemoryLayout<Float>.size * channels))
            for frame in 0..<count {
                out[frame * channels] = leftData[frame * leftStride + leftAt]
                if channels > 1 { out[frame * channels + 1] = rightData[frame * rightStride + rightAt] }
            }
        }
        guard status == 0, let ioProc else {
            stop()
            throw RouteError(message: "macOS refused the chat mic callback (error \(status))")
        }
        // Only the feed is written; the GoXLR's own outputs stay off.
        setStreamUsage(aggregate, ioProc, scope: kAudioObjectPropertyScopeOutput,
                       on: (0..<outputs).map { $0 >= goxlrOutputs })
        // Every buffer sits once on the way in and once on the way out, so its size is the
        // delay. 128 frames is 2.7 ms at 48 kHz: about 7 ms in all instead of 25 at the
        // default 512. Measured with no extra overloads on the GoXLR.
        var frames = micBufferFrames
        var bufferAddr = address(kAudioDevicePropertyBufferFrameSize)
        AudioObjectSetPropertyData(aggregate, &bufferAddr, 0, nil, UInt32(MemoryLayout<UInt32>.size), &frames)
        status = AudioDeviceStart(aggregate, ioProc)
        guard status == 0 else {
            stop()
            throw RouteError(message: "The chat mic would not start (error \(status))")
        }
    }

    func stop() {
        if aggregate != kAudioObjectUnknown {
            if let ioProc {
                AudioDeviceStop(aggregate, ioProc)
                AudioDeviceDestroyIOProcID(aggregate, ioProc)
            }
            AudioHardwareDestroyAggregateDevice(aggregate)
            aggregate = AudioObjectID(kAudioObjectUnknown)
        }
        ioProc = nil
    }
}

/// Runs the copy while an app reads Chat Mic (GoXLR), and not otherwise.
final class ChatMic {
    private let presence: GoXLRPresence
    private var copy: MicCopy?
    private var watched = AudioObjectID(kAudioObjectUnknown)
    private var listener: AudioObjectPropertyListenerBlock?

    init(presence: GoXLRPresence) {
        self.presence = presence
    }

    /// Call when devices change: the driver may have come or gone, the GoXLR too.
    func update() {
        let mic = translateUID(chatMicUID)
        if mic != watched {
            unwatch()
            if let mic {
                var addr = address(kAudioDevicePropertyDeviceIsRunningSomewhere)
                let block: AudioObjectPropertyListenerBlock = { [weak self] _, _ in self?.update() }
                if AudioObjectAddPropertyListenerBlock(mic, &addr, DispatchQueue.main, block) == 0 {
                    watched = mic
                    listener = block
                }
            }
        }
        let wanted = mic.map(isRunningSomewhere) ?? false
        guard wanted, let goxlr = presence.usableUID else {
            copy?.stop()
            copy = nil
            return
        }
        if copy == nil {
            do {
                copy = try MicCopy(goxlrUID: goxlr)
            } catch {
                FileHandle.standardError.write(Data("\(error)\n".utf8))
            }
        }
    }

    func stop() {
        unwatch()
        copy?.stop()
        copy = nil
    }

    private func unwatch() {
        if watched != kAudioObjectUnknown, let listener {
            var addr = address(kAudioDevicePropertyDeviceIsRunningSomewhere)
            AudioObjectRemovePropertyListenerBlock(watched, &addr, DispatchQueue.main, listener)
        }
        watched = AudioObjectID(kAudioObjectUnknown)
        listener = nil
    }
}

// MARK: - The engine

/// A line from the app. Either field may be absent.
struct Message: Codable {
    let rules: [Rule]?
    /// True while the window is open. Levels are only measured out loud when someone is looking.
    let meters: Bool?
    /// The device the Mac's output is about to move to.
    let output: String?
}

struct ReadyMessage: Codable {
    let ready: String
}

struct Level: Codable {
    let bundleId: String
    /// Peak since the last report, 0...1.
    let level: Float
}

struct LevelsMessage: Codable {
    let levels: [Level]
}

let meterInterval = 1.0 / 30
/// How long a move of the Mac's output may take, from the app's notice until the apps have followed.
let moveTime = 8.0
/// From the start of the silence until the app may move the output, and until the silence may end.
let hushLead = 0.2
let hushTime = 1.7
/// How often to look again when the routes are not done by then, and when to give up:
/// sound on the wrong fader beats an app that stays silent.
let hushCheck = 0.3
let hushLimit = 5.0

struct RuleState: Codable, Equatable {
    let bundleId: String
    /// True while the app's sound is being caught and replayed.
    let active: Bool
    /// Why it is not active, when that is a fault and not just "the app is not running".
    let error: String?
}

struct StateMessage: Codable {
    let rules: [RuleState]
}

final class Engine {
    private let presence: GoXLRPresence
    private var rules: [Rule] = []
    private var routes: [String: Route] = [:]
    private var errors: [String: String] = [:]
    private var pending: DispatchWorkItem?
    private var meter: DispatchSourceTimer?
    /// What the app was last told. Reconcile runs on every process change, and the app answers
    /// each report by asking which apps use sound, which starts a process: an unchanged state
    /// is not sent again, or the two would keep each other busy.
    private var reported: [RuleState]?
    /// Where the Mac's output is about to go, and where it was when the app said so.
    private var move: (to: String, from: String?)?
    private var moveOver: DispatchWorkItem?
    /// Set until the app has been told that the routes are ready for the move.
    private var owesReady = false
    private var hush: Hush?

    init(presence: GoXLRPresence) {
        self.presence = presence
    }

    func set(rules: [Rule]) {
        self.rules = rules
        reconcile()
    }

    func set(meters: Bool) {
        meter?.cancel()
        meter = nil
        guard meters else { return }
        let timer = DispatchSource.makeTimerSource(queue: .main)
        timer.schedule(deadline: .now() + meterInterval, repeating: meterInterval)
        timer.setEventHandler { [weak self] in
            guard let self, !self.routes.isEmpty else { return }
            emit(LevelsMessage(levels: self.routes.map { Level(bundleId: $0.key, level: $0.value.takePeak()) }))
        }
        timer.resume()
        meter = timer
    }

    /// Process and device changes arrive in bursts; look once they settle.
    func reconcileSoon() {
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.reconcile() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5, execute: work)
    }

    /// Apps start on the new output within a tenth of a second, too fast to catch afterwards. So
    /// their routes are made on it first, and the apps are silent while the routes take over.
    func prepare(output uid: String) {
        move = (to: uid, from: defaultPlaybackTarget()?.uid)
        owesReady = true
        moveOver?.cancel()
        let work = DispatchWorkItem { [weak self] in
            self?.move = nil
            self?.reconcileSoon()
        }
        moveOver = work
        DispatchQueue.main.asyncAfter(deadline: .now() + moveTime, execute: work)
        // While the GoXLR settles this does nothing, and the reconcile after that answers.
        reconcile()
    }

    private func sayReady() {
        guard owesReady, let move else { return }
        owesReady = false
        let moving = routes.values.filter { $0.source.uid == move.to }.flatMap(\.processes)
        hush?.stop()
        hush = moving.isEmpty ? nil : Hush(processes: moving)
        DispatchQueue.main.asyncAfter(deadline: .now() + (hush == nil ? 0 : hushLead)) {
            emit(ReadyMessage(ready: move.to))
        }
        guard let quiet = hush else { return }
        endHush(quiet, after: hushTime, limit: .now() + hushLimit)
    }

    /// Ends the silence once the output has moved and a fresh look finds no route to change.
    /// The silence is a device of its own, so ending it puts off a reconcile that is waiting:
    /// that one runs here first, while the apps are still silent.
    private func endHush(_ quiet: Hush, after delay: Double, limit: DispatchTime) {
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self, self.hush === quiet else { return }
            let moved = self.move.map { defaultPlaybackTarget()?.uid == $0.to } ?? true
            self.pending?.cancel()
            let changed = self.reconcile()
            guard self.hush === quiet else { return }
            if !moved || changed, DispatchTime.now() < limit {
                self.endHush(quiet, after: hushCheck, limit: limit)
                return
            }
            quiet.stop()
            self.hush = nil
        }
    }

    /// The device to catch an app on. An app with no output yet follows the Mac's.
    private func source(of processes: [AudioObjectID]) -> PlaybackTarget? {
        let current = playbackTarget(of: processes)
        if let move, current == nil || current?.uid == move.from,
           let coming = deviceID(forUID: move.to).flatMap(playbackTarget(on:)) { return coming }
        return current ?? defaultPlaybackTarget()
    }

    func stopAll() {
        hush?.stop()
        hush = nil
        routes.values.forEach { $0.stop() }
        routes.removeAll()
    }

    /// The GoXLR went away: its routes go at once, not after the burst settles.
    func goxlrGone() {
        pending?.cancel()
        move = nil
        owesReady = false
        hush?.stop()
        hush = nil
        reconcile()
    }

    /// An app already waiting to move the output gets its routes now, not after another pause.
    func goxlrSettled() {
        if owesReady { reconcile() } else { reconcileSoon() }
    }

    /// Returns whether any route was made or dropped.
    @discardableResult
    private func reconcile() -> Bool {
        // Its routes went when it left. A reconcile is due once it has settled.
        if presence.settling { return false }
        defer { sayReady() }
        var changed = false
        let goxlr = goxlrUID()
        let processes = audioProcesses()
        errors.removeAll()

        for (bundleID, route) in routes where !rules.contains(route.rule) || goxlr == nil {
            route.stop()
            routes[bundleID] = nil
            changed = true
        }
        guard let goxlr else {
            rules.forEach { errors[$0.bundleId] = "The GoXLR is not connected." }
            report()
            return changed
        }

        for rule in rules {
            let appPIDs = pids(ofApp: rule.bundleId)
            let wanted = processes.filter { belongs($0, to: rule.bundleId, appPIDs: appPIDs) }.map(\.object).sorted()
            let source = source(of: wanted)
            let old = routes[rule.bundleId]
            if let route = old {
                if route.processes == wanted, route.source == source { continue }
                // A helper process came or went, or the app moved to another output.
                // The tap names its processes and its device, so it is rebuilt.
                routes[rule.bundleId] = nil
                changed = true
            }
            // An app sent to another device is left alone and plays there. It goes back
            // to its fader when it is sent to the GoXLR again.
            guard !wanted.isEmpty, let source, reachesGoXLR(source.uid, goxlrUID: goxlr) else {
                old?.stop()
                continue
            }
            do {
                routes[rule.bundleId] = try Route(rule: rule, processes: wanted, source: source, goxlrUID: goxlr,
                                                  replacing: old) { [weak self] in
                    self?.reconcileSoon()
                }
                changed = true
            } catch let error as RouteError {
                old?.stop()
                errors[rule.bundleId] = error.message
            } catch {
                old?.stop()
                errors[rule.bundleId] = "\(error)"
            }
        }
        report()
        return changed
    }

    private func report() {
        let states = rules.map {
            RuleState(bundleId: $0.bundleId, active: routes[$0.bundleId] != nil, error: errors[$0.bundleId])
        }
        guard states != reported else { return }
        reported = states
        emit(StateMessage(rules: states))
    }
}

func emit<T: Encodable>(_ value: T) {
    guard let data = try? JSONEncoder().encode(value), let line = String(data: data, encoding: .utf8) else { return }
    print(line)
    fflush(stdout)
}

func listen(_ selector: AudioObjectPropertySelector, _ handler: @escaping () -> Void) {
    var addr = address(selector)
    AudioObjectAddPropertyListenerBlock(systemObject, &addr, DispatchQueue.main) { _, _ in handler() }
}

func run() -> Never {
    let presence = GoXLRPresence()
    let engine = Engine(presence: presence)
    let chatMic = ChatMic(presence: presence)
    chatMic.update()
    var afterSettle: DispatchWorkItem?
    listen(kAudioHardwarePropertyProcessObjectList) { engine.reconcileSoon() }
    listen(kAudioHardwarePropertyDevices) {
        if presence.deviceListChanged() {
            engine.goxlrGone()
        } else if presence.settling {
            afterSettle?.cancel()
            let work = DispatchWorkItem {
                engine.goxlrSettled()
                chatMic.update()
            }
            afterSettle = work
            DispatchQueue.main.asyncAfter(deadline: presence.settledTime, execute: work)
        } else {
            engine.reconcileSoon()
        }
        chatMic.update()
    }
    listen(kAudioHardwarePropertyDefaultOutputDevice) { engine.reconcileSoon() }

    // Leave cleanly when asked, so no app is left muted for even a moment.
    signal(SIGTERM, SIG_IGN)
    let terminate = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
    terminate.setEventHandler {
        engine.stopAll()
        chatMic.stop()
        exit(0)
    }
    terminate.resume()

    Thread.detachNewThread {
        while let line = readLine() {
            guard let data = line.data(using: .utf8),
                  let message = try? JSONDecoder().decode(Message.self, from: data) else { continue }
            DispatchQueue.main.async {
                if let rules = message.rules { engine.set(rules: rules) }
                if let meters = message.meters { engine.set(meters: meters) }
                if let output = message.output { engine.prepare(output: output) }
            }
        }
        // stdin closed: the app that started us is gone.
        DispatchQueue.main.async {
            engine.stopAll()
            chatMic.stop()
            exit(0)
        }
    }
    dispatchMain()
}

switch CommandLine.arguments.dropFirst().first {
case "apps":
    var wanted = Array(CommandLine.arguments.dropFirst(2))
    if wanted.first == "--no-icon", wanted.count > 1 {
        iconless = Set(wanted[1].split(separator: ",").map(String.init))
        wanted.removeFirst(2)
    }
    emit(appsUsingSound(alsoWanted: wanted))
case "info":
    guard let path = CommandLine.arguments.dropFirst(2).first,
          let info = appInfo(at: URL(fileURLWithPath: path), running: false) else { exit(1) }
    emit(info)
case "run": run()
default:
    FileHandle.standardError.write(Data("usage: goxlr-route apps [bundle id ...] | info <path> | run\n".utf8))
    exit(2)
}
