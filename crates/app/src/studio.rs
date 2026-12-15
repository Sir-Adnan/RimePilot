//! Local presentation only. No theme input reaches the hardware channel.
use crate::{session::flag, Dashboard, Deck, Look, Shelf, Studio};
use slint::{Color, ComponentHandle};
use std::io::{self, Read};

const ORDERS: [[i32; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

fn order(id: i32) -> [i32; 3] {
    ORDERS.get(id as usize).copied().unwrap_or(ORDERS[0])
}

fn position(id: i32, item: i32, hide: bool) -> i32 {
    order(id).into_iter().filter(|v| !hide || *v != 2).position(|v| v == item).unwrap_or_default() as i32
}

fn exchange(id: i32, a: i32, b: i32) -> i32 {
    let mut list = order(id);
    if (0..3).contains(&a) && (0..3).contains(&b) {
        list.swap(a as usize, b as usize);
    }
    ORDERS.iter().position(|v| v == &list).unwrap_or_default() as i32
}

fn luma(c: Color) -> f32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.red()) + 0.7152 * linear(c.green()) + 0.0722 * linear(c.blue())
}

// Keep user-provided hues, adjusting only as far as needed for text on the
// light or dark canvas. Store and export the original colors for reversibility.
fn readable(c: Color, light: bool) -> Color {
    for step in 0..=32 {
        let shift = |v: u8| ((v as u32 * (32 - step) + if light { 0 } else { 255 * step }) / 32) as u8;
        let candidate = Color::from_rgb_u8(shift(c.red()), shift(c.green()), shift(c.blue()));
        let y = luma(candidate);
        if (light && y <= 0.145) || (!light && y >= 0.39) {
            return candidate;
        }
    }
    unreachable!()
}

fn parse_color(hex: &str) -> Option<Color> {
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(Color::from_argb_encoded(0xff000000 | u32::from_str_radix(hex, 16).ok()?))
}
fn digit(s: &str, limit: i32) -> Option<i32> {
    let n = s.parse::<i32>().ok()?;
    (s.len() == 1 && (0..limit).contains(&n)).then_some(n)
}

fn parse(code: &str) -> Option<Look> {
    if code.len() > 48 {
        return None;
    }
    let parts: Vec<_> = code.trim().split('-').collect();
    let ["RP1", base, custom, a, b, face, compact] = parts[..] else { return None };
    Some(Look {
        base: digit(base, 7)?,
        custom: digit(custom, 2)? == 1,
        accent: parse_color(a)?,
        second: parse_color(b)?,
        face: digit(face, 4)?,
        compact: digit(compact, 2)? == 1,
        valid: true,
    })
}
fn code(v: &Look) -> String {
    format!(
        "RP1-{}-{}-{:06X}-{:06X}-{}-{}",
        v.base,
        v.custom as u8,
        v.accent.as_argb_encoded() & 0xffffff,
        v.second.as_argb_encoded() & 0xffffff,
        v.face,
        v.compact as u8
    )
}
fn encode(v: &Look, d: &Deck) -> String {
    format!("{}\n{}{}{}{}", code(v), d.order, d.flip as u8, d.hide as u8, d.history as u8)
}
fn decode(s: &str) -> Option<(Look, Deck)> {
    let (a, b) = s.split_once('\n')?;
    let [id @ b'0'..=b'5', f @ b'0'..=b'1', h @ b'0'..=b'1', t @ b'0'..=b'1'] = *b.as_bytes() else { return None };
    Some((parse(a)?, Deck { order: i32::from(id - b'0'), flip: f == b'1', hide: h == b'1', history: t == b'1' }))
}

fn path() -> Option<std::path::PathBuf> {
    rimepilot_hardware::settings::path().map(|p| p.with_file_name("slint-studio-v1.txt"))
}
fn persistent() -> bool {
    flag("--managed") && !flag("--benchmark")
}
fn pack(v: &Look, d: &Deck, shelf: &Shelf) -> String {
    let slot = |v: &Look| if v.valid { code(v) } else { "-".to_owned() };
    format!(
        "{}\n{}\n{}\n{}\n{}",
        encode(v, d),
        shelf.mica as u8,
        slot(&shelf.one),
        slot(&shelf.two),
        slot(&shelf.three)
    )
}

fn unpack(s: &str) -> Option<(Look, Deck, Shelf)> {
    let mut lines = s.split('\n');
    let (look, deck) = decode(&format!("{}\n{}", lines.next()?, lines.next()?))?;
    let Some(mica) = lines.next() else {
        return Some((look, deck, Shelf::default()));
    };
    let slot = |s: &str| if s == "-" { Some(Look::default()) } else { parse(s) };
    let shelf = Shelf {
        mica: digit(mica, 2)? == 1,
        one: slot(lines.next()?)?,
        two: slot(lines.next()?)?,
        three: slot(lines.next()?)?,
    };
    lines.next().is_none().then_some((look, deck, shelf))
}

