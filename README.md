# Reticle 0.2.2

A portable Windows x64 editor for static Team Fortress 2 weapon crosshairs, written in Rust. Run **Reticle-0.2.2.exe** directly. The program opens offline and scans the Steam libraries on this PC. Opening the editor and changing a preview leave your game files alone.

## Edit a loadout

1. Open **TF2 setup** to check the detected folder, saved scale, color, and any scan warnings. Use **Choose TF2 folder** to point to Team Fortress 2 or its tf folder. **Rescan** loads changes made outside Reticle.
2. Choose a **Class** and **Weapon** or click a weapon card. Select a crosshair by its thumbnail or use the arrows. Weapons using the same TF2 script share one assignment. The editor lists shared names for the current gun.
3. Drop a transparent PNG or a static VTF onto the window, or use **Import**. The image becomes the pending selection for this weapon. Transparent margins count toward size. Opaque backgrounds stay visible.
4. Adjust the canvas, scale, filter and color. Your edits stay pending when you switch weapons. **Reset** reverts the current script. To copy an edit to a class, slot or every weapon, choose that group next to **Assign** and click **Assign**. To bake an existing third-party crosshair at its current size with the new filter, click **Assign** even if you have left all sliders unchanged.
5. For a standalone conversion, choose **Export**. A new folder contains the VTF, its VMT, a cropped PNG, a crosshair block and manual installation notes. The block belongs inside TextureData in a complete weapon script.
6. To use the loadout in TF2, close the game. Open **Review & install** and check the number of scripts. Undo individual edits there or discard all pending edits. If your saved scale differs from 32, the checked option also bakes the other recognized assignments at their current scale. This preserves their intended size when you switch the game to 32. Clearing it limits the changes to your edits, so untouched weapons can change size when you switch global scale.
7. Click **Install / Update**. Copy the settings from **TF2 setup**, launch TF2 and paste them into the console. Record your old values first. Global settings affect every weapon.

```text
cl_crosshair_file ""; cl_crosshair_scale 32; cl_crosshair_red 255; cl_crosshair_green 255; cl_crosshair_blue 255; crosshair 1
```

**Why 32?** Reticle bakes the selected scale into the VTF and script region. Applying the same enlargement in TF2 a second time would enlarge it again. The empty global file lets weapon assignments show. White global RGB preserves the baked color. To make one white crosshair green, choose **Tint** and the green swatch, then leave the game RGB white.

## Fullscreen preview

- **F** or **F11** toggles fullscreen. Double-clicking the windowed scene also enters fullscreen. **Esc** closes a dialog or leaves fullscreen.
- **H** hides or restores the upper-right controls. The crosshair stays at the display center. Scroll over the unobstructed scene to change scale. Hold **Space** to compare the original color at the same size.
- **Scene** offers Sunshine and Snakewater mid, Scout and Soldier at three distances, a distant scoped headshot, and a high rocket jump. Choose **Open image** to try your own screenshot. **Show scope rim** controls the optional rim and peripheral guide lines on the zoomed scene.
- The ten 2560 × 1440 backgrounds were captured in a local TF2 session on cp_sunshine and cp_snakewater_final1, using the mastercomfig Ultra profile, base FOV 90, HUD off and a grounded player viewpoint. Local bots were positioned for the shots. The Soldier jump used an assisted launch. The Sniper was actually scoped at FOV 20, about 1,265 game units from the target. Reticle draws the optional rim separately because hiding the match HUD also hides the in-game scope overlay.
- At fullscreen the crosshair uses physical display pixels. Match the game and desktop resolution to judge size. Backgrounds retain their aspect ratio with bars when needed. The windowed 1× view keeps the crosshair at native size while fitting the background into a smaller area. 4× and 8× magnify just the crosshair.

## Artwork and size

At scale 32, the canvas determines the reference size. For an imported image the initial value is the longer side, limited to 8–256 px. The final square region is the canvas multiplied by the chosen scale and divided by 32, rounded to the closest pixel and limited to 1–768 px. A 64 px canvas at scale 46 gives a 92 px region inside a 128 px VTF. **Visible** counts the bounding box of nontransparent pixels.

Reticle chooses an initial filter from the artwork, after cropping the sprite to its weapon-script region. It uses **Pixel** for hard-edged plus signs, including outlined versions and crosses with unequal arms. Point-sampled VTFs also open in Pixel. Other artwork starts in **Crisp**. You can change the selected filter for any weapon. Pending edits and saved Reticle settings keep their chosen filter.

At scale 46, Pixel keeps the white strokes of the tested smallcrosshair7, smallcrosshair7OL and sniper assets two pixels wide. The curved default_edit_new_outline retains its Crisp rendering. These defaults depend on the artwork and work with renamed files. To use the new default on a previously installed Crisp variant, select Pixel for that weapon, then review and install the change.

