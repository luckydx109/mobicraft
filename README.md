<p align="center">
  <img src="docs/images/mobicraft-hero.png" alt="Mobicraft on three phones: the effects panel, the timeline and the graph editor" width="100%">
</p>

<p align="center">
  <a href="https://github.com/luckydx109/mobicraft/raw/main/download/Mobicraft.apk"><img src="https://img.shields.io/badge/Download_APK-29_MB-FF8D63?style=for-the-badge&logo=android&logoColor=white&labelColor=151617" alt="Download the APK for Android 8 or newer" height="46"></a>
</p>

<p align="center">
  <b>Version 0.2.0</b> ·
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#contributing">Contribute</a>
</p>

# Mobicraft

Mobicraft is a free, open-source motion graphics and compositing app for Android. Layers, keyframes,
a real graph editor, masks, 3D cameras and 308 effects, in an interface designed for
fingers rather than shrunk from a desktop.

It is built on the pure-Rust engine of [EffectCraft](https://github.com/storytold/effectcraft) by the
ArtCraft team. There is no account, no watermark and no advertising, and your projects stay on your
device.

> [!NOTE]
> Mobicraft is an early release. See [Project status](#project-status) for what has been tested and
> what is still missing.

## Screenshots

| Transform | Add | Export | Home |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/mobicraft-transform.png" alt="Transform panel with values and a dial" width="200"> | <img src="docs/images/mobicraft-add.png" alt="Add panel with media, text, shapes, camera and light" width="200"> | <img src="docs/images/mobicraft-export.png" alt="Export page with format, resolution and quality" width="200"> | <img src="docs/images/mobicraft-home.png" alt="Home screen with recent projects" width="200"> |

## Install

1. [Download the APK](https://github.com/luckydx109/mobicraft/raw/main/download/Mobicraft.apk) on your phone.
2. Open the file. If Android asks, allow your browser or file manager to install apps.
3. Open **Mobicraft** and tap **New project**.

You need a 64-bit (arm64) phone or tablet with Android 8.0 or newer. Media is chosen through Android's
own picker, so the app has no access to your gallery. It uses the internet only to look for its own
updates.

Later versions come through the app itself: when there is one, Home shows a card with an **Update**
button. Android asks before it installs anything, and your projects stay in place.

## Features

| Area | What you can do |
|---|---|
| **Layers** | Video, images, audio, text, shapes, solids, nulls, adjustment layers, cameras, lights, nested compositions |
| **Animation** | Keyframes on almost every value, easing presets, value and speed graphs, motion paths, parenting, JavaScript expressions |
| **Ready movements** | More than 30 ways to come in, go out or keep moving, as ordinary keyframes you can edit; or draw a path with your finger |
| **Text and shapes** | Fonts, tracking, stroke, text animators; pen paths, trim paths, repeaters, gradients |
| **Compositing** | Masks with feather and expansion, alpha and luma mattes, 38 blend modes, layer styles |
| **Arranging** | Line up layers with the frame or each other, even gaps, start layers one after another |
| **Effects** | 308 of them, searchable and grouped by category: blur, glow, colour, distortion, keying, particles, transitions |
| **3D** | 3D layers, cameras with depth of field, lights with shadows |
| **Audio** | Several tracks, waveforms, trimming, volume keyframes |
| **Export** | H.264 MP4, ProRes, animated GIF, image sequences and WAV; finished videos are copied to your gallery on Android 10 and newer |

### Made for touch

- **The dial.** Tap any number, then drag the dial to change it precisely, or tap again to type.
- **Tools follow the selection.** The bottom bar shows what fits a layer, a keyframe or a drawing tool.
- **A steady playhead.** Time slides under it; pinch to zoom, hold a layer to reorder it.
- **A preview that remembers.** Rendered frames are kept in one cache file per project. After an edit,
  only the frames that changed render again; the green line on the timeline shows what is ready.
- **Autosave.** Projects save themselves after each change. Home shows them with a picture, to open,
  rename, copy or delete. Undo and redo are always on screen.
- **Portrait, landscape and tablets.** Every control stays clear of the status and navigation bars.

## Project status

**Tested.** Automated tests cover touch, layout on nine screen sizes, editing and export. The full
workflow (create, import a video, animate, play, export to the gallery) has been run on an Android 11
virtual device.

**Not tested yet.** Performance and GPU rendering across many real phones. If something is slow or wrong on
yours, please [open an issue](https://github.com/luckydx109/mobicraft/issues) with the phone model and
Android version.

**Known limits**

- Export runs while the app is open; leaving the app may stop it.
- Playback of 1080p and larger projects runs at reduced resolution; the paused picture is sharp. Heavy
  compositions skip pictures until their frames are cached.
- H.264 and HEVC footage decodes on the phone's video chip. Other formats decode in software.
- Motion tracking and roto brush are left out of the phone interface on purpose.

**Planned**

- Maps, charts and ready-made scenes
- Background export

## Build from source

You need [Rust](https://rustup.rs/) 1.95 or newer, a JDK 17, and the Android SDK with an NDK,
build-tools and a platform.

```sh
rustup target add aarch64-linux-android

export ANDROID_HOME=/path/to/android-sdk
export MOBICRAFT_KEYSTORE=/path/to/your.jks      # a key with the alias "mobicraft"
export MOBICRAFT_KEYSTORE_PASS=your-password

packaging/android/build-apk.sh Mobicraft.apk
```

On Windows, use `build_desktop_android.ps1`.

To try the phone interface on a computer, without a phone:

```sh
EFFECTCRAFT_MOBILE_UI=1 cargo run --release -p effectcraft
```

To run the interface tests:

```sh
cargo test -p effectcraft-ui-egui --test phone
```

### Where things are

| Path | Contents |
|---|---|
| [`crates/ui-egui/src/mobile*.rs`](crates/ui-egui/src) | The phone interface |
| [`apps/mobicraft`](apps/mobicraft), [`apps/effectcraft-android`](apps/effectcraft-android) | The Android app: start, sound, media picker, gallery, updates |
| [`crates/`](crates) | The EffectCraft engine (0.27): rendering, effects, expressions, export |
| [`packaging/upstream`](packaging/upstream) | Brings in new EffectCraft releases; a daily workflow runs it |
| [`design/mobile`](design/mobile) | The design guide and a touch prototype |
| [`docs/MOBILE_UI.md`](docs/MOBILE_UI.md) | How the phone interface works, and how to take in engine updates |

## Contributing

Bug reports from real phones are the most useful contribution right now. For code, read
[CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) first.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at
your option. Third-party notices are in [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md).

Mobicraft is based on [EffectCraft](https://github.com/storytold/effectcraft), copyright the ArtCraft
Team and the EffectCraft contributors. It is an independent project, not affiliated with or endorsed
by ArtCraft. ArtCraft's name and logos are trademarks of their owner and are not covered by these
licences.
