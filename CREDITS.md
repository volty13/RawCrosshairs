# Reticle asset credits

## Crosshair resources

The source collection came from the user-provided **Venom Crosshairs b18.0** resources. The `defaults` directory preserves the 197 VTFs and three reactive VMTs from `resources/materials`. The `templates` directory preserves the 62 matching blank weapon scripts from `resources/scripts`. No personal loadouts, application settings, presets, executable or libraries are included.

[Venom Crosshairs by hbivnm](https://github.com/hbivnm/Venom-Crosshairs) publishes a [GPL-3.0 license](https://github.com/hbivnm/Venom-Crosshairs/blob/master/LICENSE). A copy is included in [Venom-LICENSE.txt](Venom-LICENSE.txt). Credit for the individual community designs belongs to their creators. The supplied folder does not contain a per-design license inventory. Check redistribution permissions for these resources before a public release. The upstream license is included for attribution and does not by itself select a license for the original Reticle code.

Reticle builds its own compressed asset index. Build-time processing decodes the still images, trims oversized empty margins symmetrically and retains the original files for animated and intentionally blank entries. Runtime export rewrites the material paths for those animations. Starter weapon templates receive stock sprites, normal explosion values and selected edits at install time. Three malformed shotgun headers are normalized. The starter sniper scripts inherit the ordinary crosshair while scoped.

## Team Fortress 2

Team Fortress 2 and its game content are Valve's. The ten preview backgrounds are local gameplay captures taken on Sunshine and Snakewater with mastercomfig Ultra. Weapon artwork is read at runtime from the user's installed `materials/sprites/crosshairs.vtf`. Reticle ships the per-weapon coordinates in [stock.rs](src/stock.rs).

The mapping was checked against [tracked TF2 weapon scripts](https://github.com/ReplayCoding/gametracking-tf2/tree/be5f81d470606c84c21954d38d8c76e9164ddb2d/Content/tf/tf2_misc_dir/scripts), [a second plaintext script set](https://github.com/orinuse/TF2_unpacked-scripts/tree/375a895c963b4b6d204779d967f00fb2dfaa0f56/scripts) and the [TF2 Default Crosshair Info](https://steamcommunity.com/sharedfiles/filedetails/?id=2823497989) script list.

Technical references include Valve's [crosshair scaling](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/hud_crosshair.cpp#L234-L260), [HUD texture coordinates](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/hud.cpp#L656-L685), [zoom fallback](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/client/weapons_resource.cpp#L123-L153) and [texture transform shader](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/materialsystem/stdshaders/vertexlit_and_unlit_generic_vs20.fxc#L256-L262). Additional sampling adjustments were inferred from direct comparisons with TF2 captures.
