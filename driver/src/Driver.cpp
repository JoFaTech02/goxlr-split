// Chat Mic (GoXLR): a two-channel mic with the GoXLR's Chat Mic on channels 1 and 2. It takes the
// place of GoXLR Split's aggregate of that name, so there is only one Chat Mic to pick.
//
// Chat Mic (GoXLR) is an aggregate of the whole GoXLR that only marks channels 3-4 as its
// stereo pair. Apps built on Chromium, Discord among them, ignore the mark and read channels
// 1-2, which carry the Stream Mix. This device has nothing else on it.
//
// The engine copies the GoXLR's Chat Mic into a second, hidden device, the feed, that only it
// opens. Both devices run on one shared clock, so a sound written to the feed for a moment in
// time is read from the mic for that same moment. Between them sits a ring buffer indexed by
// that time.

#include <aspl/Driver.hpp>

#include <CoreAudio/AudioServerPlugIn.h>
#include <mach/mach_time.h>

#include <atomic>
#include <cstring>
#include <memory>

namespace {

// The engine finds both devices by these IDs. Never change them.
constexpr const char* MicUID = "goxlr-split::ChatMic";
constexpr const char* FeedUID = "goxlr-split::ChatMicFeed";
constexpr const char* Manufacturer = "GoXLR Split";

constexpr UInt32 SampleRate = 48000;
// The GoXLR's Chat Mic is a stereo pair, carried through as it is.
constexpr UInt32 Channels = 2;

// About a third of a second at 48 kHz: far more than ever sits between writing and reading.
// A power of two, so the index wraps with a mask.
constexpr SInt64 RingFrames = 16384;
// How often the clock reports a new zero time stamp, in frames.
constexpr UInt32 ClockPeriod = RingFrames;

AudioStreamBasicDescription FloatFormat(UInt32 channels)
{
    AudioStreamBasicDescription f = {};
    f.mSampleRate = SampleRate;
    f.mFormatID = kAudioFormatLinearPCM;
    f.mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagsNativeEndian | kAudioFormatFlagIsPacked;
    f.mBitsPerChannel = 32;
    f.mChannelsPerFrame = channels;
    f.mBytesPerFrame = channels * sizeof(Float32);
    f.mFramesPerPacket = 1;
    f.mBytesPerPacket = f.mBytesPerFrame;
    return f;
}

// One clock for both devices, started when the driver loads. Sample time N on the feed is
// sample time N on the mic, which is what lets the ring buffer line them up.
class SharedClock
{
public:
    SharedClock()
        : anchor_(mach_absolute_time())
    {
        mach_timebase_info_data_t base;
        mach_timebase_info(&base);
        const Float64 ticksPerSecond = 1e9 * Float64(base.denom) / Float64(base.numer);
        ticksPerPeriod_ = ticksPerSecond / SampleRate * ClockPeriod;
    }

    void ZeroTimeStamp(Float64* sampleTime, UInt64* hostTime) const
    {
        const UInt64 periods = UInt64(Float64(mach_absolute_time() - anchor_) / ticksPerPeriod_);
        *sampleTime = Float64(periods) * ClockPeriod;
        *hostTime = anchor_ + UInt64(Float64(periods) * ticksPerPeriod_);
    }

private:
    UInt64 anchor_;
    Float64 ticksPerPeriod_;
};

class ClockedDevice : public aspl::Device
{
public:
    ClockedDevice(std::shared_ptr<const aspl::Context> context,
        const aspl::DeviceParameters& params,
        std::shared_ptr<const SharedClock> clock)
        : aspl::Device(std::move(context), params)
        , clock_(std::move(clock))
    {
    }

protected:
    OSStatus GetZeroTimeStampImpl(UInt32, Float64* outSampleTime, UInt64* outHostTime, UInt64* outSeed) override
    {
        clock_->ZeroTimeStamp(outSampleTime, outHostTime);
        // The clock never jumps, so the seed never changes.
        *outSeed = 1;
        return kAudioHardwareNoError;
    }

private:
    std::shared_ptr<const SharedClock> clock_;
};

// Carries the sound from the feed to the mic. The feed writes on its I/O thread, every app
// reading the mic reads on the mic's; neither ever waits for the other.
class Ring : public aspl::IORequestHandler
{
public:
    Ring()
    {
        std::memset(samples_, 0, sizeof(samples_));
        for (auto& stamp : stamps_) {
            stamp.store(-1, std::memory_order_relaxed);
        }
    }

