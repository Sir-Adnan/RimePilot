//! The resident host owns these shortcuts for the lifetime of a control session.
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_F6},
        WindowsAndMessaging::{GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT},
    },
};

pub(super) struct Hotkeys(pub u32);
impl Drop for Hotkeys {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

impl Hotkeys {
    pub fn register(post: impl Fn(u32, usize) -> bool + Send + 'static) -> Option<Self> {
        let (ready, rx) = std::sync::mpsc::sync_channel(0);
        std::thread::Builder::new()
            .name("profile-keys".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                let id = GetCurrentThreadId();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let mut count = 0;
                for i in 0..4 {
                    if RegisterHotKey(None, i, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(VK_F6.0) + i as u32)
                        .is_err()
                    {
                        break;
                    }
                    count += 1;
                }
                if count == 4 && ready.send(id).is_ok() {
                    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                        if msg.message == WM_HOTKEY && !post(id, msg.wParam.0) {
                            break;
                        }
                    }
                }
                for i in 0..count {
                    let _ = UnregisterHotKey(None, i);
                }
            })
            .ok()?;
        rx.recv_timeout(std::time::Duration::from_millis(300)).ok().map(Self)
    }
}

#[test]
#[ignore = "uses the interactive desktop's shortcut registry"]
fn shortcut_conflicts_and_delivery() {
    let (tx, rx) = std::sync::mpsc::channel();
    let owner = Hotkeys::register(move |_, n| tx.send(n).is_ok()).expect("Ctrl+Shift+F6..F9 in use");
    assert!(Hotkeys::register(|_, _| true).is_none());
    for i in 0..4 {
        unsafe {
            PostThreadMessageW(owner.0, WM_HOTKEY, WPARAM(i), LPARAM(0)).unwrap();
        }
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(), i);
    }
    drop(owner);
    assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).is_err());
    assert!(Hotkeys::register(|_, _| true).is_some());
}
