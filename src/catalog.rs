//! Class and loadout labels for the common TF2 weapon-script overrides.
//! The script filename is the assignment key, including across class tabs.

pub const CLASSES: [&str; 9] = [
    "Scout", "Soldier", "Pyro", "Demoman", "Heavy", "Engineer", "Medic", "Sniper", "Spy",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Weapon {
    pub class: usize,
    pub slot: &'static str,
    pub name: &'static str,
    pub script: &'static str,
}

macro_rules! weapon {
    ($class:literal, $slot:ident, $name:literal, $stem:ident) => {
        Weapon {
            class: $class,
            slot: stringify!($slot),
            name: $name,
            script: concat!("tf_weapon_", stringify!($stem), ".txt"),
        }
    };
}

pub const WEAPONS: &[Weapon] = &[
    // Scout
    weapon!(0, Primary, "Scattergun", scattergun),
    weapon!(0, Primary, "Baby Face's Blaster", pep_brawler_blaster),
    weapon!(0, Primary, "Shortstop", handgun_scout_primary),
    weapon!(0, Primary, "Soda Popper", soda_popper),
    weapon!(0, Secondary, "Pistol", pistol_scout),
    weapon!(0, Secondary, "Winger", handgun_scout_secondary),
    weapon!(0, Secondary, "Bonk! Atomic Punch", lunchbox_drink),
    weapon!(0, Secondary, "Throwables", jar),
    weapon!(0, Melee, "Bat", bat),
    weapon!(0, Melee, "Holy Mackerel", bat_fish),
    weapon!(0, Melee, "Sandman", bat_wood),
    weapon!(0, Melee, "Wrap Assassin", bat_giftwrap),
    // Soldier
    weapon!(1, Primary, "Rocket Launcher", rocketlauncher),
    weapon!(1, Primary, "Air Strike", rocketlauncher_airstrike),
    weapon!(1, Primary, "Cow Mangler 5000", particle_cannon),
    weapon!(1, Primary, "Direct Hit", rocketlauncher_directhit),
    weapon!(1, Secondary, "Shotgun", shotgun_soldier),
    weapon!(1, Secondary, "Buff Banner", buff_item),
    weapon!(1, Secondary, "Righteous Bison", raygun),
    weapon!(1, Melee, "Shovel", shovel),
    weapon!(1, Melee, "Half-Zatoichi", katana),
    // Pyro
    weapon!(2, Primary, "Flame Thrower", flamethrower),
    weapon!(2, Primary, "Dragon's Fury", rocketlauncher_fireball),
    weapon!(2, Secondary, "Shotgun", shotgun_pyro),
    weapon!(2, Secondary, "Flare Gun", flaregun),
    weapon!(2, Secondary, "Manmelter", flaregun_revenge),
    weapon!(2, Secondary, "Thermal Thruster", rocketpack),
    weapon!(2, Secondary, "Gas Passer", jar),
    weapon!(2, Melee, "Fire Axe", fireaxe),
    weapon!(2, Melee, "Hot Hand", slap),
    // Demoman
    weapon!(3, Primary, "Grenade Launcher", grenadelauncher),
    weapon!(3, Primary, "Loose Cannon", cannon),
    weapon!(3, Secondary, "Stickybomb Launcher", pipebomblauncher),
    weapon!(3, Melee, "Bottle", bottle),
    weapon!(3, Melee, "Eyelander", sword),
    weapon!(3, Melee, "Half-Zatoichi", katana),
    weapon!(3, Melee, "Ullapool Caber", stickbomb),
    // Heavy
    weapon!(4, Primary, "Minigun", minigun),
    weapon!(4, Secondary, "Shotgun", shotgun_hwg),
    weapon!(4, Secondary, "Sandvich", lunchbox),
    weapon!(4, Melee, "Fists", fists),
    // Engineer
    weapon!(5, Primary, "Shotgun", shotgun_primary),
    weapon!(5, Primary, "Frontier Justice", sentry_revenge),
    weapon!(5, Primary, "Pomson 6000", drg_pomson),
    weapon!(5, Primary, "Rescue Ranger", shotgun_building_rescue),
    weapon!(5, Secondary, "Pistol", pistol),
    weapon!(5, Secondary, "Short Circuit", mechanical_arm),
    weapon!(5, Secondary, "Wrangler", laser_pointer),
    weapon!(5, Melee, "Wrench", wrench),
    weapon!(5, Melee, "Gunslinger", robot_arm),
    weapon!(5, Utility, "Building placement", builder),
    // Medic
    weapon!(6, Primary, "Syringe Gun", syringegun_medic),
    weapon!(6, Primary, "Crusader's Crossbow", crossbow),
    weapon!(6, Secondary, "Medi Gun", medigun),
    weapon!(6, Melee, "Bonesaw", bonesaw),
    // Sniper
    weapon!(7, Primary, "Sniper Rifle", sniperrifle),
    weapon!(7, Primary, "Bazaar Bargain", sniperrifle_decap),
    weapon!(7, Primary, "Classic", sniperrifle_classic),
    weapon!(7, Primary, "Huntsman", compound_bow),
    weapon!(7, Secondary, "SMG", smg),
    weapon!(7, Secondary, "Cleaner's Carbine", charged_smg),
    weapon!(7, Secondary, "Jarate", jar),
    weapon!(7, Melee, "Kukri", club),
    // Spy
    weapon!(8, Primary, "Revolver", revolver),
    weapon!(8, Melee, "Knife", knife),
    weapon!(8, Utility, "Sapper placement", builder),
];

impl Weapon {
    /// Common alternate names, rather than a complete list of cosmetic reskins.
    pub fn shared_names(&self) -> &'static str {
        match self.script {
            "tf_weapon_scattergun.txt" => "Force-A-Nature, Back Scatter",
            "tf_weapon_handgun_scout_secondary.txt" => "Pretty Boy's Pocket Pistol",
            "tf_weapon_lunchbox_drink.txt" => "Crit-a-Cola",
            "tf_weapon_jar.txt" => "Mad Milk, Flying Guillotine, Gas Passer, Jarate",
            "tf_weapon_bat.txt" => "Atomizer, Boston Basher, Candy Cane, Fan O'War, Sun-on-a-Stick",
            "tf_weapon_rocketlauncher.txt" => "Black Box, Original, Liberty Launcher, Beggar's Bazooka",
            "tf_weapon_shotgun_soldier.txt" | "tf_weapon_shotgun_pyro.txt" => "Panic Attack, Reserve Shooter",
            "tf_weapon_shotgun_hwg.txt" => "Panic Attack, Family Business",
            "tf_weapon_shotgun_primary.txt" => "Panic Attack, Widowmaker",
            "tf_weapon_buff_item.txt" => "Battalion's Backup, Concheror",
            "tf_weapon_shovel.txt" => "Equalizer, Escape Plan, Disciplinary Action, Market Gardener, Pain Train",
            "tf_weapon_katana.txt" => "Soldier and Demoman",
            "tf_weapon_flamethrower.txt" => "Backburner, Degreaser, Phlogistinator",
            "tf_weapon_flaregun.txt" => "Detonator, Scorch Shot",
            "tf_weapon_fireaxe.txt" => "Axtinguisher, Homewrecker, Powerjack, Back Scratcher, Third Degree, Neon Annihilator",
            "tf_weapon_grenadelauncher.txt" => "Iron Bomber, Loch-n-Load",
            "tf_weapon_pipebomblauncher.txt" => "Scottish Resistance, Quickiebomb Launcher, Sticky Jumper",
            "tf_weapon_sword.txt" => "Claidheamh Mòr, Scotsman's Skullcutter, Persian Persuader",
            "tf_weapon_minigun.txt" => "Tomislav, Natascha, Brass Beast, Huo-Long Heater",
            "tf_weapon_lunchbox.txt" => "Dalokohs Bar, Buffalo Steak Sandvich, Second Banana",
            "tf_weapon_fists.txt" => "Gloves of Running Urgently, Fists of Steel, Killing Gloves of Boxing, Holiday Punch",
            "tf_weapon_wrench.txt" => "Jag, Southern Hospitality, Eureka Effect",
            "tf_weapon_builder.txt" => "Engineer and Spy",
            "tf_weapon_syringegun_medic.txt" => "Blutsauger, Overdose",
            "tf_weapon_medigun.txt" => "Kritzkrieg, Quick-Fix, Vaccinator",
            "tf_weapon_bonesaw.txt" => "Übersaw, Vita-Saw, Amputator, Solemn Vow",
            "tf_weapon_sniperrifle.txt" => "Sydney Sleeper, Machina, Hitman's Heatmaker",
            "tf_weapon_compound_bow.txt" => "Fortified Compound",
            "tf_weapon_club.txt" => "Tribalman's Shiv, Bushwacka, Shahanshah",
            "tf_weapon_revolver.txt" => "Ambassador, L'Etranger, Enforcer, Diamondback",
            "tf_weapon_knife.txt" => "Your Eternal Reward, Conniver's Kunai, Big Earner, Spy-cicle",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn groups_are_unique_within_each_class() {
        assert_eq!(WEAPONS[0].name, "Scattergun");
        assert!(!WEAPONS[0].shared_names().is_empty());
        let mut assignments = HashSet::new();
        let mut scripts = HashSet::new();
        for w in WEAPONS {
            assert!(w.class < CLASSES.len());
            assert!(matches!(
                w.slot,
                "Primary" | "Secondary" | "Melee" | "Utility"
            ));
            assert!(w.script.starts_with("tf_weapon_") && w.script.ends_with(".txt"));
            assert!(assignments.insert((w.class, w.script)), "Duplicate {w:?}");
            scripts.insert(w.script);
        }
        assert_eq!(scripts.len(), 62);
        for class in 0..CLASSES.len() {
            assert!(WEAPONS
                .iter()
                .any(|w| w.class == class && w.slot == "Primary"));
        }
    }
}
