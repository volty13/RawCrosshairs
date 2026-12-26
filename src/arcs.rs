//! Reconstruct matched pairs of outlined circular brackets. Only use the
//! fit when both the silhouette and ink reproduce the source coverage.
//! Other artwork (including a separate center dot) uses the normal sampler.
use crate::raster::Tint;
use std::f64::consts::PI;

pub struct Arcs {
    size: f64,
    gap: f64,
    end: (f64, f64),
    radius: f64,
    outer: f64,
    ink: f64,
}

pub fn fit(src: &[u8], side: u32) -> Option<Arcs> {
    if !(32..=256).contains(&side)
        || !side.is_multiple_of(2)
        || src.len() != (4 * side * side) as usize
    {
        return None;
    }
    let mid = side as usize / 2;
    let pixel = |x: usize, y: usize| {
        let i = 4 * (y * side as usize + x);
        &src[i..i + 4]
    };
    let q = |x: usize, y: usize| pixel(mid + x, mid + y);
    // Locate a transparent vertical band separating the center and arms.
    let occupied = |x: usize| (0..mid).any(|y| q(x, y)[3] != 0);
    let right = (0..mid).rev().find(|&x| occupied(x))?;
    let left = (0..=right).rev().take_while(|&x| occupied(x)).last()?;
    if left < 5 || right - left < 3 || (left - 4..left).any(occupied) {
        return None;
    }
    let mut alpha = 0.;
    let mut ink = 0.;
    let (mut h, mut endpoint) = (0, 0.);
    for y in 0..mid {
        let mut row = 0.;
        let mut moment = 0.;
        for x in left - 2..mid {
            let p = q(x, y);
            // Some encoders bleed RGB into fully transparent pixels. Those
            // values do not change the shape or its visible symmetry.
            let matches = |other: &[u8]| other[3] == p[3] && (p[3] == 0 || other[..3] == p[..3]);
            if !matches(pixel(mid - 1 - x, mid + y))
                || !matches(pixel(mid + x, mid - 1 - y))
                || !matches(pixel(mid - 1 - x, mid - 1 - y))
            {
                return None;
            }
            if p[3] == 0 {
                continue;
            }
            if p[0].abs_diff(p[1]) > 6 || p[0].abs_diff(p[2]) > 6 {
                return None;
            }
            let a = p[3] as f64 / 255.;
            row += a;
            moment += (x as f64 + 0.5) * a;
            ink += a * p[1] as f64 / 255.;
        }
        if row > 0. {
            if h != y {
                return None;
            }
            h += 1;
            endpoint = moment / row;
            alpha += row;
        }
    }
    if h < 5 || !(0.3..0.94).contains(&(ink / alpha)) {
        return None;
    }
    // Round cap centers to the source pixel grid. Preserve the measured
    // area of each stroke: A = 2 r * arc_length + pi r^2 / 2 per quadrant.
    let x = endpoint.round();
    let y = (h as f64 - alpha / (2. * h as f64)).round();
    if y <= 0. || x <= 0. {
        return None;
    }
    let radius = x.hypot(y);
    let length = radius * y.atan2(x);
    let pen =
        |area: f64| 2. * area / (2. * length + (4. * length * length + 2. * PI * area).sqrt());
    let arcs = Arcs {
        size: side as f64,
        gap: left as f64 - 2.,
        end: (x, y),
        radius,
        outer: pen(alpha),
        ink: pen(ink),
    };
    if radius + arcs.outer >= mid as f64 || x - arcs.outer < arcs.gap {
        return None;
    }
    let mut error = 0.;
    for j in 0..mid {
        for i in left - 2..mid {
            let p = q(i, j);
            let a = p[3] as f64 / 255.;
            let (cover, fill) = arcs.coverage(i as f64 + 0.5, j as f64 + 0.5, 1.);
            error += (a - cover).powi(2) + (a * p[1] as f64 / 255. - fill).powi(2);
        }
    }
    (error < 0.025 * (ink + alpha)).then_some(arcs)
}

impl Arcs {
    fn distance(&self, x: f64, y: f64) -> f64 {
        let (u, v) = self.end;
        if y * u > x * v {
            ((x - u).powi(2) + (y - v).powi(2)).sqrt()
        } else {
            ((x * x + y * y).sqrt() - self.radius).abs()
        }
    }
    fn coverage(&self, x: f64, y: f64, step: f64) -> (f64, f64) {
        let d = self.distance(x, y);
        let bound = std::f64::consts::FRAC_1_SQRT_2 * step;
        if d > self.outer + bound {
            return (0., 0.);
        }
        if d < self.ink - bound {
            return (1., 1.);
        }
        let (mut outer, mut ink) = (0, 0);
        for j in 0..8 {
            for i in 0..8 {
                let r = self.distance(
                    (x + (i as f64 - 3.5) * step / 8.).abs(),
                    (y + (j as f64 - 3.5) * step / 8.).abs(),
                );
                outer += i32::from(r <= self.outer);
                ink += i32::from(r <= self.ink);
            }
        }
        (outer as f64 / 64., ink as f64 / 64.)
    }
    pub fn render(&self, dst: &mut [u8], size: u32, region: u32, tint: Tint) {
        let step = self.size / region as f64;
        let start = (size - region) / 2;
        let offset = |i: u32| (i as f64 + 0.5 - region as f64 * 0.5).abs() * step;
        for y in 0..region {
            for x in 0..region {
                if offset(x) < self.gap {
                    continue;
                }
                let (outer, ink) = self.coverage(offset(x), offset(y), step);
                let i = 4 * ((start + y) * size + start + x) as usize;
                let p = &mut dst[i..i + 4];
                if outer == 0. {
                    p.fill(0);
                    continue;
                }
                let color = match tint {
                    Tint::Solid(rgb) => rgb,
                    Tint::Ink(rgb) => rgb.map(|c| (c as f64 * ink / outer).round() as u8),
                    Tint::Original => [(255. * ink / outer).round() as u8; 3],
                };
                p[..3].copy_from_slice(&color);
                p[3] = (255. * outer).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::{bake, Filter};

    #[test]
    fn fit_symmetric_brackets_only_and_preserve_the_center_mark() {
        let model = Arcs {
            size: 64.,
            gap: 6.,
            end: (11., 8.),
            radius: 11f64.hypot(8.),
            outer: 1.67,
            ink: 1.16,
        };
        let mut src = vec![0; 64 * 64 * 4];
        model.render(&mut src, 64, 64, Tint::Original);
        for y in 31..33 {
            for x in 31..33 {
                let i = 4 * (y * 64 + x);
                src[i..i + 4].copy_from_slice(&[171, 171, 171, 173]);
            }
        }
        assert!(fit(&src, 64).is_some());
        assert_eq!(
            bake(&src, 64, 64, 64, 64, Tint::Original, Filter::Crisp),
            src
        );
        for n in [76, 92, 93] {
            let out = bake(&src, 64, 64, n, n, Tint::Ink([0, 255, 0]), Filter::Crisp);
            let pixels = out.as_chunks::<4>().0;
            let n = n as usize;
            for (i, p) in pixels.iter().enumerate() {
                assert_eq!(*p, pixels[n * n - 1 - i]);
                assert_eq!((p[0], p[2]), (0, 0));
            }
            assert_eq!(pixels[(n / 2) * n + n / 2], [0, 171, 0, 173]);
            assert!(pixels.iter().any(|p| p[1] == 255 && p[3] == 255));
        }
        src[..3].copy_from_slice(&[42, 168, 201]);
        assert!(fit(&src, 64).is_some());
        src[3] = 255;
        assert!(fit(&src, 64).is_none());
    }
}
