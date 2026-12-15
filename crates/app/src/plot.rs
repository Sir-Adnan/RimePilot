//! Rasterize the sample stroke at physical resolution. The Slint binding
//! depends on the settled plot size, never the moving reveal clip or pointer.
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer, SharedString};
use svgtypes::{SimplePathSegment as Segment, SimplifyingPathParser};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Stroke, Transform};

fn path(commands: &str, sx: f32, sy: f32, pad: f32) -> Option<tiny_skia::Path> {
    let mut p = PathBuilder::new();
    let px = |x: f64| x as f32 * sx + pad;
    let py = |y: f64| y as f32 * sy + pad;
    for segment in SimplifyingPathParser::from(commands) {
        match segment.ok()? {
            Segment::MoveTo { x, y } => p.move_to(px(x), py(y)),
            Segment::LineTo { x, y } => p.line_to(px(x), py(y)),
            Segment::CurveTo { x1, y1, x2, y2, x, y } => p.cubic_to(px(x1), py(y1), px(x2), py(y2), px(x), py(y)),
            _ => return None,
        }
    }
    p.finish()
}

pub fn stroke(commands: SharedString, w: i32, h: i32, scale: f32, span: i32, maximum: i32, tone: Color) -> Image {
    if commands.is_empty() || w <= 0 || h <= 0 || span <= 0 || maximum <= 0 {
        return Image::default();
    }
    let scale = scale.clamp(0.5, 4.);
    let pad = 4. * scale;
    let w = w.min(4096);
    let h = h.min(1536);
    let Some(path) = path(&commands, w as f32 / span as f32, h as f32 / maximum as f32, pad) else {
        return Image::default();
    };
    let w = (w as f32 + 2. * pad).round() as u32;
    let h = (h as f32 + 2. * pad).round() as u32;
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let mut target = PixmapMut::from_bytes(pixels.make_mut_bytes(), w, h).expect("RGBA buffer dimensions");
    let mut paint = Paint::default();
    for (width, alpha) in [(5.0, 18), (2.1, 255)] {
        paint.set_color_rgba8(tone.red(), tone.green(), tone.blue(), alpha);
        let style =
            Stroke { width: width * scale, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        target.stroke_path(&path, &paint, &style, Transform::identity(), None);
    }
    Image::from_rgba8_premultiplied(pixels)
}

#[test]
fn separate_runs_stay_disconnected_and_have_partial_coverage() {
    let img = stroke(
        "M0 50 H200 M800 50 C880 50 920 60 1000 60".into(),
        200,
        100,
        1.25,
        1000,
        100,
        Color::from_rgb_u8(255, 120, 20),
    );
    let px = img.to_rgba8_premultiplied().unwrap();
    assert_eq!((px.width(), px.height()), (210, 110));
    assert!(px.as_slice().as_chunks::<210>().0.iter().all(|row| row[105].a == 0));
    assert!(px.as_slice().iter().any(|p| p.a > 30 && p.a < 245));
    assert!(path("bad", 1., 1., 0.).is_none());
}