fn load() -> Option<(Look, Deck, Shelf)> {
    let mut s = String::new();
    std::fs::File::open(path()?).ok()?.take(256).read_to_string(&mut s).ok()?;
    unpack(&s)
}
fn store(v: &Look, d: &Deck, shelf: &Shelf) -> io::Result<()> {
    let text = pack(v, d, shelf);
    if !v.valid || unpack(&text).is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if !persistent() {
        return Ok(());
    }
    let path = path().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

pub fn preset(ui: &Dashboard, base: i32) {
    let st = ui.global::<Studio>();
    let look = Look { base, custom: false, ..st.get_look() };
    if store(&look, &st.get_deck(), &st.get_saved()).is_err() {
        st.invoke_open(2);
        st.set_draft(look);
        st.set_failed(true);
        return;
    }
    st.set_look(look);
    ui.set_theme(base);
    crate::publish(ui);
}

pub fn attach(ui: &Dashboard) {
    let st = ui.global::<Studio>();
    st.on_parse(|s| parse(&s).unwrap_or_default());
    st.on_code(|v| code(&v).into());
    st.on_readable(readable);
    st.on_position(position);
    st.on_item(|id, i| order(id).get(i as usize).copied().unwrap_or_default());
    st.on_exchange(exchange);
    let base = ui.get_theme();
    let (mut look, deck, shelf) = if persistent() { load() } else { None }.unwrap_or_else(|| {
        (
            Look {
                base,
                face: 3,
                accent: Color::from_rgb_u8(135, 104, 235),
                second: Color::from_rgb_u8(236, 113, 161),
                valid: true,
                ..Default::default()
            },
            Deck::default(),
            Shelf::default(),
        )
    });
    if look.base != base {
        look.base = base;
        look.custom = false;
    }
    st.set_look(look);
    st.set_deck(deck.clone());
    st.set_saved(shelf);
    let weak = ui.as_weak();
    ui.on_material_changed(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.window().is_visible()) {
            crate::backdrop::refresh(&ui);
        }
    });
    ui.set_expanded(deck.history);
    ui.set_thermal(deck.history);
    let weak = ui.as_weak();
    st.on_save(move || {
        let Some(ui) = weak.upgrade() else { return };
        let st = ui.global::<Studio>();
        let v = st.get_draft();
        let d = st.get_layout();
        let shelf = st.get_collection();
        if store(&v, &d, &shelf).is_err() {
            st.set_failed(true);
            return;
        }
        let change = d.history != st.get_deck().history;
        ui.set_theme(v.base);
        st.set_look(v);
        st.set_deck(d.clone());
        st.set_saved(shelf);
        st.set_sheet(0);
        ui.set_confirmations(ui.get_confirmations().wrapping_add(1));
        if change {
            ui.set_expanded(d.history);
            ui.set_thermal(d.history);
        }
        crate::publish(&ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelf_is_local_and_supports_old_layouts() {
        let old = "RP1-6-0-8768EB-EC71A1-3-0\n4100";
        let (look, deck, mut shelf) = unpack(old).unwrap();
        assert_eq!(shelf, Shelf::default());
        shelf.mica = true;
        shelf.three = look.clone();
        let data = pack(&look, &deck, &shelf);
        assert!(parse(&data).is_none());
        assert_eq!(unpack(&data).unwrap(), (look, deck, shelf));
        assert!(unpack(&format!("{data}\n-")).is_none());
        assert!(unpack(&format!("{old}\n1\n-\n-\nbad")).is_none());
    }
    #[test]
    fn swaps_roundtrip_and_collapse_hidden_slots() {
        for id in 0..6 {
            for a in 0..3 {
                for b in 0..3 {
                    let next = exchange(id, a, b);
                    assert_eq!(exchange(next, a, b), id);
                    assert_eq!(order(next)[a as usize], order(id)[b as usize]);
                }
            }
            assert_eq!(position(id, 0, true) + position(id, 1, true), 1);
        }
    }
    #[test]
    fn strict_portable_theme_and_local_layout() {
        let sample = "RP1-6-1-FFFFFF-00EE89-2-1\n5110";
        let (v, d) = decode(sample).unwrap();
        assert_eq!(encode(&v, &d), sample);
        for bad in ["RP1-7-1-FFFFFF-00EE89-2-1", "RP1-6-2-FFFFFF-00EE89-2-1", "RP1-6-0-#FEFFF-00EE89-2-1", sample, ""] {
            assert!(parse(bad).is_none());
        }
        let gaming = "RP1-6-1-FFFFFF-00EE89-3-1";
        assert_eq!(code(&parse(gaming).unwrap()), gaming);
        assert!(parse(&gaming.replace("-3-", "-4-")).is_none());
        assert!(decode(&sample.replace("5110", "6110")).is_none());
    }
    #[test]
    fn accented_text_has_luminance_limits() {
        for v in 0..=255 {
            let c = Color::from_rgb_u8(v, 255 - v, v);
            let light = readable(c, true);
            let dark = readable(c, false);
            assert!(luma(light) <= 0.145 && luma(dark) >= 0.39);
            assert_eq!(readable(light, true), light);
        }
    }
}
