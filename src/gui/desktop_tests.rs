//! Opt-in integration check against Windows Explorer and a real WebView2 surface.
use super::*;
use windows::Win32::{
    System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
    UI::WindowsAndMessaging::{
        GetWindowRect, IsWindow, IsZoomed, PeekMessageW, SetWindowPos, PM_REMOVE, SWP_NOMOVE, SWP_NOZORDER,
    },
};

unsafe fn invoke_caption(a: &App, action: &str, kind: u32) {
    a.caption_action(action);
    let mut msg = MSG::default();
    assert!(PeekMessageW(&raw mut msg, Some(a.hwnd), kind, kind, PM_REMOVE).as_bool());
    DispatchMessageW(&raw const msg);
}

#[test]
#[ignore = "Requires an interactive desktop and briefly shows a read-only test window"]
fn desktop_lifecycle() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let icons = (make_icon(32), make_icon(16));
        let (hwnd, scale) = create_main_window(icons.0, icons.1, w!("RimePilot.WindowTest")).unwrap();
        let view = view::View::create(hwnd).unwrap();
        let prefs = json!({"rememberSize":false,"minimizeTray":true});
        let mut a = create_app((hwnd, scale), icons, Device::detect(), Access::Inspection, Some(view), prefs);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_mut(&mut *a) as isize);
        a.install_caption();
        let style = GetWindowLongPtrW(hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_STYLE);
        assert_eq!(style & isize::try_from(WS_CAPTION.0).unwrap(), 0);
        assert_ne!(style & isize::try_from(windows::Win32::UI::WindowsAndMessaging::WS_THICKFRAME.0).unwrap(), 0);
        a.add_tray();
        assert!(a.tray_state.ready);
        a.tray_state.hint_shown = true;
        assert!(!IsWindowVisible(hwnd).as_bool());
        send(hwnd, WM_APP_TRAY, 1, isize::try_from(WM_LBUTTONUP).unwrap());
        assert!(IsWindowVisible(hwnd).as_bool());
        a.enable();
        assert!(a.client.is_none());
        SetWindowPos(hwnd, None, 0, 0, 50, 50, SWP_NOZORDER | SWP_NOMOVE).unwrap();
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &raw mut rc).unwrap();
        assert!(rc.right - rc.left >= scale_px(400, scale));
        a.reset_window();
        invoke_caption(&a, "maximize", WM_SYSCOMMAND);
        assert!(IsZoomed(hwnd).as_bool());
        invoke_caption(&a, "maximize", WM_SYSCOMMAND);
        assert!(!IsZoomed(hwnd).as_bool());
        invoke_caption(&a, "maximize", WM_SYSCOMMAND);
        assert!(IsZoomed(hwnd).as_bool());
        a.mini(true);
        assert!(a.is_mini() && !IsZoomed(hwnd).as_bool());
        a.mini(false);
        assert!(IsZoomed(hwnd).as_bool());
        invoke_caption(&a, "close", WM_CLOSE);
        assert!(!IsWindowVisible(hwnd).as_bool());
        send(hwnd, WM_COMMAND, IDM_SHOW, 0);
        assert!(IsWindowVisible(hwnd).as_bool() && IsZoomed(hwnd).as_bool());
        invoke_caption(&a, "minimize", WM_SYSCOMMAND);
        assert!(!IsWindowVisible(hwnd).as_bool());
        send(hwnd, WM_APP_SHOW, 0, 0);
        a.prefs["minimizeTray"] = json!(false);
        send(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
        assert!(IsIconic(hwnd).as_bool() && IsWindowVisible(hwnd).as_bool());
        send(hwnd, WM_COMMAND, IDM_SHOW, 0);
        assert!(IsZoomed(hwnd).as_bool());
        assert!(a.client.is_none());
        a.prefs["closeTray"] = json!(false);
        send(hwnd, WM_CLOSE, 0, 0);
        assert!(!IsWindow(Some(hwnd)).as_bool());
        let _ = DeleteObject(a.font.into());
        let _ = DestroyIcon(a.icon);
        let _ = DestroyIcon(a.icon_small);
    }
}
