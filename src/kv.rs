//! Small, span-preserving reader for the KeyValues used by Source HUD files.
//! Unrelated keys, repeated sound entries, comments and formatting stay intact.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub file: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

type Parsed<T> = Result<T, String>;

struct Entry {
    key: String,
    start: usize,
    value_start: usize,
    end: usize,
    text: Option<String>,
    children: Vec<Entry>,
    conditional: bool,
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
    entries: usize,
}

impl Reader<'_> {
    fn skip(&mut self) -> Parsed<()> {
        loop {
            let rest = &self.s[self.at..];
            if rest.starts_with("//") {
                self.at += rest.find(['\r', '\n']).unwrap_or(rest.len());
            } else if let Some(comment) = rest.strip_prefix("/*") {
                self.at += comment.find("*/").ok_or("Unclosed block comment.")? + 4;
            } else if rest.as_bytes().first().is_some_and(u8::is_ascii_whitespace) {
                self.at += 1;
            } else {
                return Ok(());
            }
        }
    }

    fn word(&mut self) -> Parsed<String> {
        let b = self.s.as_bytes();
        if b.get(self.at) == Some(&b'"') {
            self.at += 1;
            let mut out = String::new();
            let mut begin = self.at;
            while self.at < b.len() {
                match b[self.at] {
                    b'"' => {
                        out.push_str(&self.s[begin..self.at]);
                        self.at += 1;
                        return Ok(out);
                    }
                    b'\\' if matches!(b.get(self.at + 1), Some(b'\\' | b'"')) => {
                        out.push_str(&self.s[begin..self.at]);
                        out.push(b[self.at + 1] as char);
                        self.at += 2;
                        begin = self.at;
                    }
                    _ => self.at += 1,
                }
            }
            return Err("Unclosed quoted string.".into());
        }
        let begin = self.at;
        while let Some(&c) = b.get(self.at) {
            if c.is_ascii_whitespace()
                || matches!(c, b'{' | b'}' | b'"')
                || (c == b'/' && matches!(b.get(self.at + 1), Some(b'/' | b'*')))
            {
                break;
            }
            self.at += 1;
        }
        if begin == self.at {
            return Err(format!("Expected a key or value at byte {begin}."));
        }
        Ok(self.s[begin..self.at].into())
    }

    // Platform-specific entries are left alone. Selecting a conditional target
    // would require evaluating the engine's active platform and override rules.
    fn condition(&mut self) -> Parsed<bool> {
        self.skip()?;
        if !self.s[self.at..].starts_with('[') {
            return Ok(false);
        }
        let condition = self.word()?;
        if !condition.ends_with(']') {
            return Err("Invalid conditional key.".into());
        }
        self.skip()?;
        Ok(true)
    }

    fn group(&mut self, depth: usize) -> Parsed<Vec<Entry>> {
        if depth > 64 {
            return Err("Too many nested groups.".into());
        }
        let mut entries = Vec::new();
        loop {
            self.skip()?;
            match self.s.as_bytes().get(self.at) {
                None if depth == 0 => return Ok(entries),
                None => return Err("Unclosed group.".into()),
                Some(b'}') if depth == 0 => return Err("Unexpected closing brace.".into()),
                Some(b'}') => {
                    self.at += 1;
                    return Ok(entries);
                }
                _ => {}
            }
            self.entries += 1;
            if self.entries > 65536 {
                return Err("Too many KeyValues entries.".into());
            }
            let start = self.at;
            let key = self.word()?;
            let mut conditional = self.condition()?;
            let value_start = self.at;
            let (text, children) = if self.s[self.at..].starts_with('{') {
                self.at += 1;
                (None, self.group(depth + 1)?)
            } else {
                (Some(self.word()?), Vec::new())
            };
            let end = self.at;
            conditional |= self.condition()?;
            entries.push(Entry {
                key,
                start,
                value_start,
                end,
                text,
                children,
                conditional,
            });
        }
    }
}

fn parse(s: &str) -> Parsed<Vec<Entry>> {
    if s.contains('\0') {
        return Err("Binary or UTF-16 KeyValues are unsupported.".into());
    }
    let at = if s.starts_with('\u{feff}') { 3 } else { 0 };
    Reader { s, at, entries: 0 }.group(0)
}

