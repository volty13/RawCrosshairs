# RawCrosshairs asset credits

## Crosshair resources

The source collection came from the user-provided **Venom Crosshairs b18.0** resources. The `defaults` directory preserves the 197 VTFs and three reactive VMTs from `resources/materials`. The `templates` directory preserves the 62 matching blank weapon scripts from `resources/scripts`. No personal loadouts, application settings, presets, executable or libraries are included.

[Venom Crosshairs by hbivnm](https://github.com/hbivnm/Venom-Crosshairs) publishes a [GPL-3.0 license](https://github.com/hbivnm/Venom-Crosshairs/blob/master/LICENSE). A copy is included in [Venom-LICENSE.txt](Venom-LICENSE.txt). Credit for the individual community designs belongs to their creators. The supplied folder does not contain a per-design license inventory. Check redistribution permissions for these resources before a public release. The upstream license is included for attribution and does not by itself select a license for the original RawCrosshairs code.

RawCrosshairs builds its own compressed asset index. Build-time processing decodes the still images, trims oversized empty margins symmetrically and retains the original files for animated and intentionally blank entries. Runtime export rewrites the material paths for those animations. Starter weapon templates receive stock sprites, normal explosion values and selected edits at install time. Three malformed shotgun headers are normalized. The starter sniper scripts inherit the ordinary crosshair while scoped.

## App and interface icons

The app icon uses the white sprite in `defaults/crosshair7.vtf` on a blue background. The Windows icon includes ten sizes from 16 to 256 px.

The controls use [Phosphor Regular](https://github.com/phosphor-icons/web) from [egui-phosphor 0.9.0](https://crates.io/crates/egui-phosphor/0.9.0). Both MIT notices are included in [Phosphor-LICENSE.txt](Phosphor-LICENSE.txt).

## Team Fortress 2

Team Fortress 2 and its game content are Valve's. The ten preview backgrounds are local gameplay captures taken on Sunshine and Snakewater with mastercomfig Ultra. The nine class PNGs in `icons` are lossless exports of Valve’s `materials/hud/leaderboard_class_*.vtf` textures from a local TF2 installation. They match the [default scoreboard icons for living players](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/shared/tf/tf_shareddefs.cpp#L1857-L1891). Check permission to redistribute Valve assets before publishing. Stock crosshair artwork is read at runtime from the user's installed `materials/sprites/crosshairs.vtf`. RawCrosshairs ships the per-weapon coordinates in [stock.rs](src/stock.rs).

The mapping was checked against [tracked TF2 weapon scripts](https://github.com/ReplayCoding/gametracking-tf2/tree/be5f81d470606c84c21954d38d8c76e9164ddb2d/Content/tf/tf2_misc_dir/scripts), [a second plaintext script set](https://github.com/orinuse/TF2_unpacked-scripts/tree/375a895c963b4b6d204779d967f00fb2dfaa0f56/scripts) and the [TF2 Default Crosshair Info](https://steamcommunity.com/sharedfiles/filedetails/?id=2823497989) script list.

Technical references include Valve's [crosshair scaling](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/hud_crosshair.cpp#L234-L260), [HUD texture coordinates](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/hud.cpp#L656-L685), [zoom fallback](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/weapons_resource.cpp#L123-L153) and [texture transform shader](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/materialsystem/stdshaders/vertexlit_and_unlit_generic_vs20.fxc#L256-L262). Additional sampling adjustments were inferred from direct comparisons with TF2 captures.
