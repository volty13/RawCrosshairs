# RawCrosshairs 1.0.0

Choose a TF2 class, pick a weapon and preview its crosshair at game size. RawCrosshairs is a standalone Windows x64 editor written in Rust.

**[Download RawCrosshairs 1.0.0 for Windows](https://github.com/volty13/RawCrosshairs/releases/download/v1.0.0/RawCrosshairs-1.0.0.exe)** · [Release notes and checksum](https://github.com/volty13/RawCrosshairs/releases/tag/v1.0.0) · [Credits](CREDITS.md)

Run the executable directly. It scans your Steam libraries and reads existing crosshair packs from `tf/custom`. You can preview, queue and export designs offline. **Install / Update** writes the queued changes to TF2.

![Scout’s Scattergun with the crosshair preview dropdown open](docs/crosshair-picker.png)

## Try a green Crosshair 7 on Scout

1. Choose **Scout → Scattergun**. Select a class across the top and a weapon below the scene. The editor remembers the last weapon you opened for each class during this session.
2. Click **Browse** or press **Ctrl+F**, type `crosshair 7` and press **Enter**. You can also import your own transparent PNG or static VTF.
3. Set **Scale** to **46**, leave **Scaling** on **Baked** and choose **Auto**. Click the green swatch or pick **Override** and enter `00FF00`. Hold **Space** to compare the original color.
4. Press **F** to judge the size in fullscreen. You can keep editing in the upper-right panel. Press **H** to hide or restore the panel.
5. Leave every slot unchecked and click **Apply to Scattergun**. This queues one weapon group. Open **Review & install** to check it, then follow [Install and set up TF2](#install-and-set-up-tf2).

To make a standalone VTF instead, click **Export** at any point and choose a destination. The editor creates a new folder containing the VTF and matching VMT under `materials/vgui/replay/thumbnails`, a `preview.png`, a `crosshair-block.txt` snippet and placement notes. Keep the material files together. The snippet goes inside a complete weapon script.

## Find TF2 and your installed crosshairs

- Click the **gear** beside the theme button in the upper-right corner to open **TF2 setup**. It shows the detected game folder, loaded script count, saved scale and RGB, and scan warnings. If detection fails, the gear shows a **Locate TF2** tooltip. Click the gear, then **Choose TF2 folder**. Select `Team Fortress 2` or its `tf` subfolder. Choosing a folder keeps imported artwork, drafts and queued crosshairs. Resolve queued explosion edits before switching games.
- **Review loadout** shows the current assignments when nothing is queued. Click a weapon name or its crosshair to edit it. Hover a weapon in the main window to see its script filename and any other items sharing that script.
- **Rescan** reloads external changes. Install or discard queued edits before rescanning or restoring a backup.
- The class tabs use TF2's bundled leaderboard icons, available offline. Weapon rows show a thumbnail of the crosshair when space allows. The thumbnail follows the draft, queued or installed design. The interface icons work without a TF2 installation.
- The moon or sun button switches between the default light theme and dark theme. The controls use Phosphor icons. The app icon comes from `defaults/crosshair7.vtf`.

## Browse the library

Click the current design or **Browse** to open a dropdown with each crosshair’s name under its preview. Scroll to browse, hover for details, or click the thumbnail or name to try it on the selected weapon. **Esc** or a click outside closes the dropdown without changing your preview. The same picker works in fullscreen.

Type to filter the previews. Search ignores case, spacing and punctuation. Exact matches come first, so typing `crosshair 7` finds `crosshair7` before `smallcrosshair7`. Use **↑** and **↓** to move between rows. With an empty search, **←** and **→** move between thumbnails. Press **Enter** to preview the highlighted design. The collection menu beside search starts on **All** and keeps your query when you switch collections.

| Collection | Contents |
| --- | --- |
| **All** | All available designs. An installed asset and matching built-in asset can share one thumbnail. |
| **Favorites** | Click a star to add or remove a favorite. Stars appear beside the current design and when you hover over a thumbnail. |
| **Recent** | Up to 12 recently selected designs, newest first. |
| **Defaults** | 193 editable images, three movement-reactive crosshairs and **None**, available offline. |
| **TF2 stock** | Six weapon designs read from `materials/sprites/crosshairs.vtf` in the game's `tf2_textures_dir.vpk`. |
| **Installed** | Sprites found in the selected game's custom packs. |
| **Imported** | PNGs, VTFs and still copies of reactive frames opened in this session. |

When space allows, the editor shows a row of shortcuts starting with favorites and recent designs. It saves the theme and display names of favorites and recent designs in `%LOCALAPPDATA%\RawCrosshairs\preferences.txt`. This file contains no imported image data or paths. Reopen an imported image to use it in another session.

**Stock** previews the selected weapon's original TF2 design at scale 32. The reset arrow restores its queued edit, installed assignment or original stock design. Without game artwork the editor uses a sample. To resize stock designs together, open **TF2 setup → Stock crosshairs**, set the scale from 8 to 96 and click **Queue for unassigned weapons**. Each weapon keeps its own shape. This skips existing custom scripts, assignments, drafts and queued crosshair edits.

**None** hides a crosshair. Search for `reactive` to find `crossanim_basic`, `crossanim_basicOL` and `crossanim_grad`. Use the frame slider to inspect their artwork. TF2 controls the live movement effect. Apply and Export keep the original VTF and its material proxies. Choose **Edit this frame as a still** to make an independent image with scale and color controls.

## Drafts, assignments and shared weapons

A **Draft** has an amber dot. Switch weapons freely and return to pick up where you left off. **Apply** or **Ctrl+Enter** queues the preview for the selected weapons. A green check marks a queued group. If you change a queued design again, the new preview becomes a draft. Apply it again to replace the queued version. **Undo** or **Ctrl+Z** reverses the last queue change. Drafts and the queue last only for this session. The editor asks before closing with unsaved edits.

Under **Apply to**, choose any combination of slots. The button names the target and shows the group count for bulk edits. Slot choices **clear after Apply and when switching weapons**. The **Only** checkbox follows the selected class and affects checked slots. **Clear** unchecks the slots immediately.

| Selection | What Apply queues |
| --- | --- |
| No slots checked, with either class setting | Current weapon only |
| Only Scout + Primaries | Four Scout primary groups |
| Only Scout + Primaries + Secondaries | Eight Scout primary and secondary groups |
| Primaries, with Only Scout unchecked | 24 primary groups across all nine classes |
| Only Scout + All slots | All 12 Scout groups |
| All slots, with the class restriction unchecked | All 62 weapon scripts |

**Misc** covers building and sapper placement. TF2 shares some scripts across classes, including throwables, the Half-Zatoichi and building placement. Hover Apply or check the class labels in review to see the affected groups.

## Install and set up TF2

1. Close TF2. Open **Review & install** and check **Queued**. Each row represents one script, even when it includes both a crosshair and an explosion edit. Review lists source packs, overlapping scripts and how many scripts need built-in templates. **Remove** clears that group's queued changes. **Discard all** clears the queue. Both actions keep newer, unapplied drafts.
2. If the saved global scale differs from 32, switching TF2 to 32 can resize other crosshairs. When available, select **Also keep other crosshairs at their current size** to include other recognized designs. Review lists the extra scripts under **Keep current size**. This option starts off.
3. Click **Install / Update**. The editor writes `tf/custom/crosshairs`, then reloads the pack. Check [Files and recovery](#files-and-recovery) if another pack uses the same scripts or the destination is protected.
4. For a crosshair install, choose **Copy console settings** on the success screen or in **TF2 setup**. Start TF2, record your old values and paste the following command into its console. The editor leaves your config unchanged.

```text
cl_crosshair_file ""; cl_crosshair_scale 32; cl_crosshair_red 255; cl_crosshair_green 255; cl_crosshair_blue 255; crosshair 1
```

**Why 32 and white?** Each weapon's assets already specify its intended size. A larger global scale enlarges it again. The empty global file lets weapon assignments show. White RGB preserves the chosen colors, so the green Scattergun can coexist with white crosshairs on other weapons. These console settings affect every weapon.

## Shortcuts

Use these in the editor with text fields and dialogs closed unless indicated.

| Key | Action |
| --- | --- |
| **Ctrl+F** | Open the library with search focused |
| **Ctrl+O** | Import a PNG or VTF. You can also drop a file on the editor. |
| **Ctrl+Enter** | Apply the current preview to the selected targets |
| **Ctrl+Z** | Undo the last queue change |
| **1–9** | Switch classes in tab order, from Scout to Spy |
| **F** or **F11** | Toggle fullscreen. Double-clicking the windowed scene also enters fullscreen. |
| **H** | Hide or restore the fullscreen controls |
| **Mouse wheel** | Adjust scale over the unobstructed fullscreen scene for static artwork |
| **Space** | Hold to compare the original color at the same size |
| **Esc** | Close a dialog or leave fullscreen |

## Fullscreen preview

The fullscreen panel keeps the class, weapon, scene, crosshair, effect and installation controls in the upper-right corner. Scroll inside the panel to reach the remaining controls. The crosshair stays at the display center and uses physical pixels. Match the desktop and game resolutions to judge size. Fullscreen backgrounds keep their aspect ratio with bars when needed. The windowed view center-crops the bundled scenes. **1×** keeps the crosshair at native size, while **4×** and **8×** magnify just the crosshair.

**Scene** offers Sunshine and Snakewater mid, Scout and Soldier at three distances, a distant scoped headshot and a high rocket jump. Choose **Dark**, **Light** or **Open image** to try a plain background or your own screenshot. **Show scope rim** controls the optional rim and peripheral guide lines on the zoomed scene.

The ten 2560 × 1440 backgrounds were captured in a local TF2 session on cp_sunshine and cp_snakewater_final1, using the mastercomfig Ultra profile, base FOV 90, HUD off and a grounded player viewpoint. Local bots were positioned for the shots. The Soldier jump used an assisted launch. The Sniper was scoped at FOV 20, about 1,265 game units from the target. RawCrosshairs draws the optional rim separately because hiding the match HUD also hides the in-game scope overlay.

## Baking and TF2 scaling

**Baked** calculates the final pixels using the selected filter before writing the texture. **TF2 native** keeps the static artwork at its original resolution and lets TF2's material shader scale it. The preview follows the texture's nearest or linear sampling, including the HUD's subpixel offsets. The upscaling filters and canvas controls are hidden in this mode. You can still change size and color.

Both methods can coexist in one pack. Keep TF2's global scale at **32** with either method. The script sets the display region and a material transform controls how TF2 samples native artwork. Transparent padding allows power-of-two VTF dimensions. Native scaling supports sources up to 2048 px per side, with the displayed region capped at 768 px. The five oversized built-in images use centered crops of empty outer margins.

## Artwork and size

For baked artwork, **Fine tuning → Canvas at scale 32** sets the reference size. For an imported image the initial value is the longer side, limited to 8–256 px. The final square region is the canvas multiplied by the chosen scale and divided by 32, rounded to the closest pixel and limited to 1–768 px. A 64 px canvas at scale 46 gives a 92 px region inside a 128 px VTF. **Visible size** measures the bounding box of nontransparent pixels.

**Auto** examines the cropped artwork and target size. It uses Pixel for hard-edged crosses, including split, dotted, outlined or unequal arms, and point-sampled VTFs. When reducing a sprite, it checks whether nearest-neighbor sampling would erase strokes, gaps or parts of an outline. It switches to area coverage through Crisp if needed. Curved artwork normally uses Crisp. The editor displays the active choice. Auto preserves visible pixels at all 89 integer scales from 8 to 96 on the six tested VTFs. No method can reconstruct all detail at very small sizes.

At scale 46, Pixel keeps the white strokes of the tested smallcrosshair7, smallcrosshair7OL and sniper assets two pixels wide. The curved default_edit_new_outline retains its Crisp rendering. Choose a manual filter for a different look. Manual Pixel may lose thin strokes at small scales. Queued and saved edits retain Auto or the explicit filter. Versions before 0.3.0 recorded a fixed filter. Click Auto to enable it for an older assignment.

**Crisp** smooths edges at the target size. When enlarging a matching pair of outlined, circular brackets, RawCrosshairs fits the original silhouette and white stroke separately. It draws their curves using 64 subpixel samples per edge pixel. The center mark and other artwork use alpha-aware cubic interpolation with bounds to suppress halos. At native size the visible source pixels are preserved. Reductions average the area covered by each output pixel.

**Smooth** uses bilinear interpolation for enlargement and area averaging for reduction. **Pixel** is the former Sharp mode and uses nearest-neighbor sampling. Each mode starts from the original artwork. The 4× and 8× views magnify actual output pixels so you can inspect the edges. Judge normal appearance at 1× or in fullscreen.

**Original** keeps the original colors. **Override** changes only RGB, keeping the center, size, filter, opacity, edge shading and black outlines. A swatch turns on Override. Choose **+** for a custom color, enter a six-digit hex code with or without `#`, or adjust red, green and blue individually from 0 to 255. Every adjustment starts from the original sampled texture so repeated edits cannot accumulate blur. The brightest RGB channel at each pixel determines the strength of the new color. Older saved tints may look a little brighter on colored source artwork. Hold **Space** to compare with the original.

**Fine tuning → Fill dark outlines too** is a separate, optional solid fill. It can make the strokes look thicker. Old Solid assignments still open with this option on. Clear the checkbox to switch back to regular Override. Contrast against a background may affect apparent thickness even with identical coverage.

## Explosion effects

Open **Explosion effects** (**Effects** in compact windows and fullscreen), select all supported weapons or a single group, choose one preset and click **Queue effect**. Review and install as above. Available groups are Rocket Launcher, Air Strike, Direct Hit, Grenade Launcher, Loose Cannon and Stickybomb Launcher. RawCrosshairs reports unavailable scripts and existing mixed effects.

The same preset covers terrain, player or midair blasts and water. **TF2 default** restores the three individual stock particles. The duck preset uses separate red and blue particle names. The other choices are red or blue electric shock, muzzle flash, Pyro pool, Spy sapper and MvM shield impact. Explosion sounds stay intact. An explosion-only install leaves the crosshair block unchanged and needs no console settings.

The installed particle archive contained the eight referenced custom particle IDs. The six script edits were installed, reloaded and checked in a temporary pack. Their appearance in a live match has not been tested. The editor uses [Venom’s workflow](https://github.com/hbivnm/Venom-Crosshairs/blob/master/VenomCrosshairs/FormMain.cs#L229-L311) and [particle choices](https://github.com/hbivnm/Venom-Crosshairs/blob/master/VenomCrosshairs/FormMain.cs#L1089-L1159) as references. [TF2’s explosion code](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/tf/tf_fx_explosions.cpp#L43-L128) determines the active particle.

## Files and recovery

- RawCrosshairs reads loose custom packs and supported VPKs. It looks for complete `tf_weapon_*.txt` scripts, VMT references and static VTFs. Existing valid scripts take priority. For a first installation, the editor completes built-in templates for the weapons being edited.
- Imports are limited to 32 MB, PNGs up to 4096 px per side and supported flat, single-frame VTF 7.0–7.5 files up to 2048 px. General animated imports, HUD fonts and arbitrary material proxies are unsupported.
- Installation writes a separate `tf/custom/crosshairs` pack and keeps earlier versions under `tf/Reticle-backups`. It patches the normal crosshair block, the three explosion particle fields, or both in copies of the selected weapon scripts. Existing third-party packs stay in place. If changes are missing in TF2, check for overlapping scripts in packs loaded earlier. Some HUDs, game modes and server restrictions can override or hide a crosshair.
- The rename to RawCrosshairs preserves the existing `rt_` material names, `.reticle` artwork records and `.reticle-owner` ownership marker. The `originals` directory in the pack stores lossless artwork and settings. The editor verifies that they reproduce the installed texture before reopening an edit. If the record is missing or the texture changed, it reads the installed pixels instead.
- An older managed `!Reticle` pack migrates to `crosshairs` on the next explicit installation. Undo can reverse this migration. An unrelated `crosshairs` folder is protected. Back it up and move it outside `tf/custom` before installing. Keep personal files out of the managed pack. The installer refuses unmanaged folders, links and unexpected files. It recognizes the sound cache created automatically by TF2.
- To restore a previous pack, close TF2 and click **TF2 setup → Undo last install**. Repeat to remove the first override and expose the original packs. Restore your earlier console values separately. RawCrosshairs reads direct assignments in `config.cfg`, `autoexec.cfg` and `overrides/autoexec.cfg`. It never executes binds, aliases or nested configs.

## Earlier in-game and export checks

The comparisons below are from earlier Reticle builds. They cover the specific artwork, game settings and resolutions listed in each section.

### Scale check

Compared the actual fullscreen editor render with uncompressed in-game captures from an isolated profile at 2560 × 1440. The sample was a 64 px outlined crosshair using Pixel (formerly Sharp), tinted green. A different weapon script supplied each baked size. The game used scale 32.

| Editor scale | Script region | Bright green span | Matching bright pixels | Fully opaque pixels checked |
| --- | --- | --- | --- | --- |
| 32 | 64 px | 28 × 18 | 64 | 92 |
| 38 | 76 px | 34 × 22 | 104 | 144 |
| 46 | 92 px | 40 × 26 | 132 | 212 |

Every bright green coordinate matched in the central 110 × 110 px comparison area. The comparison used green over 210 and at least 80 levels above red and blue. All 448 fully opaque pixels were within 4 levels per channel. Semi-transparent edges blend with the scene and can differ in color. This test covers the specified artwork, sizes, filter and resolution. Stretched displays, dynamic weapon scaling and alternate rendering settings were not measured.

### Scale 46 in 0.3.0

The updated fullscreen renderer was compared with saved lossless TF2 frames from cp_snakewater_final1 at 2560 × 1440 on sky and mid backgrounds. The three baked sprites were verified byte for byte against the reference artwork. Reticle used scale 46 and the game used 32 for the baked assets. In all six measurements, size, visible pixel locations and center matched. Matching the original unbaked pack running at game scale 46 is a different comparison, since the engine enlarges those original sprites.

| Asset | Auto | Visible size | Maximum channel difference, sky / mid |
| --- | --- | --- | --- |
| Small Crosshair 7 | Pixel | 20 × 20 | 0 / 0 |
| Sniper | Pixel | 32 × 18 | 0 / 0 |
| Default Edit New Outline | Crisp | 44 × 28 | 2 / 1 |

Partial alpha is now blended in linear light over the scene. The optional scope rim is a separate overlay. The measurements cover these specific assets and backgrounds. Different graphics settings, resolutions and artwork can change the result.

### Color verification in 0.3.1

The editor and encoded VTFs were checked for identical alpha at every pixel across six source files, all integer Auto scales from 8 through 96, and all three manual filters at 46. The editor was also captured at 1× on a neutral background with original, green, pink and cyan colors. At scale 46, Small Crosshair 7 stayed 20 × 20 px, Sniper stayed 32 × 18 px, and Default Edit New Outline stayed 44 × 28 px. The twelve captures kept the same center. These color checks used the actual editor and decoded exports. They did not require a live match.

### In-game checks in 0.4.0

Two isolated local sessions on Snakewater at 2560 × 1440, FOV 90 and global TF2 scale 32 measured the sprites on the sky and mid backgrounds. The comparison used each captured background and the editor's sampling and blending code. All twelve pairs agreed on the visible bounding box and center. Values in the last column are the largest absolute differences in any 8-bit RGB channel within the comparison area.

| Crosshair | Mode | Editor scale | Visible size | Sky / mid |
| --- | --- | --- | --- | --- |
| Crosshair 7 | Pixel, baked | 46 | 32 × 32 | 0 / 0 |
| Crosshair 7 | TF2 scaling | 46 | 34 × 34 | 1 / 1 |
| Small Crosshair 7 | TF2 scaling | 46 | 22 × 22 | 1 / 1 |
| Sniper | TF2 scaling | 46 | 34 × 20 | 1 / 1 |
| Default Edit New Outline | TF2 scaling | 46 | 48 × 32 | 1 / 1 |
| Stock Scattergun | Unmodified TF2 script | 32 | 32 × 19 | 2 / 3 |

The earlier pistol comparison used `smallcrosshair7`. The table above measures that file and the separate `crosshair7` entry. Results cover these specific settings. Recoil, weapon-specific dynamic scaling, HUD overrides, display stretching and graphics drivers can change the live appearance.

## Version history

Version 1.0.0 is the first public release. Earlier versions were called Reticle. Existing managed packs and backups remain compatible.

The local Git history starts with the saved 0.2.0 source archive. Versions through 0.3.1 were reconstructed byte-for-byte from their release ZIPs. Each source release has one commit and a matching `vX.Y.Z` tag. The historical commit timestamps reflect import time. For a new release, update the package version and lockfile, run the checks below, then commit the release once and tag that commit. Keep executables and build output outside the source tree.

See [asset credits and sources](CREDITS.md) for the bundled resources, local game data and upstream references.

## Build and test

Use current stable Rust on Windows with the MSVC C++ build tools and Windows SDK. The built executable is `target/release/rawcrosshairs.exe`. Run these commands in the extracted source directory.

```text
cargo build --release --locked
cargo test --release --locked
cargo clippy --all-targets --locked -- -D warnings
```

The optional integration tests read a complete 62-script crosshair pack from the detected game or the `tf` directory specified in `RETICLE_TEST_TF`. Installation tests use temporary directories. The color check also expects the six named source textures listed in src/color_tests.rs.

```text
cargo test --release --locked -- --ignored --nocapture
```

To start directly in the scoped preview, run `RawCrosshairs-1.0.0.exe --fullscreen --scene=scope --weapon=sniperrifle`. Add `--clean` to hide the editor panel on launch. Scene keys are sunshine, snakewater, scout_near, scout_mid, scout_far, soldier_near, soldier_mid, soldier_far, scope and jump.
