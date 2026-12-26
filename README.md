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

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/mixer-dark.png">
    <img src="docs/mixer-light.png" width="824" alt="The GoXLR Split window: one column per physical fader, with Spotify on Music, Discord and Chrome on Chat, and a suggestion to put FaceTime on Chat">
  </picture>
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
- **Chat Mic for Discord:** a small audio driver adds a two-channel Chat Mic with only the GoXLR's Chat Mic on it. Discord and Chrome read only the first two channels of a mic, so the Chat Mic made from the whole GoXLR gave them the Stream Mix. Added from Setup, with the Mac's password, and removed the same way.
- **Let others hear:** switches for Music, System and Game, to share them in a call along with your voice.
- **Mac defaults:** sets System as the Mac's output and Chat Mic as its input, for every app that does not choose for itself. While the GoXLR is unplugged the Mac goes back to its own devices.
- **Sleep:** one button loads your Sleep profile in the GoXLR Utility, with the lights off and the faders down. Your own profile is saved first, and Wake loads it again. Setup can do both along with the Mac.
- **Fader show:** a silent wave across the motorised faders with a colour sweep. Positions, mutes and lights are put back afterwards.
- **Out of the way:** lives in the menu bar, the Dock, or both. Closing the window unloads it. Light and dark themes, both checked against WCAG AA.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/setup-dark.png">
    <img src="docs/setup-light.png" width="814" alt="The Setup page once everything works: settings for the sound devices, the apps, GoXLR Split itself, the design and the fader show">
  </picture>
</p>

---

## Getting started

### Prerequisites

- A Mac with a GoXLR or GoXLR Mini connected. Built and tested on macOS 27.
- The [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility), installed. GoXLR Split starts it in the background. While it is closed the mixer says so, and apps keep the channels you gave them.
- Xcode command line tools (for `swiftc`), Rust (stable) and Node.js.

### Install

```bash
git clone https://github.com/JoFaTech02/goxlr-split.git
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

Both compile the Swift audio engine first (`scripts/build-engine.sh`) and the Chat Mic driver (`scripts/build-driver.sh`, needs CMake), which the app carries inside and installs from Setup.

To work on the window alone, `npm run dev` and open `http://localhost:1420`. Outside Tauri it runs on made-up data. Add `?state=missing`, `?state=offline` or `?theme=dark` to see the other states.

For screenshots, start a second copy in screenshot mode:

```bash
open -n -a "GoXLR Split" --args --screenshot
```

It opens the window on a tidy made-up desk (example apps, fader positions and levels), with the real icons of the apps on your Mac. It uses the saved theme, and the theme can be switched in its Setup without touching the real settings. It adds no menu bar item, touches no devices and runs no audio engine, so the real app keeps working beside it. Closing the window quits it.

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
- **People in a Discord call hear your music, or no mic at all.** Discord and Chrome read only the first two channels of a mic. Add the Chat Mic for Discord in Setup, then leave Discord's Input on Default. Check "Let others hear" too.
- **Your voice sounds processed or cut off in Discord.** The GoXLR already cleans the voice. In Discord's Voice settings turn off Noise Suppression, Echo Cancellation and Automatic Gain Control, and set the input sensitivity by hand.
- **Sound you share in a call cuts out.** Turn off noise suppression in the call app.
- **The Mac's mic is silent after GoXLR Split quits.** The Chat Mic is fed by GoXLR Split's engine, so it only carries sound while the app runs. Turn on "Start at login" in Setup.
- **The GoXLR Utility's sampler records only your voice.** On a Mac it records the Stream Mix, not the Sampler mix. Tick the channel under Stream Mix in the GoXLR Utility's Routing while sampling.
- **Every split device shows under both input and output in other apps.** Each one wraps the whole GoXLR, and macOS cannot make an aggregate device one-way. Pick outputs for sound and inputs for the microphone.
- **The mixer says the GoXLR Utility is closed.** Open it from the button there. Turn on "Start the GoXLR Utility too" in Setup to have it started for you.

---

## Project structure

```
goxlr-split/
├── driver/      # the Chat Mic audio driver (C++, libASPL)
├── engine/      # Swift audio engine: process taps, routing, level meters, Chat Mic feed
├── src/         # the window: React, TypeScript, Zustand
├── src-tauri/   # Rust: CoreAudio, split devices, GoXLR Utility client, menu bar
└── scripts/     # engine and driver builds, WCAG contrast check
```

---

<p align="center">Built with Tauri, Rust, React and Swift.</p>

<p align="center">&copy; 2026 JoFaTech02</p>