fn one<'a>(items: &'a [Entry], key: &str) -> Parsed<Option<&'a Entry>> {
    let mut found = items.iter().filter(|e| e.key.eq_ignore_ascii_case(key));
    let first = found.next();
    if first.is_some_and(|e| e.conditional) || found.next().is_some() {
        return Err(format!("Ambiguous or conditional {key} entry."));
    }
    Ok(first)
}

fn section<'a>(items: &'a [Entry], key: &str) -> Parsed<Option<&'a Entry>> {
    let entry = one(items, key)?;
    if entry.is_some_and(|e| e.text.is_some()) {
        return Err(format!("Expected a {key} group."));
    }
    Ok(entry)
}

fn value<'a>(entry: &'a Entry, key: &str) -> Parsed<Option<&'a str>> {
    let Some(node) = one(&entry.children, key)? else {
        return Ok(None);
    };
    node.text
        .as_deref()
        .map(Some)
        .ok_or_else(|| format!("Expected a plain {key} value."))
}

fn path(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.replace('\\', "/"))
}

fn sprite(node: &Entry) -> Option<Sprite> {
    let read = |key| value(node, key).ok().flatten().map(str::trim);
    let coord = |key| {
        value(node, key)
            .ok()?
            .unwrap_or("0")
            .trim()
            .parse::<i32>()
            .ok()
    };
    let sprite = Sprite {
        file: path(read("file")?)?,
        x: coord("x")?,
        y: coord("y")?,
        width: read("width")?.parse().ok()?,
        height: read("height")?.parse().ok()?,
    };
    (sprite.width > 0 && sprite.height > 0).then_some(sprite)
}

// Some Venom shotgun scripts use "fWeaponData". Match that spelling without
// normalizing the source so all offsets and the original token remain intact.
fn weapon_root(entries: &[Entry]) -> Parsed<&Entry> {
    match (
        section(entries, "WeaponData")?,
        section(entries, "fWeaponData")?,
    ) {
        (Some(root), None) | (None, Some(root)) => Ok(root),
        (None, None) => Err("Missing WeaponData group.".into()),
        (Some(_), Some(_)) => Err("Ambiguous weapon script root.".into()),
    }
}

pub fn crosshair(script: &str) -> Option<Sprite> {
    let entries = parse(script).ok()?;
    let root = weapon_root(&entries).ok()?;
    let data = section(&root.children, "TextureData").ok()??;
    sprite(section(&data.children, "crosshair").ok()??)
}

const EFFECT_KEYS: [&str; 3] = [
    "ExplosionEffect",
    "ExplosionPlayerEffect",
    "ExplosionWaterEffect",
];
const STOCK_EFFECTS: [&str; 3] = [
    "ExplosionCore_wall",
    "ExplosionCore_MidAir",
    "ExplosionCore_MidAir_underwater",
];
const DUCK_RED: &str = "duck_collect_trail_special_red";
const DUCK_BLUE: &str = "duck_collect_trail_special_blue";

/// Summarize all explicit channels for the common selector. Empty means stock
/// or no override. "mixed" is a display state, never a writable particle ID.
/// Ambiguous or malformed script data returns None.
pub fn explosion(text: &str) -> Option<String> {
    let entries = parse(text).ok()?;
    let root = weapon_root(&entries).ok()?;
    let mut selected: Option<&str> = None;
    for (key, stock) in EFFECT_KEYS.into_iter().zip(STOCK_EFFECTS) {
        // A missing channel still uses its default. Treat partial overrides
        // as mixed so choosing one preset can fill the other channels.
        let effect = value(root, key).ok()?.unwrap_or(stock);
        let effect = effect.trim();
        let name = if effect.eq_ignore_ascii_case(stock) {
            ""
        } else if effect.eq_ignore_ascii_case(DUCK_BLUE) || effect.eq_ignore_ascii_case(DUCK_RED) {
            DUCK_RED
        } else {
            effect
        };
        if !selected.get_or_insert(name).eq_ignore_ascii_case(name) {
            selected = Some("mixed");
        }
    }
    Some(selected.unwrap_or_default().to_owned())
}

