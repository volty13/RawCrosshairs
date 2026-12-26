//! Straight RGBA8 in and out. Interpolation uses alpha-weighted RGB.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Original,
    /// Scale by the original pixel value, retaining shading and dark outlines.
    Ink([u8; 3]),
    /// Use the image as an alpha mask, recoloring outlines as well.
    Solid([u8; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Sharp,
    Smooth,
    Crisp,
}

impl Filter {
    pub const UI: [Self; 3] = [Self::Crisp, Self::Smooth, Self::Sharp];
    pub fn tab(self) -> usize {
        Self::UI.iter().position(|&f| f == self).unwrap()
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Sharp => "p",
            Self::Smooth => "s",
            Self::Crisp => "c",
        }
    }
    pub fn for_source(bytes: &[u8], pixels: &[u8], width: u32, height: u32) -> Self {
        let point = bytes.starts_with(b"VTF\0") && bytes.get(20).is_some_and(|b| b & 1 != 0);
        if point || straight_cross(pixels, width as usize, height as usize) {
            Self::Sharp
        } else {
            Self::Crisp
        }
    }
}

// Choose from the decoded sprite, including its outline. Check the complete
// silhouette against four rectangular arms and an optional central mark.
fn straight_cross(pixels: &[u8], w: usize, h: usize) -> bool {
    if w < 3 || h < 3 || pixels.len() != 4 * w * h {
        return false;
    }
    let rgba = pixels.as_chunks::<4>().0;
    let Some(top) = rgba.iter().position(|p| p[3] != 0) else {
        return false;
    };
    let bottom = rgba.iter().rposition(|p| p[3] != 0).unwrap();
    let (y0, y1) = (top / w, bottom / w + 1);
    let (mut x0, mut x1) = (w, 0);
    for (i, p) in rgba[top..=bottom].iter().enumerate() {
        if p[3] == 0 {
            continue;
        }
        if p[3] != 255 {
            return false;
        }
        let x = (i + top) % w;
        x0 = x0.min(x);
        x1 = x1.max(x + 1);
    }
    // At the top edge only the vertical stroke is present. At the left
    // edge only the horizontal stroke is present. Ignore canvas padding.
    let visible = |x: usize, y: usize| rgba[y * w + x][3] != 0;
    let vx = top % w;
    let vw = (vx..x1).take_while(|&x| visible(x, y0)).count();
    let Some(hy) = (y0..y1).find(|&y| visible(x0, y)) else {
        return false;
    };
    let hh = (hy..y1).take_while(|&y| visible(x0, y)).count();
    if vw * 2 > x1 - x0
        || hh * 2 > y1 - y0
        || (vx - x0).abs_diff(x1 - vx - vw) > 1
        || (hy - y0).abs_diff(y1 - hy - hh) > 1
    {
        return false;
    }
    // Trace an arm inward until it stops. A subsequent run is a center
    // square. Mirror both intervals and verify every pixel, so a punched
    // center and four separated bars work without admitting stray holes.
    let profile = |start: usize, end: usize, filled: &dyn Fn(usize) -> bool| {
        let mid = (start + end).div_ceil(2);
        let Some(gap) = (start..mid).find(|&i| !filled(i)) else {
            return (0..0, 0..0);
        };
        let dot = (gap..mid)
            .find(|&i| filled(i))
            .map_or(0..0, |i| i..start + end - i);
        (gap..start + end - gap, dot)
    };
    let (gap_x, dot_x) = profile(x0, x1, &|x| visible(x, (y0 + y1) / 2));
    let (gap_y, dot_y) = profile(y0, y1, &|y| visible((x0 + x1) / 2, y));
    if gap_x.is_empty() != gap_y.is_empty() || dot_x.len() > vw || dot_y.len() > hh {
        return false;
    }
    (y0..y1).all(|y| {
        (x0..x1).all(|x| {
            let vertical = (vx..vx + vw).contains(&x) && !gap_y.contains(&y);
            let horizontal = (hy..hy + hh).contains(&y) && !gap_x.contains(&x);
            let dot = dot_x.contains(&x) && dot_y.contains(&y);
            visible(x, y) == (vertical || horizontal || dot)
        })
    })
}

