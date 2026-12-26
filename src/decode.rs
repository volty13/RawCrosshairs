//! 2D VTF import. The output is one full-resolution frame in straight RGBA8.
//! Field layout and format numbers follow Valve's public vtf.h and imageformat.h.

fn u16_at(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}

fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

// Width and height have already been capped at 2048 (255 for thumbnails).
fn level_bytes(format: u32, w: usize, h: usize) -> Result<usize, String> {
    let blocks = w.div_ceil(4) * h.div_ceil(4);
    match format {
        0 | 1 | 11 | 12 | 16 => Ok(w * h * 4),
        2 | 3 => Ok(w * h * 3),
        5 | 8 => Ok(w * h),
        6 => Ok(w * h * 2),
        13 | 20 => Ok(blocks * 8),
        14 | 15 => Ok(blocks * 16),
        _ => Err(format!(
            "Unsupported VTF image format {format}. Try an RGBA8888 VTF or PNG."
        )),
    }
}

pub fn decode(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    read_frame(bytes, None)
}

/// Select a zero-based frame without expanding the rest of the animation.
pub fn decode_frame(bytes: &[u8], frame: usize) -> Result<(Vec<u8>, u32, u32), String> {
    read_frame(bytes, Some(frame))
}

fn read_frame(bytes: &[u8], requested: Option<usize>) -> Result<(Vec<u8>, u32, u32), String> {
    if bytes.len() < 64 || !bytes.starts_with(b"VTF\0") {
        return Err("Missing or incomplete VTF header.".into());
    }
    let minor = u32_at(bytes, 8);
    if u32_at(bytes, 4) != 7 || minor > 5 {
        return Err("Only VTF 7.0 through 7.5 are supported.".into());
    }
    let header = u32_at(bytes, 12) as usize;
    let min_header = match minor {
        0 | 1 => 64,
        2 => 65,
        _ => 80,
    };
    if header < min_header || header > bytes.len() {
        return Err("Invalid VTF header length.".into());
    }
    let (w, h) = (u16_at(bytes, 16) as usize, u16_at(bytes, 18) as usize);
    if w == 0 || h == 0 || w > 2048 || h > 2048 {
        return Err("VTF dimensions must be between 1 and 2048 pixels per side.".into());
    }
    let frames = usize::from(u16_at(bytes, 24));
    let frame = requested.unwrap_or(0);
    if frame >= frames {
        return Err("VTF frame index out of range.".into());
    }
    if requested.is_none() && frames != 1 {
        return Err("This import requires a static VTF. Import a single frame as a PNG.".into());
    }
    if (minor >= 2 && u16_at(bytes, 63) != 1) || u32_at(bytes, 20) & 0x4000 != 0 {
        return Err("Only flat 2D textures are supported.".into());
    }
    let format = u32_at(bytes, 52);
    let levels = bytes[56] as u32;
    if levels == 0 || levels > w.max(h).ilog2() + 1 {
        return Err("Invalid mipmap count.".into());
    }

    let image_start = if minor >= 3 {
        let count = u32_at(bytes, 68) as usize;
        if count > 32 || 80 + count * 8 > header {
            return Err("Invalid VTF resource table.".into());
        }
        let entry = bytes[80..80 + count * 8]
            .as_chunks::<8>()
            .0
            .iter()
            .find(|r| r[..4] == [0x30, 0, 0, 0])
            .ok_or("Missing VTF image resource.")?;
        u32_at(entry, 4) as usize
    } else {
        let (tw, th) = (bytes[61] as usize, bytes[62] as usize);
        let thumbnail = if tw == 0 && th == 0 {
            0
        } else if tw == 0 || th == 0 {
            return Err("Invalid VTF thumbnail dimensions.".into());
        } else {
            level_bytes(u32_at(bytes, 57), tw, th)?
        };
        header.checked_add(thumbnail).ok_or("Invalid VTF offset.")?
    };
    if image_start < header {
        return Err("VTF image overlaps its header.".into());
    }
    // VTF groups frames by mip level, smallest first. Each smaller level
    // includes every frame, even when we're only decoding frame zero.
    let mut image = bytes
        .get(image_start..)
        .ok_or("Invalid VTF image offset.")?;
    for level in (1..levels).rev() {
        let skip = level_bytes(format, (w >> level).max(1), (h >> level).max(1))?
            .checked_mul(frames)
            .ok_or("VTF mipmap size overflow.")?;
        image = image.get(skip..).ok_or("Incomplete VTF mipmaps.")?;
    }
    let stride = level_bytes(format, w, h)?;
    let expected = stride
        .checked_mul(frames)
        .ok_or("VTF frame size overflow.")?;
    if image.len() < expected {
        return Err("Incomplete VTF image.".into());
    }
    let data = &image[frame * stride..(frame + 1) * stride];
    let mut rgba = vec![0; w * h * 4];
    if matches!(format, 13..=15 | 20) {
        decode_blocks(data, format, w, h, &mut rgba);
    } else {
        let stride = data.len() / (w * h);
        for (src, dst) in data.chunks_exact(stride).zip(rgba.as_chunks_mut::<4>().0) {
            let pixel = match format {
                0 => [src[0], src[1], src[2], src[3]],   // RGBA
                1 => [src[3], src[2], src[1], src[0]],   // ABGR
                2 => [src[0], src[1], src[2], 255],      // RGB
                3 | 16 => [src[2], src[1], src[0], 255], // BGR or BGRX
                5 => [src[0], src[0], src[0], 255],      // intensity
                6 => [src[0], src[0], src[0], src[1]],   // intensity + alpha
                8 => [255, 255, 255, src[0]],            // alpha only
                11 => [src[1], src[2], src[3], src[0]],  // ARGB
                12 => [src[2], src[1], src[0], src[3]],  // BGRA
                _ => return Err("Unsupported VTF pixel layout.".into()),
            };
            dst.copy_from_slice(&pixel);
        }
    }
    Ok((rgba, w as u32, h as u32))
}

