//! TF2 weapon scripts with configurable explosive particles.
pub const WEAPONS: &[&str] = &[
    "tf_weapon_rocketlauncher.txt",
    "tf_weapon_rocketlauncher_airstrike.txt",
    "tf_weapon_rocketlauncher_directhit.txt",
    "tf_weapon_grenadelauncher.txt",
    "tf_weapon_cannon.txt",
    "tf_weapon_pipebomblauncher.txt",
];
pub const OPTIONS: &[(&str, &str)] = &[
    ("TF2 default", ""),
    ("Duck trail (invisible)", "duck_collect_trail_special_red"),
    ("Electric shock · Red", "electrocuted_red_flash"),
    ("Electric shock · Blue", "electrocuted_blue_flash"),
    ("Muzzle flash", "muzzle_minigun_starflash01"),
    ("Pyro pool", "eotl_pyro_pool_explosion_flash"),
    ("Spy sapper", "ExplosionCore_sapperdestroyed"),
    ("MvM shield impact", "mvm_shield_impact"),
];
pub fn label(id: &str) -> &str {
    if id == "mixed" {
        return "Mixed effects";
    }
    OPTIONS
        .iter()
        .find(|(_, key)| key.eq_ignore_ascii_case(id))
        .map_or(id, |(name, _)| name)
}
pub fn weapon(key: &str) -> &'static str {
    crate::catalog::WEAPONS
        .iter()
        .find(|w| w.script == key)
        .expect("Known explosive weapon")
        .name
}
