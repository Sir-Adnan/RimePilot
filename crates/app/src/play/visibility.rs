//! Skip presentation only when a matched foreground game covers the whole dashboard.
use super::{hud, Dashboard, Gaming};
use slint::{ComponentHandle, Model};
use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetWindowRect};

fn contains(outer: RECT, inner: RECT) -> bool {
    inner.left < inner.right
        && inner.top < inner.bottom
        && outer.left <= inner.left
        && outer.right >= inner.right
        && outer.top <= inner.top
        && outer.bottom >= inner.bottom
}

pub fn obscured(ui: &Dashboard) -> bool {
    let rules = ui.global::<Gaming>();
    if rules.get_mode() == 0 {
        return false;
    }
    let Some(rule) = usize::try_from(rules.get_matched()).ok().and_then(|i| rules.get_rules().row_data(i)) else {
        return false;
    };
    let Some(dashboard) = crate::desktop::handle(ui) else { return false };
    let (game, pid) = hud::focus();
    if pid <= 4 || pid == std::process::id() {
        return false;
    }
    let (mut front, mut back) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(game, &mut front).is_ok()
            && GetWindowRect(dashboard, &mut back).is_ok()
            && contains(front, back)
            && hud::matches(pid, rule.name.as_str())
    }
}

#[test]
fn secondary_monitor_and_partially_visible_windows_keep_drawing() {
    let game = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
    assert!(contains(game, game));
    let dashboard = RECT { left: -1600, top: 50, right: -200, bottom: 850 };
    assert!(contains(game, dashboard));
    assert!(!contains(game, RECT { right: 1, ..dashboard }));
    assert!(!contains(game, RECT { left: 20, right: 1220, ..dashboard }));
    assert!(!contains(game, RECT::default()));
}
