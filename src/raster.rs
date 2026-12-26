//! Straight RGBA8 in and out. Interpolation uses alpha-weighted RGB.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Original,
    /// Scale the chosen color by the artwork's luminance, retaining outlines.
    Ink([u8; 3]),
    /// Use the image as an alpha mask, recoloring outlines as well.
    Solid([u8; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Sharp,
    Smooth,
}

/// Make a sampling table for one axis. Both axes use the longer source side
/// to preserve aspect ratio, including fractional padding on the shorter axis.
fn axis(len: u32, longest: u32, region: u32, filter: Filter) -> Vec<Vec<(usize, f64)>> {
    let mid = len as f64 / 2.0;
    let step = longest as f64 / region as f64;
    let limit = len as f64;
    let mut table = Vec::with_capacity(region as usize);
    for i in 0..region {
        let mut taps = Vec::new();
        let at = i as f64 - region as f64 / 2.0;
        let lo = mid + at * step;
        let hi = mid + (at + 1.0) * step;
        let center = mid + (at + 0.5) * step;
        if filter == Filter::Sharp {
            if (0.0..=limit).contains(&center) {
                // Resolve exact ties toward the middle to keep matched arms symmetric.
                let p = if center > mid {
                    center.ceil() - 1.0
                } else {
                    center.floor()
                };
                taps.push((p as usize, 1.0));
            }
        } else if step >= 1.0 {
            // Integrate the area of each source pixel under this output pixel.
            for p in lo.max(0.0).floor() as usize..hi.min(limit).ceil() as usize {
                let start = p as f64;
                let overlap = hi.min(start + 1.0) - lo.max(start);
                taps.push((p, overlap / step));
            }
        } else if hi > 0.0 && lo < limit {
            let coverage = ((hi.min(limit) - lo.max(0.0)) / step).min(1.0);
            let pos = (center - 0.5).clamp(0.0, limit - 1.0);
            let p = pos.floor() as usize;
            let frac = pos.fract();
            taps.push((p, (1.0 - frac) * coverage));
            if frac > 0.0 {
                taps.push((p + 1, frac * coverage));
            }
        }
        table.push(taps);
    }
    table
}

/// Fit the complete input canvas in the script's square region. Deliberate
/// transparent margins inside the PNG are preserved. For an odd difference
/// between size and region, the extra column and row sit at right and bottom.
pub fn bake(
    src: &[u8],
    width: u32,
    height: u32,
    region: u32,
    size: u32,
    tint: Tint,
    filter: Filter,
) -> Vec<u8> {
    assert!(width > 0 && height > 0 && region > 0 && region <= size);
    assert_eq!(src.len(), width as usize * height as usize * 4);
    let longest = width.max(height);
    let xs = axis(width, longest, region, filter);
    let ys = axis(height, longest, region, filter);
    let base = ((size - region) / 2) as usize;
    let stride = size as usize;
    let mut dst = vec![0u8; stride * stride * 4];
    for (y, rows) in ys.iter().enumerate() {
        if rows.is_empty() {
            continue;
        }
        for (x, cols) in xs.iter().enumerate() {
            let mut rgb = [0.0; 3];
            let mut alpha = 0.0;
            for &(row, wy) in rows {
                for &(col, wx) in cols {
                    let index = 4 * (row * width as usize + col);
                    let a = src[index + 3] as f64 * wx * wy;
                    alpha += a;
                    for c in 0..3 {
                        rgb[c] += a * src[index + c] as f64;
                    }
                }
            }
            if alpha < 0.5 {
                continue;
            }
            let color = match tint {
                Tint::Original => rgb.map(|v| (v / alpha).round() as u8),
                Tint::Ink(ink) => {
                    let lum =
                        (54.0 * rgb[0] + 183.0 * rgb[1] + 19.0 * rgb[2]) / (256.0 * 255.0 * alpha);
                    ink.map(|v| (lum * v as f64).round() as u8)
                }
                Tint::Solid(ink) => ink,
            };
            let index = 4 * ((base + y) * stride + base + x);
            dst[index..index + 3].copy_from_slice(&color);
            dst[index + 3] = alpha.round() as u8;
        }
    }
    if filter == Filter::Smooth {
        extend_edges(&mut dst, stride, base, region as usize);
    }
    dst
}

/// Supply RGB for transparent neighbors so bilinear texture sampling does
/// not introduce dark outlines. Only nonzero-alpha texels contribute.
fn extend_edges(dst: &mut [u8], stride: usize, base: usize, region: usize) {
    for y in base..base + region {
        for x in base..base + region {
            let index = 4 * (y * stride + x);
            if dst[index + 3] != 0 {
                continue;
            }
            let mut total = 0u32;
            let mut rgb = [0u32; 3];
            for row in y.saturating_sub(1)..=(y + 1).min(stride - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(stride - 1) {
                    let n = 4 * (row * stride + col);
                    let a = dst[n + 3] as u32;
                    total += a;
                    for c in 0..3 {
                        rgb[c] += dst[n + c] as u32 * a;
                    }
                }
            }
            if total > 0 {
                dst[index..index + 3]
                    .copy_from_slice(&rgb.map(|v| ((v + total / 2) / total) as u8));
            }
        }
    }
}

/// A split cross with a central dot. Coordinates are distances in pixel
/// pairs mirrored around the four center pixels of the even-sized canvas.
pub fn example() -> (Vec<u8>, u32, u32) {
    let mut rgba = vec![0; 64 * 64 * 4];
    for y in 0usize..64 {
        for x in 0usize..64 {
            let dx = x.max(63 - x) - 32;
            let dy = y.max(63 - y) - 32;
            let near = dx.min(dy);
            let far = dx.max(dy);
            let value = if far == 0 || (near == 0 && (5..14).contains(&far)) {
                255
            } else if far < 2 || (near < 2 && (4..15).contains(&far)) {
                0
            } else {
                continue;
            };
            let i = (64 * y + x) * 4;
            rgba[i..i + 4].copy_from_slice(&[value, value, value, 255]);
        }
    }
    (rgba, 64, 64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_preserves_alpha_and_can_retain_black() {
        let src = [
            255, 255, 255, 128, 0, 0, 0, 255, 128, 128, 128, 65, 0, 0, 0, 0,
        ];
        let green = [0, 255, 0];
        let ink = bake(&src, 2, 2, 2, 2, Tint::Ink(green), Filter::Sharp);
        assert_eq!(
            ink,
            [0, 255, 0, 128, 0, 0, 0, 255, 0, 128, 0, 65, 0, 0, 0, 0]
        );
        let solid = bake(&src, 2, 2, 2, 2, Tint::Solid(green), Filter::Sharp);
        assert_eq!(&solid[4..8], [0, 255, 0, 255]);
        assert_eq!(solid[11], 65);
        assert_eq!(solid[15], 0);
    }

    #[test]
    fn smooth_filters_exclude_the_rgb_of_transparent_pixels() {
        let src = [0, 255, 0, 255, 255, 0, 0, 0, 0, 255, 0, 255, 255, 0, 0, 0];
        let small = bake(&src, 2, 2, 1, 1, Tint::Original, Filter::Smooth);
        assert_eq!(small, [0, 255, 0, 128]);
        let big = bake(&src, 2, 2, 4, 4, Tint::Original, Filter::Smooth);
        assert_eq!(&big[4..8], [0, 255, 0, 191]);
        assert_eq!(&big[8..12], [0, 255, 0, 64]);
        assert_eq!(&big[12..16], [0, 255, 0, 0]);
    }

    #[test]
    fn centers_a_wide_image_in_an_odd_crop() {
        for filter in [Filter::Sharp, Filter::Smooth] {
            let bytes = bake(&[255; 12], 3, 1, 3, 8, Tint::Original, filter);
            for (p, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
                let on = p / 8 == 3 && (2..5).contains(&(p % 8));
                assert_eq!(pixel[3], if on { 255 } else { 0 });
            }
        }
    }

    #[test]
    fn sample_stays_centered_at_non_integer_scales() {
        let (src, w, h) = example();
        assert_eq!(bake(&src, w, h, 64, 64, Tint::Original, Filter::Sharp), src);
        for region in [32, 38, 46, 64, 92] {
            let out = bake(
                &src,
                w,
                h,
                region,
                128,
                Tint::Ink([0, 255, 0]),
                Filter::Sharp,
            );
            for (p, pixel) in out.as_chunks::<4>().0.iter().enumerate() {
                let mirror = 4 * (128 * 128 - p - 1);
                assert_eq!(pixel, &out[mirror..mirror + 4]);
            }
            assert_eq!(out[(63 * 128 + 63) * 4 + 1], 255);
        }
    }
}
