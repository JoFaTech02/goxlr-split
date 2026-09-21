<p align="center">
  <img src="app-icon.svg" width="128" alt="GoXLR Split icon">
</p>

<h1 align="center">GoXLR Split</h1>

<p align="center">Send each Mac app to its own GoXLR fader, the way Windows lets you.</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-macOS-lightgrey?style=flat-square" alt="macOS">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-stable-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black" alt="React 19">
  <img src="https://img.shields.io/badge/TypeScript-strict-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript">
  <img src="https://img.shields.io/badge/Swift-audio%20engine-F05138?style=flat-square&logo=swift&logoColor=white" alt="Swift">
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="MIT license">
</p>

---

## Why GoXLR Split

On Windows the GoXLR driver shows System, Game, Chat, Music and Sample as separate sound devices, and Windows lets you point each app at one of them. On a Mac the GoXLR is a single device with 10 outputs and 23 inputs, and macOS has no per-app output setting at all, so everything lands on the System fader.

GoXLR Split fills that gap. It is not a second mixer: faders, mutes, effects and the routing table stay in the [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility). This app only handles the link between the Mac and the GoXLR.

---

## Features

- **Per-app routing:** drag an app onto a fader column, or click it and pick one. Discord on Chat, Spotify on Music, everything else on System. The apps themselves need no audio settings.
- **Split devices:** creates the Windows-style devices (System, Game, Chat, Music, Sample, Stream Mix, Chat Mic, Sampler) so apps with their own device picker can use them, and puts them back when the GoXLR is plugged in again.
- **Your own faders:** columns follow the GoXLR Utility live: the name on each fader's display, its position, its mute state. Only channels that sit on a physical fader are shown.
- **Live levels:** a meter on every channel that carries routed sound, and on the microphone.
- **Suggestions:** proposes a fader for an app from what it is (music, chat, game) and from whether it is using the microphone. Nothing is learned or sent anywhere, and nothing is applied without a click.
- **Others also hear:** one switch per channel for what people in a call hear on top of your voice.
- **Mac defaults:** sets System as the Mac's output and Chat Mic as its input, for every app that does not choose for itself.
- **Fader show:** a silent wave across the motorised faders with a colour sweep. Positions, mutes and lights are put back afterwards.
- **Out of the way:** lives in the menu bar, the Dock, or both. Closing the window unloads it. Light and dark themes, both checked against WCAG AA.

---

## Tech stack

| Layer | Tech |
|---|---|
| Desktop shell | Tauri 2 |
| Backend | Rust: CoreAudio through a small FFI layer, `serde`, `thiserror` |
| Audio engine | Swift: CoreAudio process taps and a private aggregate device |
| UI | React 19, TypeScript (strict), Zustand |
| Styling | Tailwind CSS 4 |
| Icons | lucide-react |
| Mixer state | The GoXLR Utility's local HTTP and websocket API |

---

## Getting started

### Prerequisites

- A Mac with a GoXLR or GoXLR Mini connected. Built and tested on macOS 27.
- The [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility), running. Without it routing still works, but fader names, positions and mutes are not shown.
- Xcode command line tools (for `swiftc`), Rust (stable) and Node.js.

### Install

```bash
git clone https://github.com/JoFaTech2508/goxlr-split.git
cd goxlr-split
npm install
```

### Configure

Sign the app with a real identity. It is optional, but without it macOS treats every build as a new app and asks for the audio permission again each time.

```bash
security find-identity -v -p codesigning
export APPLE_SIGNING_IDENTITY="Apple Development: you@example.com (XXXXXXXXXX)"
```

### Run

```bash
npm run tauri dev      # development, with hot reload
npm run tauri build    # release build, in src-tauri/target/release/bundle/macos
```

Both compile the Swift audio engine first (`scripts/build-engine.sh`).

To work on the window alone, `npm run dev` and open `http://localhost:1420`. Outside Tauri it runs on made-up data. Add `?state=missing`, `?state=offline` or `?theme=dark` to see the other states.

The first time an app is moved off System, macOS asks for "System Audio Recording". That permission is what lets the engine catch an app's sound. Nothing is recorded or saved.

### Checks

```bash
npm run build && npx eslint .
python3 scripts/contrast.py
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
```

`cargo test --test this_mac -- --ignored` runs the tests that touch the real Mac: the default devices, the audio engine and the fader show.

---

## Troubleshooting

- **macOS asks for the audio permission after every rebuild.** The build is signed ad hoc, so macOS identifies it by its hash. Set `APPLE_SIGNING_IDENTITY` as above.
- **People in a call hear your music, even with Chat Mic selected.** Chrome, and apps built like it, ignore the channel setting of a split device and read the GoXLR's first two inputs, which are the Stream Mix. Turn the channels off under "Others also hear".
- **The GoXLR Utility's sampler records only your voice.** Same cause: on a Mac it records the Stream Mix, not the Sampler mix. Switch the channel on under "Others also hear" while sampling, then off again.
- **Every split device shows under both input and output in other apps.** Each one wraps the whole GoXLR, and macOS cannot make an aggregate device one-way. Pick outputs for sound and inputs for the microphone.
- **No fader names or percentages.** The GoXLR Utility is not running.

---

## Project structure

```
goxlr-split/
├── engine/
│   └── main.swift            # audio engine: taps, routing, level meters
├── scripts/
│   ├── build-engine.sh       # compiles the engine for Tauri to bundle
│   └── contrast.py           # WCAG contrast check of the colour tokens
├── src/                      # the window
│   ├── App.tsx
│   ├── index.css             # design tokens, light and dark
│   ├── components/
│   │   ├── mixer/            # the board: strips, app chips, add-app sheet
│   │   ├── devices/
│   │   ├── settings/
│   │   ├── layout/
│   │   └── ui/
│   ├── stores/               # Zustand: UI state, device data
│   └── lib/
│       ├── api.ts            # typed Tauri commands, mock outside Tauri
│       ├── utilitySocket.ts  # live mixer state from the GoXLR Utility
│       └── meters.ts         # level meters, drawn without React
└── src-tauri/
    ├── src/
    │   ├── coreaudio.rs      # the only module that talks to CoreAudio
    │   ├── split.rs          # which devices should exist, and repairs
    │   ├── router.rs         # starts and feeds the audio engine
    │   ├── utility.rs        # GoXLR Utility client
    │   ├── suggest.rs        # where an app probably belongs
    │   ├── show.rs           # the fader show
    │   ├── settings.rs
    │   ├── tray.rs           # menu bar item and window
    │   └── commands/
    └── tests/
        └── this_mac.rs       # tests that need the real hardware
```

---

<p align="center">Built with Tauri, Rust, React and Swift.</p>

<p align="center">&copy; 2026 JoFaTech2508</p>