/// Automatic selection only. An explicit Pixel choice always remains nearest
/// neighbor. When shrinking a sprite, switch to area coverage if nearest would
/// erase an entire run of ink, outline, or interior transparency.
pub fn recommended(
    preferred: Filter,
    pixels: &[u8],
    width: u32,
    height: u32,
    region: u32,
) -> Filter {
    let longest = width.max(height);
    if preferred != Filter::Sharp || region >= longest || region == 0 {
        return preferred;
    }
    let src = pixels.as_chunks::<4>().0;
    let (w, h) = (width as usize, height as usize);
    if src.len() != w * h || w == 0 || h == 0 {
        return preferred;
    }
    let loses_detail = |len: u32, lines: usize, stride: usize, pitch: usize| {
        let mut hit = vec![false; len as usize];
        let mid = len as f64 / 2.0;
        let step = longest as f64 / region as f64;
        for i in 0..region {
            let at = i as f64 - region as f64 / 2.0;
            if let Some(p) = nearest(mid, mid + (at + 0.5) * step) {
                hit[p] = true;
            }
        }
        (0..lines).any(|line| {
            let mut last = 0;
            let mut kept = true; // ignore leading transparent padding
            for (i, &sampled) in hit.iter().enumerate() {
                let [r, g, b, a] = src[line * pitch + i * stride];
                let band = if a == 0 {
                    0
                } else if r.max(g).max(b) < 128 {
                    1
                } else {
                    2
                };
                if last != band {
                    if !kept {
                        return true;
                    }
                    last = band;
                    kept = false;
                }
                kept |= sampled;
            }
            last != 0 && !kept
        })
    };
    if loses_detail(width, h, 1, w) || loses_detail(height, w, w, 1) {
        Filter::Crisp
    } else {
        preferred
    }
}

