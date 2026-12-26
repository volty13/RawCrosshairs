//! Static, uncompressed VTF 7.2 output for Source HUD sprites.
//! Field order and flags follow Valve's public SDK, src/public/vtf/vtf.h.

const HEADER_BYTES: usize = 80;
const POINT_SAMPLE: u32 = 0x0001;
const CLAMP_S: u32 = 0x0004;
const CLAMP_T: u32 = 0x0008;
const NO_MIP: u32 = 0x0100;
const NO_LOD: u32 = 0x0200;
const EIGHT_BIT_ALPHA: u32 = 0x2000;

/// Pixels are row-major RGBA8888 with straight (unassociated) alpha.
pub fn encode(size: u32, rgba: &[u8], point: bool) -> Result<Vec<u8>, String> {
    if !(16..=2048).contains(&size) || !size.is_power_of_two() {
        return Err("VTF side must be a power of two from 16 to 2048 pixels.".into());
    }
    if rgba.len() != (size * size * 4) as usize {
        return Err(format!("Expected {size} × {size} RGBA pixels."));
    }

    let mut flags = CLAMP_S | CLAMP_T | NO_MIP | NO_LOD | EIGHT_BIT_ALPHA;
    if point {
        flags |= POINT_SAMPLE;
    }
    // Explicit offsets avoid platform-dependent alignment of the reflectivity
    // vector at byte 32. The 7.2 header includes depth but no resource table.
    let mut header = [0u8; HEADER_BYTES];
    header[..4].copy_from_slice(b"VTF\0");
    header[4..8].copy_from_slice(&7u32.to_le_bytes());
    header[8..12].copy_from_slice(&2u32.to_le_bytes());
    header[12..16].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
    header[16..18].copy_from_slice(&(size as u16).to_le_bytes());
    header[18..20].copy_from_slice(&(size as u16).to_le_bytes());
    header[20..24].copy_from_slice(&flags.to_le_bytes());
    header[24..26].copy_from_slice(&1u16.to_le_bytes()); // One frame, starting at 0.
    header[48..52].copy_from_slice(&1.0f32.to_le_bytes()); // Bump scale.
    header[52..56].copy_from_slice(&0u32.to_le_bytes()); // IMAGE_FORMAT_RGBA8888.
    header[56] = 1; // Base image only.
    header[57..61].copy_from_slice(&(-1i32).to_le_bytes()); // No thumbnail, 0 × 0.
    header[63..65].copy_from_slice(&1u16.to_le_bytes()); // Depth.

    let mut file = Vec::with_capacity(HEADER_BYTES + rgba.len());
    file.extend_from_slice(&header);
    file.extend_from_slice(rgba);
    Ok(file)
}

/// The caller supplies a sanitized material stem without a path or extension.
pub fn material(name: &str) -> String {
    format!(
        r#""UnlitGeneric"
{{
    "$basetexture" "vgui/replay/thumbnails/{name}"
    "$translucent" "1"
    "$vertexcolor" "1"
    "$vertexalpha" "1"
    "$ignorez" "1"
    "$nofog" "1"
}}
"#
    )
}

/// A TextureData child for a valid centered region inside the padded VTF.
/// The exporter must place the image at this same integer offset for odd sizes.
pub fn script(name: &str, size: u32, region: u32) -> String {
    assert!(region > 0 && region <= size);
    let origin = (size - region) / 2;
    format!(
        r#""crosshair"
{{
    "file" "vgui/replay/thumbnails/{name}"
    "x" "{origin}"
    "y" "{origin}"
    "width" "{region}"
    "height" "{region}"
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_vtf_preserves_unassociated_rgba_and_dimensions() {
        let mut pixels = vec![0u8; 64 * 64 * 4];
        pixels[0..12].copy_from_slice(&[0, 255, 0, 127, 255, 64, 17, 0, 13, 30, 250, 255]);
        let bytes = encode(64, &pixels, true).unwrap();
        assert_eq!(&bytes[..4], b"VTF\0");
        let u32_at = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        assert_eq!((u32_at(4), u32_at(8)), (7, 2));
        assert_eq!(u32_at(12), 80);
        assert_eq!(&bytes[16..20], &[64, 0, 64, 0]);
        assert_eq!(u32_at(20), 0x230d);
        assert_eq!(&bytes[24..28], &[1, 0, 0, 0]);
        assert_eq!(u32_at(52), 0);
        assert_eq!(bytes[56], 1);
        assert_eq!(u32_at(57), u32::MAX);
        assert_eq!(&bytes[61..65], &[0, 0, 1, 0]);
        assert_eq!(&bytes[80..], pixels.as_slice());
    }

    #[test]
    fn filtering_only_changes_the_point_sample_bit() {
        let pixels = [255; 16 * 16 * 4];
        let mut filtered = encode(16, &pixels, false).unwrap();
        assert_eq!(filtered[20], 0x0c);
        filtered[20] |= 1;
        assert_eq!(filtered, encode(16, &pixels, true).unwrap());
    }

    #[test]
    fn rejects_bad_sizes_and_buffers() {
        for size in [0, 8, 46, 4096, u32::MAX] {
            assert!(encode(size, &[], true).is_err());
        }
        assert!(encode(46, &[0; 46 * 46 * 4], false).is_err());
        assert!(encode(16, &[0; 1023], true).is_err());
        assert!(encode(16, &[0; 1025], true).is_err());
    }

    #[test]
    fn script_and_material_agree_on_the_asset_and_crop() {
        let path = "vgui/replay/thumbnails/green_7";
        let vmt = material("green_7");
        assert!(vmt.contains(path));
        assert!(vmt.contains(r#""$vertexcolor" "1""#));
        assert!(vmt.contains(r#""$translucent" "1""#));
        for (region, offset) in [(46, 9), (47, 8), (64, 0)] {
            let block = script("green_7", 64, region);
            assert!(block.contains(path));
            for (key, value) in [
                ("x", offset),
                ("y", offset),
                ("width", region),
                ("height", region),
            ] {
                assert!(block.contains(&format!(r#""{key}" "{value}""#)));
            }
        }
    }
}
