//! Store the source and slider values alongside each baked material. The
//! record contains the image itself, never a path to the imported file.
use crate::{
    assets::{Baked, Settings, Source},
    raster::{Filter, Tint},
};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

pub const LIMIT: usize = 68 * 1024 * 1024;

pub fn encode(src: &Source, settings: Settings) -> Result<Vec<u8>, String> {
    let title: String = src
        .title
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    let (mode, rgb) = match settings.tint {
        Tint::Original => (0, [0; 3]),
        // Mode 1 used weighted luminance before the mask was quantized.
        Tint::Ink(c) => (3, c),
        Tint::Solid(c) => (2, c),
    };
    // RTC1 has a fixed filter. RTC2 remembers Auto, with the original
    // point-sampling preference that a PNG cannot carry on its own.
    // RTC3 also stores native mode, the VTF sampling flag, and optional atlas coordinates.
    let extended = settings.native || src.point || src.origin.is_some();
    let mut out = if extended {
        b"RTC3"
    } else if settings.auto {
        b"RTC2"
    } else {
        b"RTC1"
    }
    .to_vec();
    out.extend((settings.base as u16).to_le_bytes());
    out.extend([
        settings.scale as u8,
        (match settings.filter {
            Filter::Sharp => 0,
            Filter::Smooth => 1,
            Filter::Crisp => 2,
        }) | if extended {
            (u8::from(src.preferred == Filter::Sharp) << 2)
                | (u8::from(settings.auto) << 3)
                | (u8::from(settings.native) << 4)
                | (u8::from(src.point) << 5)
                | (u8::from(src.origin.is_some()) << 6)
        } else if settings.auto && src.preferred == Filter::Sharp {
            4
        } else {
            0
        },
        mode,
    ]);
    out.extend(rgb);
    out.extend((title.len() as u16).to_le_bytes());
    out.extend(title.as_bytes());
    if let Some(origin) = src.origin {
        out.extend(origin);
    }
    PngEncoder::new(&mut out)
        .write_image(&src.pixels, src.width, src.height, ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

// The game material is authoritative. If the user replaced it or the
// original is missing, let the editor open the existing baked VTF directly.
pub fn recover(data: &[u8], actual: &Source) -> Option<(Source, Settings)> {
    let extended = data.starts_with(b"RTC3");
    let auto = data.starts_with(b"RTC2") || (extended && data.get(7).is_some_and(|b| b & 8 != 0));
    let native = extended && data.get(7).is_some_and(|b| b & 16 != 0);
    if data.len() < 14 || data.len() > LIMIT || !(auto || extended || data.starts_with(b"RTC1")) {
        return None;
    }
    let base = u16::from_le_bytes([data[4], data[5]]) as u32;
    let scale = data[6] as u32;
    if !(if native { 1..=2048 } else { 2..=768 }).contains(&base) || !(8..=96).contains(&scale) {
        return None;
    }
    let filter = match if extended {
        data[7] & !124
    } else if auto {
        data[7] & !4
    } else {
        data[7]
    } {
        0 => Filter::Sharp,
        1 => Filter::Smooth,
        2 => Filter::Crisp,
        _ => return None,
    };
    let rgb = [data[9], data[10], data[11]];
    let tint = match data[8] {
        0 => Tint::Original,
        1 | 3 => Tint::Ink(rgb),
        2 => Tint::Solid(rgb),
        _ => return None,
    };
    let settings = Settings {
        native,
        base,
        auto,
        scale,
        filter,
        tint,
    };
    if actual.width
        != (if native {
            settings.size()
        } else {
            settings.region()
        })
        || actual.height != actual.width
    {
        return None;
    }
    let end = 14 + u16::from_le_bytes([data[12], data[13]]) as usize;
    let title = std::str::from_utf8(data.get(14..end)?).ok()?;
    let origin = if extended && data[7] & 64 != 0 {
        Some(<[u8; 2]>::try_from(data.get(end..end + 2)?).ok()?)
    } else {
        None
    };
    let end = if origin.is_some() { end + 2 } else { end };
    if title.len() > 400
        || title.chars().any(char::is_control)
        || !data[end..].starts_with(b"\x89PNG")
    {
        return None;
    }
    let mut src = Source::from_bytes(&data[end..], title.to_owned()).ok()?;
    if extended {
        src.origin = origin;
        src.point = data[7] & 32 != 0;
    }
    if (auto || extended) && data[7] & 4 != 0 {
        src.preferred = Filter::Sharp;
    }
    let matches = if native {
        base == src.width.max(src.height)
            && actual.point == src.point
            && Baked::build(&src, settings).pixels == actual.pixels
    } else if data[8] == 1 {
        let n = settings.region();
        // Verify old artwork with its original renderer. The editor then
        // retains the source so subsequent tints start from clean pixels.
        crate::raster::sample(
            &src.pixels,
            src.width,
            src.height,
            n,
            n,
            Some(rgb),
            settings.filter,
        ) == actual.pixels
    } else {
        Baked::build(&src, settings).crop == actual.pixels
    };
    matches.then_some((src, settings))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_atlas_origin_survives_both_modes_and_color_changes() {
        for native in [true, false] {
            let mut source = Source::example();
            source.origin = Some([0, 0]);
            let settings = Settings {
                base: 64,
                native,
                auto: true,
                scale: 32,
                tint: Tint::Original,
                filter: if native {
                    Filter::Smooth
                } else {
                    Filter::Crisp
                },
            };
            let output = Baked::build(&source, settings);
            let stock = crate::native::preview(&source.pixels, 64, 64, false, Some([0, 0]));
            assert_eq!(output.crop, stock);
            let green = output.recolored(Tint::Ink([0, 255, 0]));
            assert_eq!(green.visible, output.visible);
            assert!(green
                .crop
                .iter()
                .skip(3)
                .step_by(4)
                .eq(output.crop.iter().skip(3).step_by(4)));
            let actual = Source {
                origin: None,
                point: !native,
                pixels: if native {
                    output.pixels.clone()
                } else {
                    output.crop.clone()
                },
                ..source.clone()
            };
            let data = encode(&source, settings).unwrap();
            let (src, decoded) = recover(&data, &actual).unwrap();
            assert_eq!(decoded, settings);
            assert_eq!(src.origin, source.origin);
            let end = 14 + source.title.len();
            assert!(recover(&data[..end + 1], &actual).is_none());
        }
    }

    #[test]
    fn old_tint_retains_original_without_recoloring_the_installed_image() {
        let mut src = Source::example();
        src.pixels[4 * (31 * 64 + 31)..4 * (31 * 64 + 31) + 3].copy_from_slice(&[0, 0, 255]);
        let settings = Settings {
            native: false,
            base: 64,
            scale: 46,
            tint: Tint::Ink([0, 255, 0]),
            filter: Filter::Crisp,
            auto: true,
        };
        let mut old = encode(&src, settings).unwrap();
        old[8] = 1;
        let n = settings.region();
        let mut texture = Source {
            pixels: crate::raster::sample(
                &src.pixels,
                64,
                64,
                n,
                n,
                Some([0, 255, 0]),
                settings.filter,
            ),
            width: n,
            height: n,
            ..src.clone()
        };
        assert_ne!(texture.pixels, Baked::build(&src, settings).crop);
        let (original, restored) = recover(&old, &texture).unwrap();
        assert_eq!(original.pixels, src.pixels);
        assert_eq!(restored, settings);
        texture.pixels[3] = 255;
        assert!(recover(&old, &texture).is_none());
    }
    #[test]
    fn older_crisp_recipe_reopens_on_new_pixel_default() {
        let mut src = Source::example();
        for (i, p) in src.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % 64, i / 64);
            let line = (25..39).contains(&x) && (31..33).contains(&y)
                || (25..39).contains(&y) && (31..33).contains(&x);
            *p = if line { [255; 4] } else { [0; 4] };
        }
        for filter in Filter::UI {
            let settings = Settings {
                native: false,
                base: 64,
                auto: false,
                scale: 46,
                tint: Tint::Original,
                filter,
            };
            let mut actual = src.clone();
            actual.width = 92;
            actual.height = 92;
            actual.pixels = Baked::build(&src, settings).crop;
            let (original, restored) = recover(&encode(&src, settings).unwrap(), &actual).unwrap();
            assert_eq!(original.preferred, Filter::Sharp);
            assert_eq!(restored, settings);
        }
    }

    #[test]
    fn non_destructive_round_trip_and_external_edits() {
        let mut src = Source::example();
        src.preferred = Filter::Sharp;
        let settings = Settings {
            native: false,
            base: 64,
            auto: true,
            scale: 46,
            tint: Tint::Ink([0, 255, 0]),
            filter: Filter::Sharp,
        };
        let bytes = encode(&src, settings).unwrap();
        let mut actual = Source {
            origin: None,
            point: false,
            kind: Default::default(),
            pixels: Baked::build(&src, settings).crop,
            title: "rt_test".into(),
            width: 92,
            height: 92,
            opaque: false,
            preferred: Filter::Sharp,
        };
        let (original, recovered) = recover(&bytes, &actual).unwrap();
        assert_eq!(original.pixels, src.pixels);
        assert_eq!(original.preferred, Filter::Sharp);
        assert_eq!(original.title, src.title);
        assert_eq!(recovered, settings);
        assert!(recover(&bytes[..13], &actual).is_none());
        actual.pixels[0] ^= 1;
        assert!(recover(&bytes, &actual).is_none());
    }
}
