# Mobicraft phone editor: design

This folder is the design of the phone app. Open `index.html` in a browser to use it; on a phone it
fills the screen. The design is final in layout, sizes, wording and gestures. `engine.js` is only a
stand-in so the design can be touched: export, update, saving and most of the effects are not real here.

| File | What it is | Port it? |
|---|---|---|
| `ui.js`, `ui-more.js`, `app.css` | every screen, control and gesture | yes, into `crates/ui-egui/src/mobile*.rs` |
| `surface-map.json` | the EffectCraft command each control and gesture runs | yes, it is the wiring list |
| `surface.js` | all menu commands and effects, read from EffectCraft's source | no, the app reads the engine's own lists |
| `world.js` | country outlines for the map scenes (Natural Earth, public domain) | when maps are built |
| `engine.js` | stand-in document, sample footage and preview | no, EffectCraft's engine does this |
| `CHECKLIST.md` | the requirement list: where each item is, and what EffectCraft already has | |
| `tools/` | the checks below | keep |

## Rules
1. **Nothing covers the preview or the timeline.** No floating buttons. A tool opens in the lower half, in place of the timeline, and Back returns to it.
2. **The finger never hides the result.** Values are changed on a dial at the bottom, one drag is one undo step.
3. **The bar at the bottom follows the selection.** Nothing selected: things to add. A layer: its tools. A keyframe: easing, copy, delete.
4. **Every touch target is at least 34 dp high or wide, normally 44.** Text never runs out of its button.
5. **Black strips stay behind the status and navigation bars.** Read their real height from the phone (window insets); 28 and 24 or 48 dp are only the prototype's values.
6. **Everything is a command.** The UI never edits the document itself, so undo, history and future features keep working.

## Layout
| | Phone upright | Phone sideways | Tablet (760 dp and wider, 560 dp and higher) |
|---|---|---|---|
| Top bar, 48 dp | home, composition, undo, redo, more, Export | same | same |
| Preview | above, 52% for tall comps, 40% for wide | left | above |
| Play row, 48 dp | under the preview | under the preview | under the preview |
| Timeline or tool | below | right | timeline below, tool always open at the side |
| Tool bar, 62 dp | bottom, scrolls sideways | right edge, scrolls down | bottom |

The divider can be dragged. On phones shorter than 700 dp the preview shrinks to 32% while a tool is
open. On narrow sideways phones the layer names start as icons. `layout()` in `ui.js` has the exact numbers.

Colours and fonts are the variables at the top of `app.css`: neutral dark greys so footage colours read
true, one accent (`--acc`), Inter for text, JetBrains Mono for numbers.

## Gestures
| Where | Gesture | Result |
|---|---|---|
| Preview | tap / double tap | select a layer / open its main tool |
| Preview | drag, corner, C handle | move, scale, rotate, with snapping |
| Preview | two fingers | zoom and pan the view, never the layer |
| Timeline | drag a bar, drag its white grips | move, trim |
| Timeline | two fingers | zoom in time |
| Timeline | hold a layer's name, then drag / let go | reorder / choose several layers |
| Timeline | drag a diamond | move a keyframe |
| Timeline | drag anywhere except the selected bar or a diamond | scrub: the playhead stays in place and time slides under it |
| Ruler | drag / tap | scrub / jump there |
| Layer strip | drag | scrub |
| Timeline, corner diamond | tap | add or remove a keyframe on the marked property; the arrows go to the next one |
| Time | drag / tap | step frames / type a time |
| Any number | drag it, or tap it | change the value, or put it on the dial and then type it |
| Dial | drag | change the value |
| Graph | drag a round handle | shape the easing |
| Property name | tap | loop, wiggle, expression, follow another layer |
| Preview, Transform open | drag the motion path or its middle dot | move or curve the path |
| Preview, pen | tap, drag a point, drag a handle | add, move, curve |
| Preview, Camera open | drag | pan, orbit, dolly or roll |

When a row is reordered, move the row; do not rebuild the list under the finger, or the phone drops the touch.

## What the After Motion recording changed (28 December 2026)
Looked at through stills of the person's recording; ideas only.

| After Motion | Here |
|---|---|
| Playhead stays in place, the timeline slides | taken over: any drag on the timeline scrubs, so the small ruler is no longer the only way |
| `‹ ◇ ›` always in the timeline's corner once a layer is chosen | taken over; the marked row shows which property it keys |
| Each value is a wheel in its own row, no choosing first | taken over: drag the number itself; the big dial stays for fine work |
| New project to editor: 5 taps with media review and trim | 2 taps, media is added later from Add |
| Property rows about 26 dp high, tool names cut off | 40 to 46 dp rows, names readable |
| Settings, preview quality, layer view and quick tools spread over dialogs | one More menu and one preview menu |
| Plan and sign-up screens before the editor | none |

## Left out on purpose
Motion and camera tracking, Roto Brush, warp stabilizer, face tracking, content-aware fill, Mocha,
scripts and desktop window layouts. The list is in `tools/extract_surface.py` (`HEAVY_*`); keep it in
step with `mobile_menu::hidden`.

## Getting new EffectCraft features: the Update button
A phone cannot build the app from source, so the work happens on GitHub and the button installs the result.

1. A scheduled workflow sees a new EffectCraft release and runs `mobile-sync/sync.py`.
2. If files conflict, it opens a pull request for a person or an AI to finish. Otherwise it goes on by itself.
3. `check_surface_map.py` proves that every touch control still has its command. `extract_surface.py --since` lists what is new.
4. Tests run, then a signed APK is built and put on Mobicraft's GitHub releases.
5. The app's Update button compares versions, downloads that APK, checks its signature and asks Android to install it. Projects stay in place.

New commands and effects need no new screen: the app builds "All tools" and "Add effect" from the engine's own
lists, and marks new entries until someone gives them a touch control. The workflow and the real button are **not built yet**.

On 28 December 2026 this repo was at EffectCraft 0.14.0 and upstream at 0.27.1. A dry run of the sync
found 9 files with conflicts, four of them in `crates/export` and four in `crates/ui-egui`.

## Licence duties
EffectCraft is MIT or Apache-2.0: keep its licence text, `NOTICE` and attribution in the app (Settings, Open source).
The ArtCraft name and logos are trademarks and not covered. Mobicraft must ship without them, must not
suggest it is endorsed, and may say in plain text that it is based on EffectCraft by the ArtCraft team.
The icons here are original line drawings; no code, artwork or other assets come from other mobile editors.

## Checks
```
node design/mobile/tools/check_layout.js      # 54 screens x 2 navigation bars x 11 sizes: nothing off screen, covered, cut off or too small
node design/mobile/tools/check_touch.js       # every gesture with real touches, every button; add media files to test import
python3 design/mobile/tools/check_surface_map.py [effectcraft_dir]
```
Both browser checks need Playwright. They run in Chromium with simulated touches, so the app itself still
has to be tried on real phones.

## Order for porting
1. Sync to the latest EffectCraft, so the port is done once.
2. `mobile_kit.rs`: tokens, dial, chips, rows, sheet. Then `mobile.rs`: the layout table above.
3. Timeline and preview gestures, then the tool panels, then Home, Media, Export, Update.
4. Repeat both checks against the app through the control channel (every widget has an automation id).
5. Build the APK last and test it on phones.
