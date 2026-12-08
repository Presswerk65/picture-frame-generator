# Changelog

## [Unreleased]

### Added
- "Reset view" button in the top right corner of the 3D preview (or double-click the view) restores the initial rotation and zoom.

- Texture drop-down with a swatch of every pattern; the selected pattern is shown with a thumbnail and a larger preview below.
- Frame shape, edge profile, hanger, stand and joint type are chosen from small pictures instead of lists.
- Light and dark appearance (follows the system by default; can be chosen in the top right corner next to the language).
- Summary above the preview with the key dimensions (outer size, depth, visible window, rebate, number of parts); further notes can be folded away.
- "Generating…" indicator while a larger design is being calculated, and a short confirmation after export and save.
- Undo and redo of setting changes (Edit menu, Ctrl+Z and Ctrl+Shift+Z or Ctrl+Y). Dragging a value or typing into a field counts as one step.
- "Open recent" in the File menu with the last five opened or saved configurations.
- A configuration file (.json) can be dragged onto the window to open it.
- The window size, light/dark choice, folded sections, output folder, chosen slicer and the last settings are kept for the next start ("New" still starts from the defaults).

### Changed
- Redesigned user interface: one warm accent colour taken from the wood of the preview, collapsible settings sections with aligned values and units, a dot and reset button (⟲) on sections that differ from the defaults, warnings in clearly marked yellow boxes, parts as tabs above the preview and "Export STL files" as the one prominent button at the bottom right.
- The language switch moved to the top right corner.
- A failed export names the output folder in the error message.
- The 3D preview fits the part to the view, is lit by a key and a fill light, shows the print bed as a plate with a 10 mm grid and is drawn smoothed (anti-aliased) as soon as the view stops moving.
- New typeface (Inter, embedded) with semibold headings, and clearer icons (Phosphor).
- Parts that do not fit into the part strip above the preview are hinted at by faded edges with arrow buttons.
- Light appearance: selected items are marked with an accent outline, clearly different from the yellow warnings.

### Fixed
- A design error (e.g. frame too narrow) no longer disappears after a moment and leaves an endless spinner; it stays visible until the settings are fixed.
- Hidden keys are now springy and tapered: the key and its recess taper by about 4°, and each key head has a slot so it springs in. The heads are slightly wider than the recess, so the key wedges in, presses on the dovetail flanks and pulls the mitres tight. The keys are exported wide side down; press them in narrow side first.
- The visible (wide) side of each hidden key is marked with a debossed "T" (top), so it is clear which way round the key goes in.

### Removed
- Sawtooth hanger: the integrated keyhole is the only hanger. Configuration files that still select the sawtooth hanger open with the keyhole.
- Clip-on feet on the bottom rail: the stand legs hooked in at the back are the only stand. Configuration files that still select the clip-on feet open with the stand legs.

## [0.4.0] – 2026-12-06

### Added
- New stand "Stand legs (hooked in at the back)": two legs hook into slots in the back of the side rails and support the frame at the selected tilt. They lock when pushed down and can be taken off for hanging. The front wall is made thicker if needed so the slots have room; if the stand legs need the space, hangers in the side rails are left out. The clip-on feet on the bottom rail are still available.
- "Open in slicer" button (and File menu entry, Ctrl+Shift+E): exports the files and opens the STL files directly in the slicer. PrusaSlicer, OrcaSlicer, Bambu Studio, UltiMaker Cura and SuperSlicer are found automatically (Linux also as Flatpak); any other program can be chosen.
- A reset button (⟲) next to each settings section restores the defaults of that section.

### Removed
- Turn buttons (on top and recessed) as back panel fixing: the back panel is always held by the flush snap tabs. Configuration files that still contain the old setting can be opened.

## [0.3.0] – 2026-12-06

### Added
- Hanger position: hangers can be placed in the rail on the short side (frame hangs portrait), on the long side (landscape) or – the default – on both at the same time, so the frame can be hung portrait or landscape. Two check boxes in the user interface.
- Number of hangers per rail: one in the middle or two. A rail that is split in the middle always gets two; on curved rails (oval) two hangers move closer together or, if there is no room, one is used.

### Changed
- Two hangers are no longer chosen automatically for wide frames; the number is now a setting (default 1).
- The README shows a screenshot of the user interface.

## [0.2.0] – 2026-12-05

### Added
- Front texture: a pattern (waves, grooves, knurl, weave, honeycomb, bricks, dimples, hammered, wood grain, stucco) or an own grey scale image is pressed into the front of the frame, with depth, size, rotation, margin, resolution and invert settings and a pattern preview. Inspired by BumpMesh.

## [0.1.1] – 2026-12-05

### Added
- Ready-to-run downloads for **Windows**, **macOS** (Apple silicon and Intel) and **Linux**, built automatically by GitHub Actions for every release.
- Continuous integration: the test suite runs on Linux, Windows and macOS for every push.

### Changed
- The default output folder and the file dialogs start in the user's home folder on all systems (previously only where `HOME` is set, i.e. not on Windows).
- The Linux binary now runs on older distributions as well (built against glibc 2.35).

## [0.1.0] – 2026-12-05

First release.

- Frame shapes: rectangle, rounded corners, octagon, oval – with flat, chamfered or rounded front profile
- Large frames are split automatically to fit the print bed, joined by dovetails at the side centres, 45° mitres with hidden bow-tie keys, or 45° mitres with dowel pins; optionally always split into 4 pieces
- Back panel fixing: flush snap tabs (default, no extra parts), turn buttons on top, or recessed turn buttons
- Integrated keyhole or sawtooth hanger, clip-on stand feet with adjustable tilt
- Optional glass/acrylic pane
- Printer presets for all current Prusa and Bambu Lab printers
- 3D preview of each part or of the complete assembled frame
- File menu to save and open configurations
- English and German user interface, instructions and messages
