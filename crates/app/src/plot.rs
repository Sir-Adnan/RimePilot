//! Rasterize the sample stroke at physical resolution. The Slint binding
//! depends on the settled plot size, never the moving reveal clip or pointer.
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer, SharedString};
use svgtypes::{SimplePathSegment as Segment, SimplifyingPathParser};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, PixmapMut, Point, SpreadMode,
    Stroke, Transform,
};

fn path(commands: &str, sx: f32, sy: f32, pad: f32) -> Option<tiny_skia::Path> {
    let mut p = PathBuilder::new();
    let px = |x: f64| x as f32 * sx + pad;
    let py = |y: f64| y as f32 * sy + pad;
    for segment in SimplifyingPathParser::from(commands) {
        match segment.ok()? {
            Segment::MoveTo { x, y } => p.move_to(px(x), py(y)),
            Segment::LineTo { x, y } => p.line_to(px(x), py(y)),
            Segment::CurveTo { x1, y1, x2, y2, x, y } => p.cubic_to(px(x1), py(y1), px(x2), py(y2), px(x), py(y)),
            Segment::ClosePath => p.close(),
            _ => return None,
        }
    }
    p.finish()
}

pub fn stroke(
    (commands, area): (SharedString, SharedString),
    w: i32,
    h: i32,
    scale: f32,
    span: i32,
    maximum: i32,
    tone: Color,
) -> Image {
    if commands.is_empty() || w <= 0 || h <= 0 || span <= 0 || maximum <= 0 {
        return Image::default();
    }
    let scale = scale.clamp(0.5, 4.);
    let pad = 4. * scale;
    let w = w.min(4096);
    let h = h.min(1536);
    let (sx, sy) = (w as f32 / span as f32, h as f32 / maximum as f32);
    let Some(line) = path(&commands, sx, sy, pad) else {
        return Image::default();
    };
    let w = (w as f32 + 2. * pad).round() as u32;
    let h = (h as f32 + 2. * pad).round() as u32;
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let mut target = PixmapMut::from_bytes(pixels.make_mut_bytes(), w, h).expect("RGBA buffer dimensions");
    let mut paint = Paint::default();
    // History plots share one upload for stroke and fill. Parsing/tessellating
    // an area on every mouse move is expensive on high-refresh displays.
    if !area.is_empty() {
        if let Some(fill) = path(&area, sx, sy, pad) {
            let rgba = |a| tiny_skia::Color::from_rgba8(tone.red(), tone.green(), tone.blue(), a);
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(0., pad),
                Point::from_xy(0., h as f32 - pad),
                vec![
                    GradientStop::new(0., rgba(74)),
                    GradientStop::new(0.55, rgba(26)),
                    GradientStop::new(1., rgba(1)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = shader;
                target.fill_path(&fill, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
    for (width, alpha) in [(5.0, 18), (2.1, 255)] {
        paint.set_color_rgba8(tone.red(), tone.green(), tone.blue(), alpha);
        let style =
            Stroke { width: width * scale, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        target.stroke_path(&line, &paint, &style, Transform::identity(), None);
    }
    Image::from_rgba8_premultiplied(pixels)
}

#[test]
fn separate_runs_stay_disconnected_and_have_partial_coverage() {
    let img = stroke(
        (
            "M0 50 H200 M800 50 C880 50 920 60 1000 60".into(),
            "M0 100 L0 50 H200 L200 100 Z M800 100 L800 50 C880 50 920 60 1000 60 L1000 100 Z".into(),
        ),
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
    let sample = |row: usize| px.as_slice()[row * 210usize + 20].a;
    assert!(sample(70) > sample(95) && sample(95) > 0 && sample(30) == 0);
    assert!(path("bad", 1., 1., 0.).is_none());
}
