# Mobicraft phone UI

The phone UI is a separate layer on top of the desktop engine and panels. It is switched on on
Android (or with `EFFECTCRAFT_MOBILE_UI=1` on a desktop, to try it in a narrow window) and never
changes how the desktop UI works.

It follows the design in [`design/mobile/`](../design/mobile/DESIGN.md).

## Screens

- **Home**: New project (name, shape, quality, size, frame rate, length and background on one page), the
  projects with a picture each (open, rename, copy, delete), opening another file, the update card, About
  and licences.
- **Editor**: a top bar (Home, composition, Undo, Redo, All tools, Export), the preview, the play row
  (time, frame back, Play, frame on, Preview, Full screen), the timeline and one bar of tools at the
  bottom. Landscape puts the timeline beside the preview and the tools at the right edge; a tablet shows an
  open tool beside the picture.
- **The bar of tools follows the selection**: nothing selected (add things), a layer (its tools), several
  layers (group, line up, start one after another), a keyframe (easing, copy, delete), a drawing tool (its
  variants, Done).
- **Timeline**: the playhead stands still and time slides under it. A selected layer moves by its bar
  and trims by its ends; hold a name to reorder or choose several; pinch to zoom. While a tool is open, a
  thin strip above it shows the layer's time and keyframes and moves the playhead.
- **Tools** (`mobile_panels.rs`): Add, Transform, Motion, Effects, Text, Shape, Colour, Blend, Mask, Graph,
  Speed, Audio, Parent, Line up, Camera, Layer, Styles, Markers, History, Project files, Preview, All
  tools. Any number is on the dial: tap a value, then drag the dial, or tap again to type. A shape shows its
  usual settings first and the rest at "Show every setting".
- **Motion** (`mobile_motion.rs`): ready movements for coming in, going out and always, and a movement drawn
  with a finger on the preview. All of them write ordinary keyframes or expressions.
- **Export** (`mobile_export.rs`): what to make, size, quality and name on one page; then how far it is, and
  Share when it is in the gallery. The screen stays on meanwhile.
- **All tools** also opens the desktop panels and the menu commands that make sense on a phone.
- **Projects save themselves** about a second after each change (`mobile_home::keep_saved`), into
  `<app files>/Projects`. Exports are copied to the gallery (Android 10 and later).

## Preview and its cache

- **Playback never waits** (`live_preview.rs`): the clock and the sound go on, the viewer shows the newest
  frame that is ready, and the gaps fill on later passes. It plays at a short side of at most 720
  pixels. When even that falls 0.8 s behind, every frame shows as it renders and the sound is held.
  When the sound is not ready, the picture starts without it.
- **One file per project** (`frame_file.rs`, `<app data>/cache/projects/*.frames`): rendered frames are
  written there, up to 512 MB a project and 1 GB together, and updated in place.
- **After an edit only what changed renders again**: the engine names each frame by what it is made of, and
  the frames whose name an edit does not change stay in the file.
- **Video chip** (`crates/media/src/hw_video.rs`, `android_codec.rs`): H.264 and HEVC decode through
  Android's MediaCodec. The first picture is compared with the software decoder's, which also takes
  over when the chip fails or stalls.
- A clip longer than the composition makes the composition longer (`mobile::add_media`).

## Where the code is

`crates/ui-egui/src/mobile.rs` (shell and layout), `mobile_kit.rs` (widgets), `mobile_timeline.rs`,
`mobile_props.rs` (value rows, dial, keypad, colour and list sheets), `mobile_panels.rs` (tools),
`mobile_strip.rs`, `mobile_motion.rs`, `mobile_arrange.rs`, `mobile_view.rs` (Preview), `mobile_files.rs`
(Project files), `mobile_home.rs`, `mobile_projects.rs`, `mobile_comp.rs` (composition settings),
`mobile_menu.rs`, `mobile_import.rs`, `mobile_export.rs`, `mobile_style.rs`, `mobile_update.rs` and
`mobile_icons.rs`; `app/phone.rs` holds what the app does differently on a phone. Tests:
`crates/ui-egui/tests/phone/`. The Android app is `apps/mobicraft` (Rust) and `apps/effectcraft-android`
(`MainActivity.java`: pickers, typing, gallery, share, updates).

## Starting and turning

`MainActivity` keeps the starting screen, or the last picture while the phone turns, until the app says that
a frame of the new size is on screen (`Window` in `apps/mobicraft/src/lib.rs`, `surfaceRedrawNeededAsync`).
So neither shows a black screen.

## Updates

The app reads `download/version.json` on `main`, twice a day at most, or when asked (Home, About). A higher
`versionCode` shows a card on Home; Update downloads the APK, compares its size and SHA-256 and gives it to
Android's installer, which only takes an APK signed with the same key. Projects stay in place.

`packaging/android/release.sh "What is new"` builds that APK, its checksum and `version.json`.

## Building the APK

`packaging/android/build-apk.sh` (Linux) or `build_desktop_android.ps1` (Windows). Always sign with the
same key: Android refuses to update an installed app whose key differs.

## New releases of EffectCraft

The branch `upstream` holds one commit per EffectCraft release and nothing else. `packaging/upstream/sync.sh`
adds the newest release to it and merges it, so only lines that both sides changed can conflict.
`.github/workflows/effectcraft-release.yml` does this every day: it merges a new release, runs the phone
tests, builds the signed APK and opens a pull request. Merging that pull request offers the update to every
phone. If the merge needs a person, it opens an issue with the conflicts.

Edits in EffectCraft's own files are marked `MOBILE-HOOK`; keep them few and small. Also ours in shared
places: `device_latency` in `apps/effectcraft/src/audio_out.rs`, the video chip in `crates/media`
(`hw_video.rs`, `android_codec.rs`), Android's folders in `crates/engine/src/footage/media_browser.rs`, and
the `mobicraft` and `phone` entries in `xtask`.

## Known limits

- Leaving the app during an export may stop it: there is no background service yet.
- Motion tracking, roto and other desktop-only features are left out (`mobile_menu::hidden`).
- The desktop panels under All tools keep their desktop layout.
- Checked with headless tests and on an Android 11 virtual device; on real phones only by its first users.
