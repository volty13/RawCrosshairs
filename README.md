# Reticle 0.4.0

A portable Windows x64 editor for Team Fortress 2 weapon crosshairs, written in Rust. Run **Reticle-0.4.0.exe** directly. The program opens offline and scans the Steam libraries on this PC. Opening the editor and changing a preview leave your game files alone.

## Crosshair library

**Browse** opens a searchable grid. Pick a thumbnail or type a name and press Enter. Search ignores spaces, underscores and capitalization. **All** combines the other collections. A matching installed asset and built-in asset can share a thumbnail.

- **TF2 stock** shows six weapon designs from the selected game's `tf2_textures_dir.vpk`. Each unassigned weapon starts with its own design at scale 32. **Stock** previews the weapon's original design. **Reset** returns to the current assignment. Use **Apply** to queue the preview.
- To size unassigned weapons together, open **TF2 setup → Stock scale**, set a value from 8 to 96 and click **Queue for unassigned weapons**. Each weapon keeps its own shape. The queue skips existing custom scripts, assignments and pending crosshair edits. Review the list before installing. Unchanged weapons continue using the game files.
- **Defaults** includes 193 editable images, three movement-reactive crosshairs and **None**. The built-in library is available offline even without a game folder. In that case the editor opens a sample because the game's weapon artwork is unavailable.
- **Installed** shows the sprites found in the selected custom packs. **Imported** contains images opened in this session and copies of individual reactive frames.

**None** intentionally hides a crosshair. The three reactive entries are `crossanim_basic`, `crossanim_basicOL` and `crossanim_grad`. Use the frame slider to inspect their artwork. TF2 controls the live movement effect. Apply and Export keep the original VTF and its material proxies. Choose **Edit this frame as a still** to make an independent image with scale and color controls.

## Baking and TF2 scaling

Baking is enabled by default. Reticle calculates the final pixels using the selected filter before writing the texture. Check **Disable baking** to keep the static artwork at its original resolution and let TF2's material shader scale it. The preview follows the texture's point or linear sampling, including the HUD's subpixel offsets. The upscaling filters and canvas controls are hidden in this mode. You can still change size and color.

The setting follows **Apply** for a weapon, a class or the selected slots. Both methods can coexist in one pack. Keep the matching VMT with each VTF. The script sets the display region and a material transform controls how TF2 samples the original pixels. Transparent padding allows power-of-two VTF dimensions. The native option supports source images up to 2048 px per side, with the displayed region capped at 768 px. The five oversized built-in images use centered crops of empty outer margins.

For either method, set TF2's global scale to **32** after installation. A different global scale multiplies the size of every crosshair, including stock and previously installed assets.

## Edit a loadout

1. Open **TF2 setup** to check the detected folder, saved scale, color, and any scan warnings. Use **Choose TF2 folder** to point to Team Fortress 2 or its tf folder. **Rescan** loads changes made outside Reticle.
2. Choose a class across the top and a weapon under the preview. In fullscreen, both selectors are in the upper-right panel. Hover a weapon to see other items that share its TF2 script.
3. Pick a thumbnail, choose an image from the menu, use the arrows or import a transparent PNG or static VTF. Drag and drop works too. Adjust scale, filter and color. **Fine tuning** contains the canvas size. **Reset** reloads the current assignment.
4. Choose the targets below **Apply crosshair**. You can check multiple slots. The Apply button names the target and shows the group count for slot edits.

| Selection | What Apply does |
| --- | --- |
| No slots checked | Queues the current weapon only |
| Only Scout + Primaries | Queues Scout’s four primary groups |
| Only Scout + Primaries + Secondaries | Queues Scout’s eight primary and secondary groups |
| Primaries, with Only Scout unchecked | Queues 24 primary groups across all nine classes |
| Only Scout + All slots | Queues all 12 Scout groups |
| All slots, with the class restriction unchecked | Queues all 62 weapon scripts |

The class checkbox follows the selected class. **Clear** unchecks the slots. **Misc** covers building and sapper placement. TF2 shares some scripts across classes, including throwables, the Half-Zatoichi and building placement. Hover Apply or check the class labels in review to see those connections.

5. Click **Apply** to queue the preview before switching weapons. A mint dot marks a queued script. **Undo** reverses the last assignment or effect change. Switching weapons without applying discards the preview. You can use **Export** at any time for a standalone folder containing a VTF, VMT, cropped PNG, crosshair script block and placement notes.
6. Close TF2 and open **Review & install**. Check the list, remove individual entries or discard everything. By default only queued scripts change. If your saved scale differs from 32, switching TF2 to 32 can resize unbaked crosshairs. The optional **Also bake other crosshairs** checkbox preserves the current scale on other recognized scripts. Review shows the additional file count.
7. Click **Install / Update**. For weapon crosshairs, copy the settings from **TF2 setup**, launch TF2 and paste them into the console. Record your old values first. Global settings affect every weapon.

