# Picture Frame Generator

A Rust application that generates parametric picture frames as **STL files optimized for 3D printing**.
The frame assembles **without tools and without glue**.

![Picture Frame Generator: settings on the left with a reset button per section, 3D preview of the assembled frame with stand legs on the right, export and "Open in slicer" at the bottom](docs/screenshot.png)

## Features

- **Picture size**: any size in mm or a preset format (9×13 cm up to A4), portrait or landscape
- **Frame shape**: rectangular, rounded corners, octagonal, oval
- **Front edge profile**: flat, 45° chamfer or rounded; optional chamfer on the window edge
- Adjustable **frame width**, picture overlap, front wall, picture and back panel thickness
- **Front texture** (displacement map, inspired by [BumpMesh](https://bumpmesh.com/)): waves, grooves,
  knurl, weave, honeycomb, bricks, dimples, hammered, wood grain, stucco or your own grey scale image
  (dark = deep); adjustable depth, size, rotation, smooth margin, resolution and invert. As the front
  lies on the print bed, the texture is pressed *into* the surface – no supports, the face stays flat
  on the bed
- Optional **glass/acrylic pane** (checkbox, off by default) with adjustable thickness
- **Back panel fixing** with snap tabs: spring tabs in the back panel click into pockets in the
  rebate wall – completely flush, no extra parts, no extra depth
- **Hanger**: integrated keyhole or integrated sawtooth hanger, recessed into the rail on the
  short side (hangs portrait), the long side (hangs landscape) or both at the same time (default:
  the frame can be hung portrait or landscape);
  one hanger in the middle or two per rail
- **Stand**: stand legs hooked into the back of the side rails, with adjustable tilt
- **Joint type** for split frames:
  - *Dovetail*: pieces are joined at the centre of the sides (2 or 4 pieces)
  - *Hidden key, 45° mitre*: corners are mitred like a classic wooden frame and joined by
    bow-tie keys pressed in from the back, invisible from the front (2, 4, 6 or 8 pieces)
  - *Separate dowel pins, 45° mitre*: mitred corners joined by printed dowel pins inside the mitre
    faces, completely hidden and also aligning the pieces in depth (2, 4, 6 or 8 pieces)
- **Automatic splitting**: if the frame is larger than the print bed it is split (long pieces may
  be placed diagonally on the bed); optionally the frame is always split into (at least) 4 pieces: dovetails at the side centres or four mitred bars
- **Printer presets** for all Prusa and Bambu Lab printers (bed size can also be entered manually)
- 3D preview (z-buffer renderer) of each part in print orientation, or of the complete assembled frame including the stand (checkbox "Complete frame"); "Reset view" (or a double-click) restores the initial camera
- Exports all STL files plus assembly instructions and the configuration
- **Open in slicer**: exports and opens the STL files directly in PrusaSlicer, OrcaSlicer, Bambu Studio, UltiMaker Cura or SuperSlicer (found automatically, also as Flatpak) or any other chosen program
- **Reset buttons** (⟲) next to each settings section restore its defaults
- **File menu**: new, open and save configurations (JSON, also the `config.json` written with the STL files), choose the output folder, export, open in slicer – with keyboard shortcuts (Ctrl+N/O/S, Ctrl+Shift+S, Ctrl+E, Ctrl+Shift+E, Ctrl+Q); the window title shows the file name and unsaved changes
- **Languages**: English and German (user interface, messages and instructions); defaults to the system language

## Usage

1. Enter the picture size (or pick a format) and adjust frame, texture, hanger and stand.
   The ⟲ button next to a section heading restores its defaults.
2. Check the parts in the 3D preview – one by one in print orientation, or tick
   "Complete frame" to see the assembled frame.
3. Click **Export STL files**, or choose a slicer at the bottom and click **Open in slicer**
   (Ctrl+Shift+E) to export and load the STL files straight into it. A slicer that is not found
   automatically can be chosen with "Other program…".
4. Print the parts and assemble them as described in `instructions.txt`.

## Tool-free design

| Part | How it works |
|---|---|
| Frame | printed face down; rebate for glass, picture and back panel |
| Frame pieces (dovetail) | dovetail joints pushed together vertically; glass and back panel also keep the pieces aligned |
| Frame pieces (mitre, dowels) | 45° mitres; printed dowel pins sit in holes perpendicular to the mitre faces; the holes have a teardrop profile (45° roof) so they print without supports |
| Frame pieces (mitre, key) | 45° mitres; a printed bow-tie key is pressed into a recess spanning the joint on the back and locks both pieces; the recess does not reach the front |
| Back panel | sits flush in the rebate |
| Snap tabs | a slot behind each panel edge forms a spring beam with a nub (45° lead-in on the picture side); press the panel in, release by pushing the beam inwards through the slot |
| Hanger | keyhole or sawtooth slot built into the frame, with a pocket for the nail head |
| Stand legs | a hook on each leg drops into a slot in the back of a side rail; pushed down it locks, pushed up it comes off again (e.g. for hanging the frame) |

## Print optimization

- All parts are already in print orientation and need **no supports**
- Slopes (chamfers, roundings) are real surfaces, not staircases
- Rounded profile: its lower part is a 45° chamfer, so there is no overhang
- Keyhole pocket with a 45° transition to the lip
- Meshes are watertight and manifold (every edge used exactly twice), which the tests check

## Download

Ready-to-run versions for Windows, macOS and Linux are attached to each
[release](https://github.com/Presswerk65/picture-frame-generator/releases/latest). The macOS packages can follow a
little later than the others.
Unpack and start `picture-frame-generator`. Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Build and run

```sh
cargo build --release
./target/release/picture-frame-generator            # graphical user interface
```

Without the user interface:

```sh
picture-frame-generator default-config > frame.json        # create a configuration, then edit it
picture-frame-generator export -c frame.json -o output/    # write the STL files
picture-frame-generator export --width 130 --height 180    # defaults with a custom picture size
picture-frame-generator export --language german          # German messages and instructions
```

## Output

| File | Contents |
|---|---|
| `frame.stl` or `frame_piece_N.stl` | frame (split if necessary) |
| `back_panel.stl` or `back_panel_piece_N.stl` | back panel |
| `hidden_keys.stl` | bow-tie keys (key joint only) |
| `dowel_pins.stl` | dowel pins (dowel joint only) |
| `stand_legs.stl` / `stand_leg.stl` | stand legs (if selected; `stand_leg.stl` is printed twice if both do not fit on the bed) |
| `instructions.txt` | printing and assembly instructions |
| `config.json` | parameters used |

## Code structure

- `src/extrude.rs`: geometry engine. Layers with corresponding contours become one watertight mesh
  (constrained Delaunay triangulation per z plane, side walls without T-junctions)
- `src/design.rs`: construction of all parts
- `src/gui.rs`: user interface (egui) with 3D preview
- `src/mesh.rs`: mesh, STL export, watertightness check
- `src/params.rs`: parameters

## Tests

```sh
cargo test --release
```

The tests generate every combination of shape, profile, hanger (incl. sides and number) and stand, plus split large formats,
and check every mesh for watertightness, positive volume and fit on the print bed.

## Releasing

Raise the version in `Cargo.toml` and `Cargo.lock`, turn the "Unreleased" section in `CHANGELOG.md` into
`## [x.y.z] – date` and push to `master`. The release workflow then creates the tag and the GitHub release.
