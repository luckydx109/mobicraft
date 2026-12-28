# Mobicraft phone UI

The phone UI is a separate layer on top of the desktop engine and panels. It is switched on on
Android (or with `EFFECTCRAFT_MOBILE_UI=1` on a desktop, to try it in a narrow window) and never
changes how the desktop UI works.

It follows the design in [`design/mobile/`](../design/mobile/DESIGN.md).

## Screens

- **Home**: New Project (name, presets, size, frame rate, length, background), Open Project, recent
  projects, About and licences.
- **Editor**: a top bar (Home, composition, Undo, Redo, All tools, Export), the preview, the play row
  (time, frame back, Play, frame on, Preview options, Full screen), the timeline and one bar of
  tools at the bottom. Landscape puts the timeline beside the preview and the tools at the right
  edge; a tablet shows an open tool beside the picture.
- **The bar of tools follows the selection**: nothing selected (add things), a layer (its tools), a
  keyframe (easing, copy, delete), a drawing tool (its variants, Done).
- **Timeline**: the playhead stands still and time slides under it. A selected layer moves by its bar
  and trims by its ends; hold a name to reorder or choose several; pinch to zoom.
- **Tools** (`mobile_panels.rs`): Add, Transform, Effects, Text, Shape, Colour, Blend, Mask, Graph,
  Speed, Audio, Parent, Camera, Layer, Styles, Markers, History, All tools. Any number is on the
  dial: tap a value, then drag the dial, or tap again to type.
- **All tools** also opens every desktop panel and every menu command.
- **Projects save themselves** about a second after each change (`mobile_home::keep_saved`), into
  `<app files>/Projects`. Exports are copied to the gallery (Android 10 and later).

## Preview and its cache

- **Playback never waits** (`live_preview.rs`): the clock and the sound go on, the viewer shows the newest
  frame that is ready, and the gaps fill on later passes. It plays at a short side of at most 720
  pixels. When even that falls 0.8 s behind, every frame shows as it renders and the sound is held.
  When the sound is not ready, the picture starts without it.
- **One file per project** (`frame_file.rs`, `<app data>/cache/projects/*.frames`): rendered frames are
  written there, up to 512 MB a project and 1 GB together, and updated in place.
- **After an edit only what changed renders again** (`crates/render/src/changed.rs`): the old and the
  new project are compared, and frames that look the same keep their picture.
- **Video chip** (`crates/media/src/hw_video.rs`, `android_codec.rs`): H.264 and HEVC decode through
  Android's MediaCodec. The first picture is compared with the software decoder's, which also takes
  over when the chip fails or stalls.
- A clip longer than the composition makes the composition longer (`mobile::add_media`).

## Where the code is

`crates/ui-egui/src/mobile.rs` (shell and layout), `mobile_kit.rs` (widgets), `mobile_timeline.rs`,
`mobile_props.rs` (value rows, dial, keypad, colour and list sheets), `mobile_panels.rs` (tools),
`mobile_home.rs`, `mobile_menu.rs`, `mobile_viewbar.rs`, `mobile_import.rs`, `mobile_export.rs`,
`mobile_style.rs`. Tests: `crates/ui-egui/tests/ui_mobile*.rs`. Android-only host code:
`apps/effectcraft/src/storage_access.rs` and `MainActivity.java` (pickers, typing, gallery).

## Building the APK

`packaging/android/build-apk.sh` (Linux) or `build_desktop_android.ps1` (Windows). Always sign with the
same key: Android refuses to update an installed app whose key differs.

## Edits in shared files (re-apply after updating from the desktop repository)

Each is marked `MOBILE-HOOK` or is listed here; everything else in those files is the desktop code.

| File | Edit |
|------|------|
| `crates/ui-egui/src/lib.rs` | `pub mod mobile*;` lines; in `frame()` a `if mobile::active() { mobile::show(...) } else { …desktop… }` around the menu bar/header/dock; `mobile::toast_lift`; `Hooks.media_access` field; `Playback.live`, `advance_live`, `fill_file`, `follow_project_file` |
| `crates/ui-egui/src/frames.rs` | the project's frame file: `set_file`, `note_edit`, `refile`, `pace_ms` |
| `crates/media/src/pool.rs` | `with_deep_stack` for VP9 and AV1 (the video chip registers itself: `hw_video::register`) |
| `crates/ui-egui/src/panels/viewer.rs` | three `MOBILE-HOOK`s: no breadcrumb row, no bottom bar when `mobile::active()` |
| `crates/ui-egui/src/panels/timeline.rs` | `mobile` flag: toolbar row + narrower layer controls, touch pan/pinch, wider scroll bar, double-tap hook (`MOBILE-HOOK`), footer text |
| `crates/ui-egui/src/icons.rs` | `Scissors`, `Duplicate`, `Undo`, `Redo` icons |
| `crates/engine/src/media_browser.rs` | Android shared-storage folders (Camera, Pictures, Movies, Downloads, Music) |
| `apps/effectcraft/src/lib.rs` | Android: no forced 1.5 scale, `set_data_dir`, `media_access` hook |
| `apps/effectcraft/Cargo.toml`, `Cargo.lock` | `jni`, `ndk-context` (already in the lock via android-activity) |
| `apps/effectcraft-android/.../AndroidManifest.xml` | package, label, theme, `screenOrientation="fullUser"`, `configChanges` |

To merge a desktop update: take the new desktop files, then re-apply the table above (search for
`mobile::` and `MOBILE-HOOK`). The mobile modules only use stable crate-internal calls
(`menus::invoke`, `Session::execute`, `panels::show`, `viewer_tools` labels).

## Known limits

- Leaving the app during an export may stop it: there is no background service yet.
- Tracking, roto and other desktop-only features are hidden (`mobile_menu::hidden`,
  `mobile_panels.rs`).
- The desktop panels under All tools keep their desktop layout.
- HEVC, AV1 and WebM export need the `extra-codecs` feature, which the phone build leaves out to stay small.
- Checked with headless tests and on an Android 11 virtual device, not yet on real phones.
