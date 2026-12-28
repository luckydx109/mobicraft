# After Effects level checklist

Requirement list of 28 December 2026, checked against the design and the EffectCraft 0.14.0 code in this
repo. **Engine** says whether EffectCraft has the feature: yes, partly, or no. It does not say that the
feature was tested on a phone: nothing here has been, and that is the job of the working app.

| Item | Where it is on the phone | Engine |
|---|---|---|
| **1. Basic animation** | | |
| Position, scale, rotation, opacity, anchor | Transform | yes |
| Keyframes, easy ease, interpolation | diamond on each row; tap a keyframe for easing | yes |
| Value graph, speed graph | Graph, button at the top switches | yes |
| Motion path editing | Transform, then drag the path in the preview | yes |
| **2. Camera and 3D** | | |
| Pan, orbit, dolly, roll, zoom | Camera: choose one, drag in the preview | yes |
| Depth of field, lens | Camera | yes |
| 3D layers, 3D position, perspective | Transform, 3D layer | yes |
| Camera on a null, 2.5D depth | Camera, Set up | yes |
| **3. Shapes** | | |
| Rectangle, circle, polygon, star | Add, Shape | yes |
| Pen, Bezier paths, path animation, morphing | Add, Shape, Pen path; Shape, Edit points and Morph | yes; one-tap Morph is new work |
| Trim paths, stroke, fill, gradient, repeater | Shape | yes |
| Vector import | Add, From phone | yes (SVG) |
| **4. Text** | | |
| Tracking, fonts, stroke | Text | yes |
| By letter, word, line; reveal; presets | Text, Animate by | yes |
| Text on a path, text as a mask | Text, Follow a path; Blend, Track matte | yes |
| Animated counters | Text, Count a number | partly: Numbers effect and expressions, one-tap version is new work |
| **5. Masks and compositing** | | |
| Masks: feather, expansion, opacity, path, several, inverted | Mask | yes |
| Alpha and luma matte, 38 blend modes | Blend | yes |
| Adjustment layers, pre-comps, nesting | Add; Layer, Pre-compose | yes |
| **6. Effects** | | |
| Blurs, glow, shadow, noise, sharpen, distortion, vignette, curves, hue, contrast | Effects, search or category | yes |
| Motion blur | Layer; preview options | yes |
| Chromatic aberration | Effects | partly: VR Chromatic Aberrations, or channel offset |
| LUT, green screen | Effects: Apply Color LUT, Screen Key | yes |
| **7. Documentary and infographics** | | |
| World map, country, pins, route, map zoom | Add, Maps and charts | **no**, new work |
| State maps | same place, needs more map data | **no**, new work |
| Bar, line and pie charts from typed data | Add, Maps and charts | **no**, new work |
| Date timeline, newspaper, image reveal, name title, HUD, diagram label | Add, Maps and charts | parts yes; the ready scenes are new work |
| **8. Advanced** | | |
| Nulls, parenting, controllers | Parent; Slider Control on a null | yes |
| Expressions, loop, wiggle, follow a value | tap a property's name | yes |
| Particles, animation presets | Effects | yes (54 presets in 0.14, 77 in 0.27.1) |
| **9. Audio** | | |
| Import, several tracks, waveform, trim, fades, volume keyframes | Add, Audio; Audio panel | yes |
| Mark beats | Audio | partly: Audio to Keyframes; markers are new work |
| **10. Timeline** | | |
| Several layers: select, group, stagger, copy, move | hold a layer's name, then tap more | yes |
| Lock, hide, rename, duplicate, order, in and out | row, Layer panel, drag | yes |
| Zoom, scrub, frame steps, snapping | two fingers, ruler, play row | yes |
| Layer and composition markers | Markers; Layer | yes |
| **11. Performance** | | |
| Preview quality, proxies, autosave, recovery, undo | Preview options, Settings, Older versions | yes |
| GPU | nothing to set | yes on PC, unproven on phones |
| Real-time 1080p, 4K, 100+ layers, low-end phones | | unknown until measured; no hardware video decoding yet |
| **12. Export** | | |
| MP4, MOV ProRes, GIF, PNG, EXR, WAV | Export | yes |
| 720p to 4K, any size, any frame rate, transparency, sound | Export | yes |
| Progress, stop | Export | yes |
| Keep exporting in the background | Export | **no**, Android service is new work |
| **13. Projects** | | |
| New, open, save, copy, import | Home, Project | yes |
| Missing files, relinking | More, Missing files | yes |
| Send to a computer | project menu | yes, one folder with its media |
| **14. Real projects** | the twelve sample films | to be made in the working app |
| **15. Phone and PC** | | |
| Touch, upright, sideways, tablet | whole design | design tested; app not yet |
| Same project on phone and PC | | yes when both run the same version |

Left out on purpose: motion and camera tracking, Roto Brush and other heavy analysis.

The world map uses Natural Earth outlines (public domain). It draws disputed borders its own way, which
matters in some countries, India among them. Before maps ship, choose a border set that fits the audience.
