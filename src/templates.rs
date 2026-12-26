//! User-supplied, unconfigured weapon data. Used only when a full weapon
//! script isn't already available. No game textures are embedded here.

macro_rules! templates {
    ($key:expr; $($stem:ident),+ $(,)?) => {
        match $key {
            $(concat!("tf_weapon_", stringify!($stem), ".txt") =>
                Some(include_str!(concat!("../templates/tf_weapon_",stringify!($stem),".txt"))),)+
            _ => None,
        }
    };
}

fn data(key: &str) -> Option<&'static str> {
    templates!(key;
        scattergun, pep_brawler_blaster, handgun_scout_primary, soda_popper,
        pistol_scout, handgun_scout_secondary, lunchbox_drink, jar, bat, bat_fish,
        bat_wood, bat_giftwrap, rocketlauncher, rocketlauncher_airstrike,
        particle_cannon, rocketlauncher_directhit, shotgun_soldier, buff_item,
        raygun, shovel, katana, flamethrower, rocketlauncher_fireball,
        shotgun_pyro, flaregun, flaregun_revenge, rocketpack, fireaxe, slap,
        grenadelauncher, cannon, pipebomblauncher, bottle, sword, stickbomb,
        minigun, shotgun_hwg, lunchbox, fists, shotgun_primary, sentry_revenge,
        drg_pomson, shotgun_building_rescue, pistol, mechanical_arm, laser_pointer,
        wrench, robot_arm, builder, syringegun_medic, crossbow, medigun, bonesaw,
        sniperrifle, sniperrifle_decap, sniperrifle_classic, compound_bow, smg,
        charged_smg, club, revolver, knife
    )
}

// Each blank sprite block in this set consists of just five fields.
// Only rewrite the bracketed block containing the exact placeholder path.
fn set_sprite(script: &mut String, marker: &str, rect: (u32, u32, u32, u32)) -> Option<()> {
    let (x, y, w, h) = rect;
    let index = script.find(marker)?;
    let start = script[..index].rfind('{')?;
    let end = index + script[index..].find('}')? + 1;
    let nl = if script.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let block = [
        "{".to_owned(),
        "\t\t\t\"file\"\t\t\"sprites/crosshairs\"".to_owned(),
        format!("\t\t\t\"x\"\t\t\"{x}\""),
        format!("\t\t\t\"y\"\t\t\"{y}\""),
        format!("\t\t\t\"width\"\t\t\"{w}\""),
        format!("\t\t\t\"height\"\t\"{h}\""),
        "\t\t}".to_owned(),
    ]
    .join(nl);
    script.replace_range(start..end, &block);
    Some(())
}

/// Complete an unassigned weapon script. Editing just an explosion effect
/// leaves the weapon's stock sprite in place.
pub fn base(key: &str) -> Option<String> {
    let raw = data(key)?;
    // Three supplied shotgun templates contain a stray initial 'f'.
    let raw = if raw.starts_with("fWeaponData") {
        &raw[1..]
    } else {
        raw
    };
    let mut script = raw
        .replace("VC_PLACEHOLDER_EXPLOSION_EFFECT", "ExplosionCore_wall")
        .replace(
            "VC_PLACEHOLDER_EXPLOSION_PLAYER_EFFECT",
            "ExplosionCore_MidAir",
        )
        .replace(
            "VC_PLACEHOLDER_EXPLOSION_WATER_EFFECT",
            "ExplosionCore_MidAir_underwater",
        );
    set_sprite(
        &mut script,
        "vgui/replay/thumbnails/VC_PLACEHOLDER",
        crate::stock::rect(key)?,
    )?;
    // Stock sniper scripts omit "zoom". The HUD then uses the normal
    // crosshair while scoped, including future edits to this assignment.
    if let Some(marker) = script.find("VC_ZOOM_PLACEHOLDER") {
        let start = script[..marker].rfind("\"zoom\"")?;
        let end = marker + script[marker..].find('}')? + 1;
        let rest = script[end..].trim_start();
        let next = script.len() - rest.len();
        script.replace_range(start..next, "");
    }
    (!script.contains("VC_")).then_some(script)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, kv};
    use std::collections::BTreeSet;

    #[test]
    fn every_catalog_template_produces_a_patchable_script() {
        let keys = catalog::WEAPONS
            .iter()
            .map(|w| w.script)
            .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), 62);
        let mut zoom = 0;
        let mut explosives = 0;
        for key in keys {
            let script = base(key).unwrap_or_else(|| panic!("Missing or incomplete {key}"));
            assert!(script.starts_with("WeaponData"), "{key}");
            assert!(!script.contains("VC_"));
            let sprite = kv::crosshair(&script).unwrap_or_else(|| panic!("No crosshair in {key}"));
            assert_eq!(sprite.file, "sprites/crosshairs");
            let (x, y, w, h) = crate::stock::rect(key).unwrap();
            assert_eq!(
                (sprite.x, sprite.y, sprite.width, sprite.height),
                (x as i32, y as i32, w, h)
            );
            let changed = kv::patch(
                &script,
                r#"crosshair { file custom x 0 y 0 width 64 height 64 }"#,
            )
            .unwrap();
            assert_eq!(kv::crosshair(&changed).unwrap().file, "custom");
            if data(key).unwrap().contains("\"zoom\"") {
                zoom += 1;
                assert!(!script.contains("\"zoom\""));
                assert!(!changed.contains("\"zoom\""));
                assert!(changed.contains("\"autoaim\""));
            }
            if data(key)
                .unwrap()
                .contains("VC_PLACEHOLDER_EXPLOSION_EFFECT")
            {
                explosives += 1;
                assert_eq!(kv::explosion(&script).as_deref(), Some(""));
                let edited = kv::patch_explosion(&script, "mvm_shield_impact").unwrap();
                assert_eq!(kv::crosshair(&edited), Some(sprite));
            }
        }
        assert_eq!((zoom, explosives), (3, 6));
        assert!(base("../tf_weapon_rocketlauncher.txt").is_none());
    }
}