    // The feed: the GoXLR's Chat Mic, as the engine writes it.
    void OnWriteMixedOutput(const std::shared_ptr<aspl::Stream>&,
        Float64,
        Float64 timestamp,
        const void* bytes,
        UInt32 bytesCount) override
    {
        const auto* in = static_cast<const Float32*>(bytes);
        const SInt64 frames = bytesCount / (Channels * sizeof(Float32));
        const SInt64 start = SInt64(timestamp);
        for (SInt64 i = 0; i < frames; i++) {
            const SInt64 t = start + i;
            const SInt64 slot = t & (RingFrames - 1);
            for (UInt32 c = 0; c < Channels; c++) {
                samples_[slot * Channels + c] = in[i * Channels + c];
            }
            stamps_[slot].store(t, std::memory_order_release);
        }
    }

    // The mic. Silence for any moment the feed did not write, so when the engine stops, the
    // mic goes quiet instead of repeating old sound.
    void OnReadClientInput(const std::shared_ptr<aspl::Client>&,
        const std::shared_ptr<aspl::Stream>&,
        Float64,
        Float64 timestamp,
        void* bytes,
        UInt32 bytesCount) override
    {
        auto* out = static_cast<Float32*>(bytes);
        const SInt64 frames = bytesCount / (Channels * sizeof(Float32));
        const SInt64 start = SInt64(timestamp);
        for (SInt64 i = 0; i < frames; i++) {
            const SInt64 t = start + i;
            const SInt64 slot = t & (RingFrames - 1);
            // Only a frame written for exactly this moment. A slot the feed skipped still holds
            // sound from one lap earlier, which must not play again.
            const bool fresh = stamps_[slot].load(std::memory_order_acquire) == t;
            for (UInt32 c = 0; c < Channels; c++) {
                out[i * Channels + c] = fresh ? samples_[slot * Channels + c] : 0.0f;
            }
        }
    }

private:
    Float32 samples_[RingFrames * Channels];
    // The sample time each slot was last written for, -1 when never.
    std::atomic<SInt64> stamps_[RingFrames];
};

aspl::DeviceParameters CommonParams()
{
    aspl::DeviceParameters p;
    p.Manufacturer = Manufacturer;
    p.SampleRate = SampleRate;
    p.ZeroTimeStampPeriod = ClockPeriod;
    // The app makes the mic the Mac's default input, as Windows makes the GoXLR's Chat Mic the
    // default communication device. Never for system sounds: there is nothing to play on.
    p.CanBeDefault = true;
    p.CanBeDefaultForSystemSounds = false;
    return p;
}

std::shared_ptr<aspl::Driver> CreateDriver()
{
    auto context = std::make_shared<aspl::Context>();
    auto clock = std::make_shared<const SharedClock>();
    auto ring = std::make_shared<Ring>();

    auto micParams = CommonParams();
    micParams.Name = "Chat Mic (GoXLR)";
    micParams.DeviceUID = MicUID;
    micParams.ModelUID = "goxlr-split::ChatMic::model";
    micParams.ChannelCount = Channels;
    auto mic = std::make_shared<ClockedDevice>(context, micParams, clock);
    aspl::StreamParameters micStream;
    micStream.Direction = aspl::Direction::Input;
    micStream.Format = FloatFormat(Channels);
    mic->AddStreamAsync(micStream);
    mic->SetIOHandler(ring);

    auto feedParams = CommonParams();
    feedParams.Name = "Chat Mic Feed (GoXLR)";
    feedParams.DeviceUID = FeedUID;
    feedParams.ModelUID = "goxlr-split::ChatMicFeed::model";
    feedParams.ChannelCount = Channels;
    // Only the engine writes to it: never a speaker the Mac picks.
    feedParams.CanBeDefault = false;
    auto feed = std::make_shared<ClockedDevice>(context, feedParams, clock);
    aspl::StreamParameters feedStream;
    feedStream.Direction = aspl::Direction::Output;
    feedStream.Format = FloatFormat(Channels);
    feed->AddStreamAsync(feedStream);
    feed->SetIOHandler(ring);
    // Only the engine opens it, by its ID. It never shows up as a speaker.
    feed->SetIsHidden(true);

    auto plugin = std::make_shared<aspl::Plugin>(context);
    plugin->AddDevice(mic);
    plugin->AddDevice(feed);

    return std::make_shared<aspl::Driver>(context, plugin);
}

} // namespace

extern "C" void* GoXLRSplitMicEntryPoint(CFAllocatorRef, CFUUIDRef typeUUID)
{
    if (!CFEqual(typeUUID, kAudioServerPlugInTypeUUID)) {
        return nullptr;
    }
    // Kept alive for as long as the audio server runs.
    static std::shared_ptr<aspl::Driver> driver = CreateDriver();
    return driver->GetReference();
}
