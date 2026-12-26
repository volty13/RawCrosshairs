use crate::{
    decode,
    raster::{self, Filter, Tint},
    vtf,
};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Source {
    pub origin: crate::native::Origin,
    pub point: bool,
    pub kind: crate::defaults::Kind,
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub opaque: bool,
    pub preferred: Filter,
}

impl Source {
    #[cfg(test)]
    pub fn example() -> Self {
        let (pixels, width, height) = raster::example();
        Self {
            origin: None,
            point: false,
            kind: Default::default(),
            pixels,
            width,
            height,
            title: "Split dot".into(),
            opaque: false,
            preferred: Filter::Crisp,
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        const LIMIT: u64 = 32 * 1024 * 1024;
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("File exceeds the 32 MB import limit.".into());
        }
        let title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(80)
            .collect();
        Self::from_bytes(&bytes, title)
    }

    pub fn from_bytes(bytes: &[u8], title: String) -> Result<Self, String> {
        if bytes.starts_with(b"VTF\0") {
            if let Some(source) = crate::defaults::recognized(bytes) {
                return Ok(source);
            }
        }
        let (pixels, width, height) = if bytes.starts_with(b"VTF\0") {
            decode::decode(bytes)?
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            let mut reader =
                image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(160 * 1024 * 1024);
            reader.limits(limits);
            let rgba = reader
                .decode()
                .map_err(|e| format!("Cannot decode PNG. {e}"))?
                .into_rgba8();
            let (w, h) = rgba.dimensions();
            (rgba.into_raw(), w, h)
        } else {
            return Err("Open a transparent PNG or a static VTF.".into());
        };
        if !pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0) {
            return Err("The entire image is transparent.".into());
        }
        let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
        let preferred = Filter::for_source(bytes, &pixels, width, height);
        Ok(Self {
            origin: None,
            point: bytes.starts_with(b"VTF\0") && bytes.get(20).is_some_and(|b| b & 1 != 0),
            kind: Default::default(),
            pixels,
            width,
            height,
            title,
            opaque,
            preferred,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    /// Leave source pixels at their original resolution for TF2 to sample.
    pub native: bool,
    pub base: u32,
    pub scale: u32,
    pub tint: Tint,
    pub filter: Filter,
    /// Keep the resolved filter for exact export, and remember whether a
    /// later size change should automatically select a new one.
    pub auto: bool,
}
impl Settings {
    pub fn region(&self) -> u32 {
        ((self.base * self.scale + 16) / 32).clamp(1, 768)
    }
    pub fn size(&self) -> u32 {
        self.region()
            .max(if self.native { self.base } else { 0 })
            .next_power_of_two()
            .max(16)
    }
}

pub struct Baked {
    origin: crate::native::Origin,
    pub pixels: Vec<u8>,
    pub crop: Vec<u8>,
    pub visible: (u32, u32),
    pub settings: Settings,
}

impl Baked {
    // Native materials use the TF2 shader to stretch the original sprite.
    // The texture may contain transparent padding but no scaled artwork.
    fn native_pixels(src: &Source, settings: Settings) -> Vec<u8> {
        let side = settings.base;
        let size = settings.size();
        let mut pixels = vec![0; (4 * size * size) as usize];
        let x = (size - side) / 2 + (side - src.width) / 2;
        let y = (size - side) / 2 + (side - src.height) / 2;
        for (row, data) in src.pixels.chunks_exact(4 * src.width as usize).enumerate() {
            let i = 4 * ((row + y as usize) * size as usize + x as usize);
            pixels[i..i + data.len()].copy_from_slice(data);
        }
        pixels
    }

    fn from_native(mut pixels: Vec<u8>, settings: Settings, origin: crate::native::Origin) -> Self {
        let size = settings.size();
        let side = settings.base;
        let start = (size - side) / 2;
        let n = settings.region();
        raster::paint(&mut pixels, size, side, settings.tint, Filter::Sharp);
        let mut original = Vec::with_capacity((4 * side * side) as usize);
        for y in 0..side {
            let i = (4 * ((start + y) * size + start)) as usize;
            original.extend_from_slice(&pixels[i..i + 4 * side as usize]);
        }
        let crop =
            crate::native::preview(&original, side, n, settings.filter == Filter::Sharp, origin);
        let (mut l, mut r, mut t, mut b) = (n, 0, n, 0);
        for (index, p) in crop.as_chunks::<4>().0.iter().enumerate() {
            if p[3] != 0 {
                let x = index as u32 % n;
                let y = index as u32 / n;
                l = l.min(x);
                r = r.max(x + 1);
                t = t.min(y);
                b = b.max(y + 1);
            }
        }
        Self {
            origin,
            settings,
            pixels,
            crop,
            visible: (r.saturating_sub(l), b.saturating_sub(t)),
        }
    }

    pub fn material(&self, name: &str, kind: crate::defaults::Kind) -> String {
        if self.settings.native || self.origin.is_some() {
            crate::native::material(
                name,
                if self.settings.native {
                    self.settings.base
                } else {
                    self.settings.region()
                },
                self.settings.size(),
                self.settings.region(),
                self.origin,
                !self.settings.native,
            )
        } else {
            kind.material(name)
        }
    }

    /// Fast path for the editor. Reuse the exact shape and sample positions.
    pub fn recolored(&self, tint: Tint) -> Self {
        debug_assert_eq!(self.settings.tint, Tint::Original);
        let settings = Settings {
            tint,
            ..self.settings
        };
        if settings.native {
            return Self::from_native(self.pixels.clone(), settings, self.origin);
        }
        let n = settings.region();
        let size = settings.size();
        let mut pixels = self.pixels.clone();
        raster::paint(&mut pixels, size, n, tint, settings.filter);
        let start = (size - n) / 2;
        let mut crop = Vec::with_capacity(self.crop.len());
        for y in 0..n {
            let i = (4 * ((start + y) * size + start)) as usize;
            crop.extend_from_slice(&pixels[i..i + 4 * n as usize]);
        }
        Self {
            settings,
            pixels,
            crop,
            origin: self.origin,
            visible: self.visible,
        }
    }

    pub fn build(src: &Source, settings: Settings) -> Self {
        if settings.native {
            return Self::from_native(Self::native_pixels(src, settings), settings, src.origin);
        }
        let n = settings.region();
        let size = settings.size();
        let stock;
        let artwork = if src.origin.is_some() && src.width == n && src.height == n && settings.auto
        {
            stock = crate::native::preview(&src.pixels, n, n, src.point, src.origin);
            &stock
        } else {
            &src.pixels
        };
        let pixels = raster::bake(
            artwork,
            src.width,
            src.height,
            n,
            size,
            settings.tint,
            settings.filter,
        );
        let start = (size - n) / 2;
        let mut crop = Vec::with_capacity((n * n * 4) as usize);
        let (mut l, mut r, mut t, mut b) = (n, 0, n, 0);
        for y in 0..n {
            let idx = (4 * ((start + y) * size + start)) as usize;
            let row = &pixels[idx..idx + 4 * n as usize];
            crop.extend_from_slice(row);
            for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
                if p[3] != 0 {
                    l = l.min(x as u32);
                    r = r.max(x as u32 + 1);
                    t = t.min(y);
                    b = b.max(y + 1);
                }
            }
        }
        Self {
            origin: src.origin,
            pixels,
            crop,
            visible: (r.saturating_sub(l), b.saturating_sub(t)),
            settings,
        }
    }

    pub fn name(&self, label: &str) -> String {
        let raw = label
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .take(32)
            .collect::<String>();
        let clean = raw.trim_matches('_');
        let clean = if clean.is_empty() { "crosshair" } else { clean };
        let mode = match self.settings.tint {
            Tint::Original => "original".to_owned(),
            Tint::Solid([r, g, b]) => format!("fill_{r:02x}{g:02x}{b:02x}"),
            Tint::Ink([r, g, b]) => format!("tint_{r:02x}{g:02x}{b:02x}"),
        };
        let filter = if self.settings.native {
            "n"
        } else {
            self.settings.filter.suffix()
        };
        format!("rt_{clean}_{mode}_{}{filter}", self.settings.region())
    }

    /// Only write into a newly created directory. The script is a snippet,
    /// deliberately kept out of the game's scripts folder.
    pub fn export(
        &self,
        parent: &Path,
        label: &str,
        kind: crate::defaults::Kind,
    ) -> Result<PathBuf, String> {
        if self.visible.0 == 0 && kind != crate::defaults::Kind::Hidden {
            return Err("No visible pixels. Increase the scale or choose Smooth.".into());
        }
        let n = self.settings.region();
        let size = self.settings.size();
        let vtf = match kind.raw() {
            Some(raw) => raw,
            None => vtf::encode(size, &self.pixels, self.settings.filter != Filter::Smooth)?,
        };
        let base = self.name(label);
        let (name, dir) = (1..=999)
            .map(|i| {
                let name = if i == 1 {
                    base.clone()
                } else {
                    format!("{base}_{i}")
                };
                let dir = parent.join(&name);
                (name, dir)
            })
            .find_map(|(name, dir)| match fs::create_dir(&dir) {
                Ok(()) => Some(Ok((name, dir))),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e.to_string())),
            })
            .ok_or("Too many exports of this name. Choose a new folder.")??;
        let write = || -> std::io::Result<()> {
            let mat = dir.join("materials/vgui/replay/thumbnails");
            fs::create_dir_all(&mat)?;
            let store = |path: PathBuf, bytes: &[u8]| fs::File::create_new(path)?.write_all(bytes);
            store(mat.join(format!("{name}.vtf")), &vtf)?;
            store(
                mat.join(format!("{name}.vmt")),
                self.material(&name, kind).as_bytes(),
            )?;
            store(
                dir.join("crosshair-block.txt"),
                vtf::script(&name, size, n).as_bytes(),
            )?;
            let png = fs::File::create_new(dir.join("preview.png"))?;
            image::ImageEncoder::write_image(
                image::codecs::png::PngEncoder::new(png),
                &self.crop,
                n,
                n,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(std::io::Error::other)?;
            store(dir.join("Read me.txt"),format!("RawCrosshairs   /   {name}\r\n\r\nThe PNG previews the {n} x {n} sprite. The VTF is {size} x {size}. Keep the matching VMT for in-game sizing.\r\n\r\nFor a weapon-script setup, close TF2 and back up your custom pack first.\r\nMerge the materials folder into that pack, keeping its subfolders. In an\r\nexisting complete weapon script, replace just the crosshair block inside\r\nTextureData with the contents of crosshair-block.txt. The snippet alone\r\nis not a weapon script. Reopen TF2.\r\n\r\nFor the selected size and color, use these console settings\r\n\r\ncl_crosshair_file \"\"\r\ncl_crosshair_scale 32\r\ncl_crosshair_red 255\r\ncl_crosshair_green 255\r\ncl_crosshair_blue 255\r\n\r\nThese apply globally. Some weapons share scripts or adjust their own scale.\r\n").as_bytes())?;
            Ok(())
        };
        write().map_err(|err| format!("Incomplete export at {}. {err}", dir.display()))?;
        Ok(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_to_green_vtf_export_round_trip() {
        let root = std::env::temp_dir().join(format!(
            "reticle-export-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let source = Source::example();
        let input = root.join("crosshair7.png");
        image::save_buffer(&input, &source.pixels, 64, 64, image::ColorType::Rgba8).unwrap();
        let src = Source::load(&input).unwrap();
        assert_eq!(src.pixels, source.pixels);
        let settings = Settings {
            native: false,
            base: 64,
            auto: false,
            scale: 46,
            tint: Tint::Ink([0, 255, 0]),
            filter: Filter::Sharp,
        };
        let baked = Baked::build(&src, settings);
        let folder = baked.export(&root, "crosshair7", src.kind).unwrap();
        let second = baked.export(&root, "crosshair7", src.kind).unwrap();
        assert_ne!(folder, second);
        let base = folder.file_name().unwrap().to_string_lossy();
        let mat = folder.join("materials/vgui/replay/thumbnails");
        let loaded = Source::load(&mat.join(format!("{base}.vtf"))).unwrap();
        assert_eq!((loaded.width, loaded.height), (128, 128));
        assert_eq!(loaded.pixels, baked.pixels);
        assert!(loaded.pixels.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
        assert!(loaded.pixels.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
        assert_eq!(loaded.pixels[3], 0);
        assert_eq!(
            Source::load(&folder.join("preview.png")).unwrap().pixels,
            baked.crop
        );
        assert!(fs::read_to_string(folder.join("crosshair-block.txt"))
            .unwrap()
            .contains("\"width\" \"92\""));
        assert!(mat.join(format!("{base}.vmt")).exists());
        assert_eq!(Source::load(&input).unwrap().pixels, source.pixels);
        fs::remove_dir_all(root).unwrap();
    }
}