```text
cl_crosshair_file ""; cl_crosshair_scale 32; cl_crosshair_red 255; cl_crosshair_green 255; cl_crosshair_blue 255; crosshair 1
```

**Why 32?** Reticle stores the selected size in each weapon’s assets. Applying the same enlargement in TF2 a second time would enlarge it again. The empty global file lets weapon assignments show. White global RGB preserves the baked color. To make one white crosshair green, choose **Override** and the green swatch, then leave the game RGB white.

## Explosion effects

Open **Additional settings**, select all supported weapons or a single group, choose one preset and click **Queue effect**. Review and install as above. Available groups are Rocket Launcher, Air Strike, Direct Hit, Grenade Launcher, Loose Cannon and Stickybomb Launcher. Reticle reports unavailable scripts and existing mixed effects.

The same preset covers terrain, player or midair blasts and water. **TF2 default** restores the three individual stock particles. The duck preset uses separate red and blue particle names. The other choices are red or blue electric shock, muzzle flash, Pyro pool, Spy sapper and MvM shield impact. Explosion sounds stay intact. An explosion-only install leaves the crosshair block unchanged and needs no console settings.

The installed particle archive contained the eight referenced custom particle IDs. The six script edits were installed, reloaded and checked in a temporary pack. Their appearance in a live match has not been tested. The editor uses [Venom’s workflow](https://github.com/hbivnm/Venom-Crosshairs/blob/master/VenomCrosshairs/FormMain.cs#L229-L311) and [particle choices](https://github.com/hbivnm/Venom-Crosshairs/blob/master/VenomCrosshairs/FormMain.cs#L1089-L1159) as references. [TF2’s explosion code](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/tf/tf_fx_explosions.cpp#L43-L128) determines the active particle.

## Fullscreen preview

- **F** or **F11** toggles fullscreen. Double-clicking the windowed scene also enters fullscreen. **Esc** closes a dialog or leaves fullscreen.
- **H** hides or restores the upper-right controls. The crosshair stays at the display center. Scroll over the unobstructed scene to change scale. Hold **Space** to compare the original color at the same size.
- **Scene** offers Sunshine and Snakewater mid, Scout and Soldier at three distances, a distant scoped headshot, and a high rocket jump. Choose **Open image** to try your own screenshot. **Show scope rim** controls the optional rim and peripheral guide lines on the zoomed scene.
- The ten 2560 × 1440 backgrounds were captured in a local TF2 session on cp_sunshine and cp_snakewater_final1, using the mastercomfig Ultra profile, base FOV 90, HUD off and a grounded player viewpoint. Local bots were positioned for the shots. The Soldier jump used an assisted launch. The Sniper was actually scoped at FOV 20, about 1,265 game units from the target. Reticle draws the optional rim separately because hiding the match HUD also hides the in-game scope overlay.
- At fullscreen the crosshair uses physical display pixels. Match the game and desktop resolution to judge size. Backgrounds retain their aspect ratio with bars when needed. The windowed 1× view keeps the crosshair at native size while fitting the background into a smaller area. 4× and 8× magnify just the crosshair.

## Artwork and size

At scale 32, the canvas determines the reference size. For an imported image the initial value is the longer side, limited to 8–256 px. The final square region is the canvas multiplied by the chosen scale and divided by 32, rounded to the closest pixel and limited to 1–768 px. A 64 px canvas at scale 46 gives a 92 px region inside a 128 px VTF. **Visible** counts the bounding box of nontransparent pixels.

**Auto** examines the cropped artwork and target size. It uses Pixel for hard-edged crosses, including split, dotted, outlined or unequal arms, and point-sampled VTFs. When reducing a sprite, it checks whether nearest-neighbor sampling would erase strokes, gaps or parts of an outline. It switches to area coverage through Crisp if needed. Curved artwork normally uses Crisp. The editor displays the active choice. Auto preserves visible pixels at all 89 integer scales from 8 to 96 on the six tested VTFs. No method can reconstruct all detail at very small sizes.

At scale 46, Pixel keeps the white strokes of the tested smallcrosshair7, smallcrosshair7OL and sniper assets two pixels wide. The curved default_edit_new_outline retains its Crisp rendering. Choose a manual filter for a different look. Manual Pixel may lose thin strokes at small scales. Queued and saved edits retain Auto or the explicit filter. Versions before 0.3.0 recorded a fixed filter. Click Auto to enable it for an older assignment.

**Crisp** smooths edges at the target size. When enlarging a matching pair of outlined, circular brackets, Reticle fits the original silhouette and white stroke separately. It draws their curves using 64 subpixel samples per edge pixel. The center mark and other artwork use alpha-aware cubic interpolation with bounds to suppress halos. At native size the visible source pixels are preserved. Reductions average the area covered by each output pixel.

**Smooth** uses bilinear interpolation for enlargement and area averaging for reduction. **Pixel** is the former Sharp mode and uses nearest-neighbor sampling. Each mode starts from the original artwork. The 4× and 8× views magnify actual output pixels so you can inspect the edges. Judge normal appearance at 1× or in fullscreen.

**Original** keeps the original colors. **Override** changes only RGB, keeping the center, size, filter, opacity, edge shading and black outlines. A swatch turns on Override. Every adjustment starts from the original sampled texture so repeated edits cannot accumulate blur. The brightest RGB channel at each pixel determines the strength of the new color. Older saved tints may look a little brighter on colored source artwork. Hold **Space** to compare with the original.

**Fine tuning → Fill dark outlines too** is a separate, optional solid fill. It can make the strokes look thicker. Old Solid assignments still open with this option on. Use **Restore outlines** to switch back to regular Override. Contrast against a background may affect apparent thickness even with identical coverage.

## Files and recovery

- Reticle reads loose custom packs and supported VPKs. It looks for complete tf_weapon_*.txt scripts, VMT references and static VTFs. For a first installation, Reticle completes built-in templates for the weapons being edited. Existing valid scripts take priority. Review shows how many templates will be used. Some HUDs, game modes, server restrictions or other packs can override or hide a crosshair.
- Imports are limited to 32 MB, PNG up to 4096 px per side and supported flat, single-frame VTF 7.0–7.5 up to 2048 px. General animated imports, HUD fonts and arbitrary material proxies are unsupported.
- Installation writes a separate **tf/custom/crosshairs** pack and keeps earlier versions under **tf/Reticle-backups**. Reticle patches the normal crosshair block, the three explosion particle fields, or both in copies of the selected weapon scripts. Existing third-party packs stay in place. Edits to those packs may be hidden by the active override.
- The originals directory inside the installed pack stores lossless artwork and settings. Reticle checks that they still reproduce the installed texture before reopening an edit. If the record is missing or the texture changed, Reticle reads the installed pixels instead.
- Close TF2 and use **TF2 setup → Undo last install** to restore the previous Reticle version. Repeat to remove the first override and expose the original packs. Restore your earlier console values separately. Reticle never edits your cfg. It reads direct assignments in config.cfg, autoexec.cfg and overrides/autoexec.cfg. It does not execute binds, aliases or nested configs.
- A managed `!Reticle` pack migrates to `crosshairs` on the next explicit installation. Undo can reverse the migration. A pre-existing `crosshairs` folder without Reticle’s ownership marker is protected. Review warns if another pack contains the same weapon scripts, because TF2 can give earlier packs priority.
- Keep personal files out of `crosshairs`. The installer refuses unmanaged folders, links and unexpected files. It recognizes the sound cache created automatically by TF2.

## Scale check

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

The local Git history starts with the saved 0.2.0 source archive. Versions through 0.3.1 were reconstructed byte-for-byte from their release ZIPs. Each source release has one commit and a matching `vX.Y.Z` tag. The historical commit timestamps reflect import time. For a new release, update the package version and lockfile, run the checks below, then commit the release once and tag that commit. Keep executables and build output outside the source tree.

See [asset credits and sources](CREDITS.md) for the bundled resources, local game data and upstream references.

## Build and test

Use current stable Rust on Windows with the MSVC C++ build tools. Run these commands in the extracted source directory.

```text
cargo build --release --locked
cargo test --release --locked
cargo clippy --all-targets --locked -- -D warnings
```

The three optional integration tests read a complete 62-script crosshair pack from the detected game or the `tf` directory specified in `RETICLE_TEST_TF`. Installation tests use temporary directories. The color check also expects the six named source textures listed in src/color_tests.rs.

```text
cargo test --release --locked -- --ignored --nocapture
```

To start directly in the scoped preview, run `Reticle-0.4.0.exe --fullscreen --scene=scope --weapon=sniperrifle`. Add `--clean` to hide the editor panel on launch. Scene keys are sunshine, snakewater, scout_near, scout_mid, scout_far, soldier_near, soldier_mid, soldier_far, scope and jump.