// Use the very same tie-break in the recommendation and the final bake.
fn nearest(mid: f64, center: f64) -> Option<usize> {
    if !(0.0..=2.0 * mid).contains(&center) {
        return None;
    }
    // Resolve exact ties toward the middle to keep matched arms symmetric.
    Some(if center > mid {
        center.ceil() as usize - 1
    } else {
        center.floor() as usize
    })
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
            if let Some(p) = nearest(mid, center) {
                taps.push((p, 1.0));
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
            if filter == Filter::Crisp && frac > 0.0 {
                // Catmull-Rom reconstruction at pixel centers. Clamp the
                // result to the central footprint below to prevent ringing.
                let t = frac;
                let u = 1.0 - t;
                for (idx, weight) in [
                    (p.saturating_sub(1), -0.5 * t * u * u),
                    (p, u * (1.0 + t - 1.5 * t * t)),
                    (p + 1, t * (1.0 + u - 1.5 * u * u)),
                    ((p + 2).min(len as usize - 1), -0.5 * t * t * u),
                ] {
                    taps.push((idx, weight * coverage));
                }
            } else {
                taps.push((p, (1.0 - frac) * coverage));
                if frac > 0.0 {
                    taps.push((p + 1, frac * coverage));
                }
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
    let mut dst = sample(src, width, height, region, size, None, filter);
    paint(&mut dst, size, region, tint, filter);
    dst
}

/// Repaint an already sampled texture. Neither the fitted curves nor the
/// opacity mask depend on the color. Always start with original RGB values.
pub fn paint(dst: &mut [u8], size: u32, region: u32, tint: Tint, filter: Filter) {
    let (color, fill) = match tint {
        Tint::Original => return,
        Tint::Ink(rgb) => (rgb, false),
        Tint::Solid(rgb) => (rgb, true),
    };
    let stride = size as usize;
    let base = ((size - region) / 2) as usize;
    for y in base..base + region as usize {
        let start = 4 * (y * stride + base);
        for [r, g, b, a] in dst[start..start + 4 * region as usize]
            .as_chunks_mut::<4>()
            .0
        {
            if *a == 0 {
                continue;
            }
            let value = if fill { 255 } else { (*r).max(*g).max(*b) };
            [*r, *g, *b] =
                color.map(|channel| ((u16::from(channel) * u16::from(value) + 127) / 255) as u8);
        }
    }
    // Transparent neighbors only carry RGB to protect smooth sampling.
    if filter == Filter::Smooth {
        extend_edges(dst, stride, base, region as usize);
    }
}

// Only the compatibility check on pre-0.3.1 files supplies legacy_ink.
// The old editor rounded after applying tint instead of before.
pub(super) fn sample(
    src: &[u8],
    width: u32,
    height: u32,
    region: u32,
    size: u32,
    legacy_ink: Option<[u8; 3]>,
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
    let cubic = filter == Filter::Crisp && region > longest;
    let arcs = if cubic && width == height {
        crate::arcs::fit(src, width)
    } else {
        None
    };
    for (y, rows) in ys.iter().enumerate() {
        if rows.is_empty() {
            continue;
        }
        for (x, cols) in xs.iter().enumerate() {
            let mut rgb = [0.0; 3];
            let mut alpha = 0.0;
            let mut min_a: f64 = 255.0;
            let mut max_a: f64 = 0.0;
            let mut lo = [255.0f64; 3];
            let mut hi = [0.0f64; 3];
            for &(row, wy) in rows {
                for &(col, wx) in cols {
                    let index = 4 * (row * width as usize + col);
                    if cubic && wx > 0.0 && wy > 0.0 {
                        let opacity = src[index + 3] as f64;
                        min_a = min_a.min(opacity);
                        max_a = max_a.max(opacity);
                        if opacity > 0.0 {
                            for c in 0..3 {
                                lo[c] = lo[c].min(src[index + c] as f64);
                                hi[c] = hi[c].max(src[index + c] as f64);
                            }
                        }
                    }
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
            if cubic {
                if max_a == 0.0 {
                    continue;
                }
                for c in 0..3 {
                    rgb[c] = (rgb[c] / alpha).clamp(lo[c], hi[c]) * alpha;
                }
            }
            let color = match legacy_ink {
                None => rgb.map(|v| (v / alpha).round() as u8),
                Some(ink) => {
                    let lum =
                        (54.0 * rgb[0] + 183.0 * rgb[1] + 19.0 * rgb[2]) / (256.0 * 255.0 * alpha);
                    ink.map(|v| (lum * v as f64).round() as u8)
                }
            };
            let index = 4 * ((base + y) * stride + base + x);
            dst[index..index + 3].copy_from_slice(&color);
            if cubic && width == height {
                alpha = alpha.clamp(min_a, max_a);
            }
            dst[index + 3] = alpha.round() as u8;
        }
    }
    if let Some(arcs) = arcs {
        arcs.render(&mut dst, size, region, legacy_ink);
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
#[cfg(test)]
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
    fn crisp_preserves_native_pixels_and_rejects_transparent_color_bleed() {
        let src = [0, 255, 0, 255, 255, 0, 0, 0, 0, 255, 0, 255, 255, 0, 0, 0];
        let big = bake(&src, 2, 2, 9, 9, Tint::Original, Filter::Crisp);
        let pixels = big.as_chunks::<4>().0;
        assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 255));
        assert!(pixels.iter().all(|p| p[3] == 0 || p[..3] == [0, 255, 0]));
        let (source, w, h) = example();
        assert_eq!(
            bake(&source, w, h, w, w, Tint::Original, Filter::Crisp),
            source
        );
    }

    #[test]
    fn choose_filter_from_vtf_header() {
        for (point, filter) in [(true, Filter::Sharp), (false, Filter::Crisp)] {
            let bytes = crate::vtf::encode(16, &[255; 16 * 16 * 4], point).unwrap();
            assert_eq!(
                Filter::for_source(&bytes, &[255; 16 * 16 * 4], 16, 16),
                filter
            );
        }
    }

    #[test]
    fn straight_crosses_open_in_pixel_and_keep_thin_arms_at_scale_46() {
        for (wide, tall, outline, expected_pixels) in [
            (14usize, 14usize, 0usize, 76),
            (22, 12, 0, 96),
            (14, 14, 1, 76),
        ] {
            let mut src = vec![0; 64 * 64 * 4];
            for y in 0..64usize {
                for x in 0..64usize {
                    let dx = x.max(63 - x) - 32;
                    let dy = y.max(63 - y) - 32;
                    let cross = |pad| {
                        (dx < wide / 2 + pad && dy < 1 + pad)
                            || (dy < tall / 2 + pad && dx < 1 + pad)
                    };
                    if cross(outline) {
                        let col = if cross(0) { 255 } else { 0 };
                        let i = 4 * (64 * y + x);
                        src[i..i + 4].copy_from_slice(&[col, col, col, 255]);
                    }
                }
            }
            let filter = Filter::for_source(&[], &src, 64, 64);
            assert_eq!(filter, Filter::Sharp);
            let out = bake(&src, 64, 64, 92, 92, Tint::Original, filter);
            assert_eq!(
                out.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[0] == 255)
                    .count(),
                expected_pixels
            );
            // An off-center hole or a soft edge is not a hard, regular plus.
            for alpha in [0, 127] {
                src[4 * (64 * 31 + 31) + 3] = alpha;
                assert_eq!(Filter::for_source(&[], &src, 64, 64), Filter::Crisp);
            }
        }
    }

    #[test]
    fn interrupted_crosses_keep_gaps_and_optional_dot() {
        let (split, w, h) = example();
        assert_eq!(Filter::for_source(&[], &split, w, h), Filter::Sharp);
        for (reach, gap) in [(7usize, 1usize), (11, 3)] {
            let mut src = vec![0; 64 * 64 * 4];
            for y in 0..64usize {
                for x in 0..64usize {
                    let dx = x.max(63 - x) - 32;
                    let dy = y.max(63 - y) - 32;
                    let far = dx.max(dy);
                    let near = dx.min(dy);
                    if near < 2 && (gap..reach).contains(&far) {
                        let ink = if near == 0 && far > gap && far + 1 < reach {
                            255
                        } else {
                            0
                        };
                        let idx = 4 * (64 * y + x);
                        src[idx..idx + 4].copy_from_slice(&[ink, ink, ink, 255]);
                    }
                }
            }
            let pref = Filter::for_source(&[], &src, 64, 64);
            assert_eq!(pref, Filter::Sharp);
            let chosen = recommended(pref, &src, 64, 64, 92);
            assert_eq!(chosen, Filter::Sharp);
            let out = bake(&src, 64, 64, 92, 92, Tint::Original, chosen);
            assert_eq!(out[4 * (46 * 92 + 46) + 3], 0);
            assert!(out
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| matches!(p[3], 0 | 255)));
            // A missing corner is not a regular interrupted cross.
            src[4 * ((32 - reach) * 64 + 30) + 3] = 0;
            assert_eq!(Filter::for_source(&[], &src, 64, 64), Filter::Crisp);
        }
    }

    #[test]
    fn automatic_downscale_rescues_thin_arms_without_changing_explicit_pixel() {
        let mut src = vec![0; 64 * 64 * 4];
        for y in 25..39 {
            for x in 25..39 {
                if (31..=32).contains(&x) || (31..=32).contains(&y) {
                    let idx = 4 * (64 * y + x);
                    src[idx..idx + 4].fill(255);
                }
            }
        }
        let pref = Filter::for_source(&[], &src, 64, 64);
        assert_eq!(recommended(pref, &src, 64, 64, 32), Filter::Sharp);
        let fallback = recommended(pref, &src, 64, 64, 28);
        assert_eq!(fallback, Filter::Crisp);
        let visible = |filter| {
            bake(&src, 64, 64, 28, 28, Tint::Original, filter)
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] > 0)
                .count()
        };
        assert_eq!(visible(Filter::Sharp), 0);
        assert_eq!(visible(fallback), 28);
        assert_eq!(
            recommended(Filter::Smooth, &src, 64, 64, 28),
            Filter::Smooth
        );
    }

    #[test]
    fn downsizing_preserves_thin_internal_strokes_and_transparent_gaps() {
        for (outer, middle) in [([0, 0, 0, 255], [255; 4]), ([255; 4], [0; 4])] {
            for vertical in [true, false] {
                let mut src = Vec::new();
                for y in 0..8 {
                    for x in 0..8 {
                        src.extend_from_slice(if (if vertical { x } else { y }) == 2 {
                            &middle
                        } else {
                            &outer
                        });
                    }
                }
                // At half size, nearest chooses 1, 3, 4 and 6.
                assert_eq!(recommended(Filter::Sharp, &src, 8, 8, 4), Filter::Crisp);
            }
        }
    }

    #[test]
    fn centers_a_wide_image_in_an_odd_crop() {
        for filter in Filter::UI {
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
