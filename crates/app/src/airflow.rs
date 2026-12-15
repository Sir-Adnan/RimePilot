//! Two parametric ribbons. Integrate thin strands over the pixel footprint
//! instead of snapping their edges to a tessellated path. The Slint binding
//! only requests a new image while phase, size or palette is changing.
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};
use std::f32::consts::TAU;

fn edges(x: f32, phase: f32) -> [(f32, f32); 2] {
    let (shift, lift) = phase.sin_cos();
    let back = TAU * (x * 1.42 + 0.077 * shift);
    let front = TAU * (x * 0.97 - 0.09 * shift);
    [
        (0.46 + 0.31 * (back + 0.36).sin(), 0.67 + 0.33 * (back - 0.88).sin() + 0.05 * lift),
        (0.48 + 0.40 * (front - 0.52).sin(), 0.55 + 0.40 * (front + 0.42).sin() - 0.045 * lift),
    ]
}

// Smooth, finite support. Below one pixel of separation the ribbons merge
// into a translucent surface instead of producing moving moiré patterns.
fn weight(distance: f32) -> f32 {
    let t = (1.0 - distance.abs()).max(0.0);
    t * t * (3.0 - 2.0 * t)
}

// Accumulate coverage in a contiguous column. A strand only touches a
// handful of pixels. Defer color conversion until all overlaps are known.
const HEIGHT: usize = 864;
fn strand(column: &mut [f32], y: f32, radius: f32, energy: f32) {
    let lo = ((y - radius + 1.) as usize).min(column.len());
    let hi = ((y + radius + 1.) as usize).min(column.len());
    let inv = radius.recip();
    for (j, p) in column[lo..hi].iter_mut().enumerate() {
        let amount = weight(((j + lo) as f32 - y) * inv) * energy;
        *p += (1. - *p) * amount;
    }
}

fn draw(width: usize, height: usize, phase: f32, color: Color) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut buffer = SharedPixelBuffer::new(width as u32, height as u32);
    let pixels: &mut [Rgba8Pixel] = buffer.make_mut_slice();
    let tint = [color.red(), color.green(), color.blue()].map(f32::from);
    let scale = (height as f32 / 205.).clamp(0.85, 2.4);
    let mut coverage = [0f32; HEIGHT];
    for x in 0..width {
        let u = (x as f32 + 0.5) / width as f32;
        let light = weight((u - 0.76) / 0.27);
        let shade = weight((u - 0.49) / 0.48);
        for (index, (a, b)) in edges(u, phase).into_iter().enumerate() {
            let front = index == 1;
            let count = if front { 24 } else { 28 };
            let strength = if front { (0.38 + 0.49 * light + 0.23 * shade).min(1.0) } else { 0.12 + 0.49 * shade };
            let delta = (b - a) * height as f32 / count as f32;
            let opacity = strength * (delta.abs() / scale).clamp(0.15, 1.);
            let white = if front { 0.13 + light * 0.43 } else { 0.04 };
            let rgb = tint.map(|v| (v + (255. - v) * white + 0.5) as u32);
            let first = a * height as f32 - 0.5;
            let last = b * height as f32 - 0.5;
            let lo = ((first.min(last) - 7. * scale) as usize).min(height);
            let hi = ((first.max(last) + 7. * scale + 1.) as usize).min(height);
            let column = &mut coverage[lo..hi];
            column.fill(0.);
            for i in 0..=count {
                let y = first - lo as f32 + i as f32 * delta;
                let rim = i == 0 || i == count;
                if rim {
                    strand(column, y, 7. * scale, 0.12 * strength);
                }
                let radius = if rim { 1.15 + 0.67 * scale } else { 0.96 + 0.46 * scale };
                let energy = if rim { strength } else { opacity * 0.58 };
                strand(column, y, radius, energy);
            }
            for (i, &amount) in column.iter().enumerate() {
                if amount <= 0. {
                    continue;
                }
                let p = &mut pixels[(lo + i) * width + x];
                // Fixed-point source-over, using the same rounding for all channels.
                let alpha = (amount * 256. + 0.5) as u32;
                let keep = 256 - alpha;
                let blend = |src: u32, dst: u8| ((src * alpha + u32::from(dst) * keep + 128) >> 8) as u8;
                p.r = blend(rgb[0], p.r);
                p.g = blend(rgb[1], p.g);
                p.b = blend(rgb[2], p.b);
                p.a = blend(255, p.a);
            }
        }
    }
    buffer
}

pub fn ribbon(w: i32, h: i32, phase: f32, color: Color) -> Image {
    Image::from_rgba8_premultiplied(draw(
        w.clamp(1, 3072) as usize,
        h.clamp(1, HEIGHT as i32) as usize,
        phase.to_radians(),
        color,
    ))
}

#[test]
fn ribbons_are_antialiased_bounded_and_change_with_phase() {
    let color = Color::from_rgb_u8(251, 170, 50);
    let image = draw(840, 205, 0.4, color);
    assert_ne!(image.as_bytes(), draw(840, 205, 1.9, color).as_bytes());
    assert!(image.as_slice().iter().all(|p| p.r.max(p.b).max(p.g) <= p.a));
    assert!(image.as_slice().iter().filter(|p| (10..100).contains(&p.a)).count() > 9000);
    assert_eq!(draw(1, 1, 1., color).as_slice().len(), 1);
}