fn rgb565(c: u16) -> [u8; 4] {
    let (r, g, b) = ((c >> 11) as u8, ((c >> 5) & 63) as u8, (c & 31) as u8);
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
        255,
    ]
}

fn blend(a: u8, b: u8, step: u16, count: u16) -> u8 {
    ((u16::from(a) * (count - step) + u16::from(b) * step) / count) as u8
}

fn decode_blocks(src: &[u8], format: u32, w: usize, h: usize, dst: &mut [u8]) {
    let bc1 = matches!(format, 13 | 20);
    let block_width = w.div_ceil(4);
    for (index, block) in src.chunks_exact(if bc1 { 8 } else { 16 }).enumerate() {
        let colors = &block[block.len() - 8..];
        let (a, b) = (u16_at(colors, 0), u16_at(colors, 2));
        let mut palette = [rgb565(a), rgb565(b), [0, 0, 0, 255], [0, 0, 0, 255]];
        let transparent = bc1 && a <= b;
        for channel in 0..3 {
            let (lo, hi) = (palette[0][channel], palette[1][channel]);
            palette[2][channel] = blend(lo, hi, 1, if transparent { 2 } else { 3 });
            palette[3][channel] = blend(lo, hi, 2, 3);
        }
        if transparent {
            palette[3] = [0; 4];
        }
        let indices = u32_at(colors, 4);
        let mut alphas = [block[0], block[1], 0, 0, 0, 0, 0, 255];
        let mut alpha_bits = 0u64;
        if format == 15 {
            let steps = if block[0] > block[1] { 7 } else { 5 };
            for step in 1..steps {
                alphas[step as usize + 1] = blend(block[0], block[1], step, steps);
            }
            for (i, &v) in block[2..8].iter().enumerate() {
                alpha_bits |= (v as u64) << (8 * i);
            }
        }
        for p in 0..16 {
            let x = 4 * (index % block_width) + p % 4;
            let y = 4 * (index / block_width) + p / 4;
            if x >= w || y >= h {
                continue;
            }
            let mut pixel = palette[((indices >> (2 * p)) & 3) as usize];
            if format == 14 {
                pixel[3] = ((block[p / 2] >> ((p % 2) * 4)) & 15) * 17;
            } else if format == 15 {
                pixel[3] = alphas[((alpha_bits >> (3 * p)) & 7) as usize];
            }
            let start = 4 * (x + y * w);
            dst[start..start + 4].copy_from_slice(&pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(w: u16, h: u16, format: u8) -> Vec<u8> {
        let mut file = vec![0; 80];
        file[..4].copy_from_slice(b"VTF\0");
        file[4] = 7;
        file[8] = 2;
        file[12] = 80;
        file[16..18].copy_from_slice(&w.to_le_bytes());
        file[18..20].copy_from_slice(&h.to_le_bytes());
        file[24] = 1;
        file[52] = format;
        file[56] = 1;
        file[63] = 1;
        file
    }

    #[test]
    fn legacy_bgra_skips_thumbnail_and_mips() {
        let mut file = header(2, 1, 12);
        file[56] = 2;
        file[57] = 13;
        file[61] = 4;
        file[62] = 4;
        file.extend([0; 12]); // One DXT1 thumbnail block, then one BGRA mip texel
        file.extend([3, 2, 1, 128, 6, 5, 4, 0]);
        assert_eq!(
            decode(&file).unwrap(),
            (vec![1, 2, 3, 128, 4, 5, 6, 0], 2, 1)
        );
        for end in 0..file.len() {
            assert!(decode(&file[..end]).is_err());
        }
    }

    #[test]
    fn animation_skips_every_frame_of_each_smaller_mip() {
        let mut file = header(4, 1, 0);
        file[24] = 2;
        file[56] = 3;
        file.extend([17; 8]); // Two frames at 1 × 1
        file.extend([29; 16]); // Two frames at 2 × 1
        file.extend([43; 16]);
        file.extend([65; 16]);
        assert!(decode(&file).is_err());
        assert_eq!(decode_frame(&file, 0).unwrap().0, [43; 16]);
        assert_eq!(decode_frame(&file, 1).unwrap().0, [65; 16]);
        assert!(decode_frame(&file, 2).is_err());
        assert!(decode_frame(&file, usize::MAX).is_err());
        for end in 0..file.len() {
            assert!(decode_frame(&file[..end], 0).is_err());
        }
    }

    #[test]
    fn dxt5_frames_use_the_image_resource_and_block_stride() {
        let mut file = header(4, 4, 15);
        file[8] = 4;
        file[12] = 88;
        file[24] = 2;
        file[68] = 1;
        file.extend([0x30, 0, 0, 0, 88, 0, 0, 0]);
        for alpha in [42, 197] {
            file.extend([alpha, 0, 0, 0, 0, 0, 0, 0, 0xe0, 7, 0, 0, 0, 0, 0, 0]);
        }
        for (frame, alpha) in [42, 197].into_iter().enumerate() {
            assert_eq!(
                decode_frame(&file, frame).unwrap().0,
                [0, 255, 0, alpha].repeat(16)
            );
        }
    }

    #[test]
    fn resource_table_uses_absolute_offset() {
        let mut file = header(1, 1, 0);
        file[8] = 5;
        file[12] = 96;
        file[68] = 2;
        file.extend([1, 0, 0, 0, 96, 0, 0, 0, 48, 0, 0, 0, 104, 0, 0, 0]);
        file.extend([0; 8]);
        file.extend([10, 20, 30, 40]);
        assert_eq!(decode(&file).unwrap().0, [10, 20, 30, 40]);
        file[92..96].fill(255);
        assert!(decode(&file).is_err());
        file[68] = 255;
        assert!(decode(&file).is_err());
    }

    #[test]
    fn bc1_transparency_and_partial_block() {
        let mut file = header(2, 1, 20);
        file.extend([0, 0, 255, 255, 13, 0, 0, 0]);
        assert_eq!(decode(&file).unwrap().0, [255, 255, 255, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn bc2_explicit_and_bc3_interpolated_alpha() {
        let mut file = header(2, 1, 14);
        file.extend([0xa3, 0, 0, 0, 0, 0, 0, 0, 0xe0, 7, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decode(&file).unwrap().0, [0, 255, 0, 51, 0, 255, 0, 170]);
        file[52] = 15;
        file[80..83].copy_from_slice(&[210, 0, 2 | (7 << 3)]);
        assert_eq!(decode(&file).unwrap().0, [0, 255, 0, 180, 0, 255, 0, 30]);
        file[80..83].copy_from_slice(&[0, 210, 6 | (7 << 3)]);
        assert_eq!(decode(&file).unwrap().0, [0, 255, 0, 0, 0, 255, 0, 255]);
    }

    #[test]
    fn rejects_animation_cubemap_invalid_levels_and_oversize() {
        for (field, value) in [
            (24, 2),
            (21, 64),
            (56, 0),
            (56, 255),
            (63, 2),
            (52, 255),
            (17, 9),
        ] {
            let mut file = header(1, 1, 0);
            file.extend([255; 4]);
            file[field] = value;
            assert!(decode(&file).is_err());
        }
    }
}
