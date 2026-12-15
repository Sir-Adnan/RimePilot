//! A tiny click-through tool window. Only draw when data or placement changes.
use windows::{
    core::{w, Owned, Result, PWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
        Graphics::Gdi::*,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
};

pub fn focus() -> (HWND, u32) {
    let mut pid = 0;
    unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, Some(&mut pid));
        (window, pid)
    }
}
pub fn matches(pid: u32, game: &str) -> bool {
    let mut path = [0u16; 2048];
    let mut size = path.len() as u32;
    unsafe {
        let Ok(raw) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let process = Owned::new(raw);
        if QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size).is_err() {
            return false;
        }
    }
    String::from_utf16_lossy(&path[..size as usize]).rsplit('\\').next().is_some_and(|s| s.eq_ignore_ascii_case(game))
}

#[derive(PartialEq)]
struct Picture {
    position: POINT,
    size: SIZE,
    values: [String; 6],
}
pub struct Hud {
    hwnd: HWND,
    last: Option<Picture>,
}
impl Drop for Hud {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
impl Hud {
    pub fn new() -> Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("RimePilot HUD"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }?;
        Ok(Self { hwnd, last: None })
    }
    pub fn hide(&mut self) {
        if self.last.take().is_some() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
    pub fn show(&mut self, game: HWND, corner: i32, compact: bool, values: [String; 6]) -> Result<()> {
        let mut area = RECT::default();
        let mut position = POINT::default();
        unsafe {
            GetClientRect(game, &mut area)?;
            ClientToScreen(game, &mut position).ok()?;
            let dpi = GetDpiForWindow(game).clamp(96, 288) as i32;
            let unit = |x: i32| (dpi * x + 48) / 96;
            let size = SIZE { cx: unit(224), cy: unit(if compact { 56 } else { 96 }) };
            let margin = unit(14);
            if area.right < size.cx + 2 * margin || area.bottom < size.cy + 2 * margin || GetForegroundWindow() != game
            {
                self.hide();
                return Ok(());
            }
            position.x += if corner & 1 == 0 { margin } else { area.right - size.cx - margin };
            position.y += if corner & 2 == 0 { margin } else { area.bottom - size.cy - margin };
            let pic = Picture { position, size, values };
            if self.last.as_ref() == Some(&pic) {
                return Ok(());
            }
            self.paint(&pic, dpi, compact)?;
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE,
            )?;
            self.last = Some(pic);
        }
        Ok(())
    }

    fn paint(&self, pic: &Picture, dpi: i32, compact: bool) -> Result<()> {
        let unit = |x: i32| (dpi * x + 48) / 96;
        let size = pic.size;
        let position = pic.position;
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, size.cx, size.cy);
            let _ = ReleaseDC(None, screen);
            if dc.is_invalid() || bitmap.is_invalid() {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bitmap.into());
                return Err(windows::core::Error::from_thread());
            }
            let old = SelectObject(dc, bitmap.into());
            draw(dc, unit, compact, &pic.values);
            let blend = BLENDFUNCTION { SourceConstantAlpha: 239, ..Default::default() };
            let result = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&position),
                Some(&size),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            result?;
            if self.last.as_ref().is_none_or(|old| old.size != size) {
                let region = CreateRoundRectRgn(0, 0, size.cx + 1, size.cy + 1, unit(23), unit(23));
                if SetWindowRgn(self.hwnd, Some(region), true) == 0 {
                    let _ = DeleteObject(region.into());
                }
            }
        }
        Ok(())
    }
}
fn draw(dc: HDC, u: impl Fn(i32) -> i32, compact: bool, v: &[String; 6]) {
    let rect = |x, y, w, h| RECT { left: u(x), top: u(y), right: u(x + w), bottom: u(y + h) };
    let paint = |bounds: RECT, tone| unsafe {
        let brush = CreateSolidBrush(COLORREF(tone));
        FillRect(dc, &bounds, brush);
        let _ = DeleteObject(brush.into());
    };
    paint(rect(0, 0, 224, 96), 0x241914);
    paint(rect(0, 10, 3, 36), 0xf3dc84);
    paint(rect(111, 11, 1, 34), 0x584135);
    if !compact {
        paint(rect(12, 55, 200, 1), 0x584135);
    }
    unsafe {
        SetBkMode(dc, TRANSPARENT);
    }
    let text = |height, weight, items: &[(RECT, &str, u32)]| unsafe {
        let font = CreateFontW(
            -u(height),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        for &(mut bounds, label, tone) in items {
            SetTextColor(dc, COLORREF(tone));
            DrawTextW(
                dc,
                &mut label.encode_utf16().collect::<Vec<_>>(),
                &mut bounds,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    };
    text(22, 650, &[(rect(3, 3, 108, 30), &v[0], 0xf3dc84), (rect(113, 3, 108, 30), &v[1], 0xffc7d7)]);
    text(11, 600, &[(rect(3, 30, 108, 20), "FPS", 0xefe3d5), (rect(113, 30, 108, 20), "FRAME  ·  ms", 0xefe3d5)]);
    if !compact {
        let labels = ["CPU", "RAM", "CPU °C", "GPU °C"];
        let cells = |i: usize, y| rect(4 + 54 * i as i32, y, 54, 18);
        text(10, 500, &std::array::from_fn::<_, 4, _>(|i| (cells(i, 56), labels[i], 0xd4bbaa)));
        text(14, 600, &std::array::from_fn::<_, 4, _>(|i| (cells(i, 72), v[i + 2].as_str(), 0xfff9fa)));
    }
}

#[test]
#[ignore = "requires a Windows desktop"]
fn nonactivating_window_lifecycle() {
    let before = focus().0;
    let hud = Hud::new().unwrap();
    let style = unsafe { GetWindowLongW(hud.hwnd, GWL_EXSTYLE) } as u32;
    for flag in [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW] {
        assert_ne!(style & flag.0, 0);
    }
    for compact in [true, false] {
        let pic = Picture {
            position: POINT::default(),
            size: SIZE { cx: 280, cy: if compact { 70 } else { 120 } },
            values: ["120", "8.3", "30%", "60%", "77", "64"].map(str::to_string),
        };
        hud.paint(&pic, 120, compact).unwrap();
        assert!(!unsafe { IsWindowVisible(hud.hwnd) }.as_bool());
    }
    let raw = hud.hwnd;
    drop(hud);
    assert!(!unsafe { IsWindow(Some(raw)) }.as_bool());
    assert_eq!(before, focus().0);
}
