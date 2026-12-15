//! Optional system material. All DWM work stays on the dashboard thread.
use crate::{Dashboard, Studio};
use slint::ComponentHandle;
use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
    },
};

fn set(hwnd: HWND, name: DWMWINDOWATTRIBUTE, value: i32) -> bool {
    // Both attributes take a single 32-bit value, copied synchronously.
    unsafe { DwmSetWindowAttribute(hwnd, name, (&raw const value).cast(), size_of_val(&value) as u32).is_ok() }
}

pub fn refresh(ui: &Dashboard) {
    let studio = ui.global::<Studio>();
    let requested = studio.get_mica();
    if !requested && !studio.get_material_active() {
        studio.set_material_failed(false);
        return;
    }
    let Some(hwnd) = crate::desktop::handle(ui) else { return };
    let active = requested
        && set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(!ui.get_light_canvas()))
        && set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW.0);
    if !active {
        set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE.0);
        set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, 0);
    }
    studio.set_material_active(active);
    studio.set_material_failed(requested && !active);
}

pub fn show(ui: &Dashboard) -> Result<(), slint::PlatformError> {
    ui.show()?;
    // A hidden resident dashboard may have acquired a different native window.
    refresh(ui);
    Ok(())
}