**Crisp** smooths edges at the target size. When enlarging a matching pair of outlined, circular brackets, Reticle fits the original silhouette and white stroke separately. It draws their curves using 64 subpixel samples per edge pixel. The center mark and other artwork use alpha-aware cubic interpolation with bounds to suppress halos. At native size the visible source pixels are preserved. Reductions average the area covered by each output pixel.

**Smooth** uses bilinear interpolation for enlargement and area averaging for reduction. **Pixel** is the former Sharp mode and uses nearest-neighbor sampling. Each mode starts from the original artwork. The 4× and 8× views magnify actual output pixels so you can inspect the edges. Judge normal appearance at 1× or in fullscreen.

**Original** keeps RGB. **Tint** applies the selected RGB according to brightness and preserves black outlines. **Solid** colors every visible pixel including outlines. Both preserve the alpha mask.

## Files and recovery

- Reticle reads loose custom packs and supported VPKs. It looks for complete tf_weapon_*.txt scripts, VMT references and static VTFs. A complete script for each affected weapon is required for installation. Some HUDs, game modes, server restrictions or other packs can override or hide a crosshair.
- Imports are limited to 32 MB, PNG up to 4096 px per side and supported flat, single-frame VTF 7.0–7.5 up to 2048 px. Animated textures, HUD fonts and custom material effects are outside this editor.
- Installation writes a separate **tf/custom/!Reticle** pack and keeps earlier versions under **tf/Reticle-backups**. Only the normal crosshair block is patched in copies of the weapon scripts. Existing third-party packs stay in place. Edits to those packs may be hidden by the active override.
- The originals directory inside the installed pack stores lossless artwork and settings. Reticle checks that they still reproduce the installed texture before reopening an edit. If the record is missing or the texture changed, Reticle reads the installed pixels instead.
- Close TF2 and use **TF2 setup → Undo last install** to restore the previous Reticle version. Repeat to remove the first override and expose the original packs. Restore your earlier console values separately. Reticle never edits your cfg. It reads direct assignments in config.cfg, autoexec.cfg and overrides/autoexec.cfg. It does not execute binds, aliases or nested configs.
- Keep personal files out of !Reticle. The installer refuses unmanaged folders, links and unexpected files. It recognizes the sound cache created automatically by TF2.

## Scale check

Compared the actual fullscreen editor render with uncompressed in-game captures from an isolated profile at 2560 × 1440. The sample was a 64 px outlined crosshair using Pixel (formerly Sharp), tinted green. A different weapon script supplied each baked size. The game used scale 32.

| Editor scale | Script region | Bright green span | Matching bright pixels | Fully opaque pixels checked |
| --- | --- | --- | --- | --- |
| 32 | 64 px | 28 × 18 | 64 | 92 |
| 38 | 76 px | 34 × 22 | 104 | 144 |
| 46 | 92 px | 40 × 26 | 132 | 212 |

Every bright green coordinate matched in the central 110 × 110 px comparison area. The comparison used green over 210 and at least 80 levels above red and blue. All 448 fully opaque pixels were within 4 levels per channel. Semi-transparent edges blend with the scene and can differ in color. This test covers the specified artwork, sizes, filter and resolution. Stretched displays, dynamic weapon scaling and alternate rendering settings were not measured.

### Crisp mode in 0.2.1

The Scout test used default_edit_new_outline at scale 46. The 64 px source becomes a 92 px region. The previous nearest-neighbor output had a 46 × 28 px nontransparent bounding box. The fitted edges occupy 44 × 28 px. The script scale and center stay the same. The new build was checked in the fullscreen editor at 2560 × 1440. The decoded VTF region was compared byte for byte with the editor output. The earlier in-game pixel measurements above apply only to Pixel mode.

## Build and test

Use current stable Rust on Windows with the MSVC C++ build tools. Run these commands in the extracted source directory.

```text
cargo build --release --locked
cargo test --release --locked
cargo clippy --all-targets --locked -- -D warnings
```

The optional integration test expects a locally installed complete 62-script crosshair pack. It reads the detected pack and tests installation in a new temporary directory.

```text
cargo test --release --locked detected_pack_round_trip -- --ignored --nocapture
```

To start directly in the scoped preview, run `Reticle-0.2.2.exe --fullscreen --scene=scope --weapon=sniperrifle`. Add `--clean` to hide the editor panel on launch. Scene keys are sunshine, snakewater, scout_near, scout_mid, scout_far, soldier_near, soldier_mid, soldier_far, scope and jump.