/// Set the three root-level effects of a rocket, pipe or sticky weapon.
/// A blank selection restores the distinct stock world, hit and water effects.
/// The invisible duck trail uses a separate particle on player hits.
pub fn patch_explosion(text: &str, effect: &str) -> Parsed<String> {
    if effect.eq_ignore_ascii_case("mixed")
        || effect.len() > 127
        || !effect
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
    {
        return Err("Invalid explosion particle name.".into());
    }
    let effects = if effect.is_empty() || effect.eq_ignore_ascii_case(STOCK_EFFECTS[0]) {
        STOCK_EFFECTS
    } else if effect.eq_ignore_ascii_case(DUCK_RED) || effect.eq_ignore_ascii_case(DUCK_BLUE) {
        [DUCK_RED, DUCK_BLUE, DUCK_RED]
    } else {
        [effect; 3]
    };
    let entries = parse(text)?;
    let root = weapon_root(&entries)?;
    let mut edits = Vec::new();
    let mut missing = Vec::new();
    for (key, particle) in EFFECT_KEYS.into_iter().zip(effects) {
        if let Some(old) = one(&root.children, key)? {
            let existing = old
                .text
                .as_deref()
                .ok_or_else(|| format!("Expected a plain {key} value."))?;
            if existing != particle {
                edits.push((old.value_start, old.end, format!("\"{particle}\"")));
            }
        } else {
            missing.push(format!("\"{key}\"\t\t\"{particle}\""));
        }
    }
    if !missing.is_empty() {
        edits.push(insertion(text, root, &missing.join("\n")));
    }
    let updated = apply_edits(text, edits);
    let check = parse(&updated)?;
    let checked_root = weapon_root(&check)?;
    for (key, particle) in EFFECT_KEYS.into_iter().zip(effects) {
        if value(checked_root, key)? != Some(particle) {
            return Err("Updated explosion settings failed validation.".into());
        }
    }
    Ok(updated)
}

pub fn basetexture(vmt: &str) -> Option<String> {
    let entries = parse(vmt).ok()?;
    let mut groups = entries.iter().filter(|e| e.text.is_none());
    let shader = groups.next()?;
    if shader.conditional || groups.next().is_some() {
        return None;
    }
    path(value(shader, "$basetexture").ok()??)
}

fn insertion(script: &str, parent: &Entry, content: &str) -> (usize, usize, String) {
    let at = parent.value_start + 1;
    let nl = if script.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let line = script[..parent.start]
        .rsplit(['\n', '\r'])
        .next()
        .unwrap_or("");
    let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
    let mut extra = String::new();
    for row in content.trim().lines() {
        extra.push_str(nl);
        extra.push_str(indent);
        extra.push_str("    ");
        extra.push_str(row);
    }
    if !script[at..]
        .trim_start_matches([' ', '\t'])
        .starts_with(['\n', '\r'])
    {
        extra.push_str(nl);
        extra.push_str(indent);
    }
    (at, at, extra)
}

/// Update only the normal crosshair, never the zoom or autoaim entries.
/// A malformed or ambiguous target is an error, not permission to guess.
pub fn patch(script: &str, block: &str) -> Parsed<String> {
    const FIELDS: [&str; 5] = ["file", "x", "y", "width", "height"];
    let generated = parse(block)?;
    let new = section(&generated, "crosshair")?.ok_or("Missing replacement crosshair.")?;
    if generated.len() != 1 || new.children.len() != FIELDS.len() {
        return Err("Expected a single generated crosshair block.".into());
    }
    let desired = sprite(new).ok_or("Invalid replacement sprite.")?;
    let entries = parse(script)?;
    let root = weapon_root(&entries)?;
    let data = section(&root.children, "TextureData")?;
    let mut edits = Vec::new();
    let child = &block[new.start..new.end];
    if let Some(data) = data {
        if let Some(old) = section(&data.children, "crosshair")? {
            if one(&old.children, "font")?.is_some() {
                return Err("Font-based crosshairs require a manual conversion.".into());
            }
            let mut missing = Vec::new();
            for key in FIELDS {
                let new_field = one(&new.children, key)?.ok_or("Incomplete replacement sprite.")?;
                if let Some(field) = one(&old.children, key)? {
                    if field.text.is_none() {
                        return Err(format!("Unexpected nested {key} group."));
                    }
                    edits.push((
                        field.value_start,
                        field.end,
                        block[new_field.value_start..new_field.end].to_owned(),
                    ));
                } else {
                    missing.push(&block[new_field.start..new_field.end]);
                }
            }
            if !missing.is_empty() {
                edits.push(insertion(script, old, &missing.join("\n")));
            }
        } else {
            edits.push(insertion(script, data, child));
        }
    } else {
        let body = child
            .lines()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        edits.push(insertion(
            script,
            root,
            &format!("\"TextureData\"\n{{\n{body}\n}}"),
        ));
    }
    let updated = apply_edits(script, edits);
    if crosshair(&updated) != Some(desired) {
        return Err("Updated script failed validation.".into());
    }
    Ok(updated)
}

fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> String {
    let mut updated = text.to_owned();
    edits.sort_unstable_by_key(|e| e.0);
    for (start, end, content) in edits.into_iter().rev() {
        updated.replace_range(start..end, &content);
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    const BLOCK: &str = r#""crosshair" { "file" "vgui/replay/thumbnails/new" "x" "9" "y" "9" "width" "46" "height" "46" }"#;

    #[test]
    fn explosion_edits_keep_sprite_sound_and_unrelated_fields() {
        let script = format!(
            "fWeaponData {{\r\n\tExplosionSound untouched // ExplosionEffect ignored\r\n\tExplosionEffect \"miss\"\r\n\tEXPLOSIONPLAYEREFFECT \"hit\"\r\n\tExplosionWaterEffect \"water\"\r\n\tTextureData {{ {BLOCK} }}\r\n}}"
        );
        assert_eq!(explosion(&script).as_deref(), Some("mixed"));
        let id = "ExplosionCore_sapperdestroyed";
        let unified = patch_explosion(&script, id).unwrap();
        assert_eq!(
            unified,
            script
                .replace("\"miss\"", &format!("\"{id}\""))
                .replace("\"hit\"", &format!("\"{id}\""))
                .replace("\"water\"", &format!("\"{id}\""))
        );
        assert_eq!(explosion(&unified).as_deref(), Some(id));
        let stock = patch_explosion(&unified, "").unwrap();
        assert_eq!(explosion(&stock).as_deref(), Some(""));
        assert_eq!(crosshair(&stock), crosshair(&script));
        for expected in STOCK_EFFECTS {
            assert!(stock.contains(&format!("\"{expected}\"")));
        }
        assert_eq!(patch_explosion(&stock, "").unwrap(), stock);
    }

    #[test]
    fn explosion_inserts_missing_keys_and_uses_player_duck_trail() {
        let script = "WeaponData {\r\n  Nested { ExplosionEffect ignored }\r\n}";
        assert_eq!(explosion(script).as_deref(), Some(""));
        let duck = patch_explosion(script, DUCK_RED).unwrap();
        assert!(duck.contains("Nested { ExplosionEffect ignored }"));
        assert!(!duck.replace("\r\n", "").contains('\n'));
        assert_eq!(duck.matches(DUCK_RED).count(), 2);
        assert_eq!(duck.matches(DUCK_BLUE).count(), 1);
        assert_eq!(explosion(&duck).as_deref(), Some(DUCK_RED));
        let one = patch_explosion(
            "WeaponData { ExplosionPlayerEffect x }",
            "mvm_shield_impact",
        )
        .unwrap();
        assert_eq!(one.matches("mvm_shield_impact").count(), 3);
    }

    #[test]
    fn explosion_distinguishes_mixed_water_and_hits_from_stock() {
        let stock = patch_explosion("WeaponData {}", "").unwrap();
        for marker in STOCK_EFFECTS {
            let script = stock.replace(marker, "mvm_shield_impact");
            assert_eq!(explosion(&script).as_deref(), Some("mixed"));
        }
        let partial = "WeaponData { ExplosionPlayerEffect mvm_shield_impact }";
        assert_eq!(explosion(partial).as_deref(), Some("mixed"));
        assert!(patch_explosion(partial, "mixed").is_err());
    }

    #[test]
    fn explosion_declines_invalid_edits() {
        for bad in [
            "WeaponData { ExplosionEffect x ExplosionEffect y }",
            "WeaponData { ExplosionWaterEffect {} }",
            "WeaponData { ExplosionPlayerEffect x [$WIN32] }",
            "WeaponData { ExplosionEffect a ExplosionPlayerEffect b ExplosionWaterEffect {} }",
        ] {
            assert!(patch_explosion(bad, "custom").is_err());
            assert_eq!(explosion(bad), None);
        }
        assert!(patch_explosion("WeaponData {}", "x\" extra \"x").is_err());
    }

    #[test]
    fn edits_only_target_values() {
        let text = concat!(
            "\u{feff}// WeaponData { }\r\n",
            "WeaponData { explosive spark SoundData { sound a sound b } ",
            "\"TextureData\" { zoom { file old } /* crosshair {} */ ",
            "\"cRoSsHaIr\" { file \"sprites\\\\sheet\" // retained }\r\n",
            "X -1 y 2 width 64 height 32 } } }\r\n"
        );
        let before = crosshair(text).unwrap();
        assert_eq!(before.file, "sprites/sheet");
        assert_eq!(
            (before.x, before.y, before.width, before.height),
            (-1, 2, 64, 32)
        );
        let after = patch(text, BLOCK).unwrap();
        let expected = text
            .replace("sprites\\\\sheet", "vgui/replay/thumbnails/new")
            .replace(
                "X -1 y 2 width 64 height 32",
                r#"X "9" y "9" width "46" height "46""#,
            );
        assert_eq!(after, expected);
        assert_eq!(patch(&after, BLOCK).unwrap(), after);
    }

    #[test]
    fn preserves_venom_shotgun_root() {
        let script =
            format!("fWeaponData\r\n{{\r\n\tTextureData {{ {BLOCK} }} // untouched\r\n}}\r\n");
        let old = script.replace("thumbnails/new", "thumbnails/old");
        assert_eq!(crosshair(&old).unwrap().file, "vgui/replay/thumbnails/old");
        assert_eq!(patch(&old, BLOCK).unwrap(), script);
        assert!(patch("fWeaponData {} WeaponData {}", BLOCK).is_err());
    }

    #[test]
    fn inserts_absent_groups_and_fields() {
        for script in [
            "WeaponData { // note\r\n\tunrelated 5\r\n}",
            "WeaponData { TextureData { } }",
            "WeaponData { TextureData { crosshair { file x } } }",
            "WeaponData { TextureData { zoom {file y} crosshair { } } }",
        ] {
            let result = patch(script, BLOCK).unwrap();
            let out = crosshair(&result).unwrap();
            assert_eq!((out.x, out.y, out.width, out.height), (9, 9, 46, 46));
            if script.contains("\r\n") {
                assert!(!result.replace("\r\n", "").contains('\n'));
            }
        }
    }

    #[test]
    fn malformed_or_ambiguous_is_not_patched() {
        for script in [
            "WeaponData { TextureData { crosshair {} }",
            "WeaponData { TextureData { crosshair {} crosshair {} } }",
            "WeaponData { TextureData { crosshair {} [$WIN32] } }",
            "WeaponData { TextureData { crosshair { file a file b } } }",
            "WeaponData { TextureData {} TextureData {} }",
            "WeaponData { /* unfinished",
            "WeaponData { file \"oops }",
            "other { TextureData {} }",
        ] {
            assert!(patch(script, BLOCK).is_err(), "{script}");
        }
        assert!(patch("WeaponData {}", &format!("{BLOCK} extra 1")).is_err());
    }

    #[test]
    fn material_ignores_nested_proxies_and_comments() {
        let text = r#"UnlitGeneric {
            // $basetexture wrong
            Proxies { Example { $basetexture wrong } }
            "$BaseTexture" "vgui\replay\\thumbnails/my dot"
        }"#;
        assert_eq!(
            basetexture(text).as_deref(),
            Some("vgui/replay/thumbnails/my dot")
        );
    }
}
