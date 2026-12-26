//! Weapon regions from the TF2 weapon scripts. Only the coordinates are
//! recorded here. Read the actual artwork from the selected game's VPK.
//! https://github.com/ReplayCoding/gametracking-tf2/tree/be5f81d470606c84c21954d38d8c76e9164ddb2d/Content/tf/tf2_misc_dir/scripts
use crate::{assets::Source, catalog::WEAPONS, kv, scan, vpk::Vpk};
use std::{collections::BTreeMap, path::Path};

type Rect = (u32, u32, u32, u32);
pub fn rect(key: &str) -> Option<Rect> {
    let weapon = key.strip_prefix("tf_weapon_")?.strip_suffix(".txt")?;
    Some(match weapon {
        "scattergun"
        | "pep_brawler_blaster"
        | "handgun_scout_primary"
        | "soda_popper"
        | "pistol_scout"
        | "handgun_scout_secondary"
        | "shotgun_soldier"
        | "raygun"
        | "shotgun_pyro"
        | "flaregun"
        | "flaregun_revenge"
        | "shotgun_hwg"
        | "shotgun_primary"
        | "sentry_revenge"
        | "drg_pomson"
        | "pistol"
        | "mechanical_arm"
        | "syringegun_medic"
        | "crossbow"
        | "compound_bow"
        | "smg"
        | "charged_smg" => (0, 0, 32, 32),
        "lunchbox_drink" | "lunchbox" | "builder" => (0, 48, 24, 24),
        "jar"
        | "bat"
        | "bat_fish"
        | "bat_wood"
        | "bat_giftwrap"
        | "rocketlauncher"
        | "rocketlauncher_airstrike"
        | "particle_cannon"
        | "rocketlauncher_directhit"
        | "buff_item"
        | "shovel"
        | "katana"
        | "flamethrower"
        | "rocketlauncher_fireball"
        | "slap"
        | "grenadelauncher"
        | "cannon"
        | "pipebomblauncher"
        | "bottle"
        | "sword"
        | "stickbomb"
        | "fists"
        | "shotgun_building_rescue"
        | "wrench"
        | "robot_arm"
        | "club" => (32, 32, 32, 32),
        "rocketpack"
        | "fireaxe"
        | "laser_pointer"
        | "bonesaw"
        | "sniperrifle"
        | "sniperrifle_decap"
        | "sniperrifle_classic"
        | "revolver"
        | "knife" => (64, 0, 32, 32),
        "minigun" => (64, 64, 64, 64),
        "medigun" => (0, 64, 32, 32),
        _ => return None,
    })
}

const SHAPES: [(Rect, &str); 6] = [
    ((0, 0, 32, 32), "TF2 · Brackets and dot"),
    ((32, 32, 32, 32), "TF2 · Open circle"),
    ((64, 0, 32, 32), "TF2 · Wide cross"),
    ((64, 64, 64, 64), "TF2 · Large circle"),
    ((0, 64, 32, 32), "TF2 · Hollow plus"),
    ((0, 48, 24, 24), "TF2 · Square bracket"),
];

pub fn identify(s: &kv::Sprite) -> Option<([u8; 2], &'static str)> {
    let crop = (
        u32::try_from(s.x).ok()?,
        u32::try_from(s.y).ok()?,
        s.width,
        s.height,
    );
    let &(_, title) = SHAPES.iter().find(|&&(r, _)| r == crop)?;
    Some(([crop.0 as u8, crop.1 as u8], title))
}

#[derive(Default)]
pub struct Stock {
    pub ids: Vec<usize>,
    pub weapons: BTreeMap<&'static str, usize>,
}
impl Stock {
    pub fn load(tf: &Path, scan: &mut scan::Scan) -> Self {
        let path = tf.join("tf2_textures_dir.vpk");
        if !path.is_file() {
            return Self::default();
        }
        let mut result = Self::default();
        let data = Vpk::open(&path).and_then(|v| v.read("materials/sprites/crosshairs.vtf"));
        let bytes = match data {
            Ok(b) => b,
            Err(e) => {
                scan.warnings
                    .push(format!("TF2 weapon crosshairs unavailable. {e}"));
                return result;
            }
        };
        for (crop, name) in SHAPES {
            match sprite(&bytes, crop, name) {
                Ok(src) => {
                    let id = scan
                        .library
                        .iter()
                        .position(|old| {
                            old.origin == src.origin
                                && old.title == src.title
                                && old.pixels == src.pixels
                                && old.width == src.width
                                && old.height == src.height
                        })
                        .unwrap_or_else(|| {
                            scan.library.push(src);
                            scan.library.len() - 1
                        });
                    result.ids.push(id);
                    for w in WEAPONS.iter().filter(|w| rect(w.script) == Some(crop)) {
                        result.weapons.insert(w.script, id);
                    }
                }
                Err(e) => scan.warnings.push(format!("{name} unavailable. {e}")),
            }
        }
        result
    }
}
fn sprite(bytes: &[u8], (x, y, width, height): Rect, name: &str) -> Result<Source, String> {
    let crop = kv::Sprite {
        file: "sprites/crosshairs".into(),
        x: x as i32,
        y: y as i32,
        width,
        height,
    };
    let source = scan::image(bytes, "materials/sprites/crosshairs.vtf", Some(&crop))?;
    if source.origin.is_none() {
        return Err(format!("Unexpected TF2 texture dimensions for {name}."));
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_exactly_six_stock_shapes() {
        let mut counts = [0usize; 6];
        for key in WEAPONS
            .iter()
            .map(|w| w.script)
            .collect::<std::collections::BTreeSet<_>>()
        {
            let r = rect(key).unwrap();
            counts[SHAPES.iter().position(|s| s.0 == r).unwrap()] += 1;
        }
        assert_eq!(counts, [22, 26, 9, 1, 1, 3]);
        assert_eq!(rect("tf_weapon_scattergun.txt"), Some((0, 0, 32, 32)));
        assert_eq!(rect("tf_weapon_rocketlauncher.txt"), Some((32, 32, 32, 32)));
        assert_eq!(rect("tf_weapon_sniperrifle.txt"), Some((64, 0, 32, 32)));
    }
}
