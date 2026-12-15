use resvg::{tiny_skia, usvg};
use std::io::Write;
mod impeller;

#[path = "../windows_resources.rs"]
mod windows_resources;
use windows_resources::{resource, version_info};

// Alpha masks only. The tray uses the system menu without initializing Slint.
fn menu_icons(out: &std::path::Path) {
    for name in ["Grid", "Gauge", "Tray", "X", "Cpu", "Gpu", "Fan", "Auto", "Eco", "Balance", "Check", "Pulse"] {
        let path = format!("../../assets/icons/{name}.svg");
        println!("cargo:rerun-if-changed={path}");
        let svg = usvg::Tree::from_data(&std::fs::read(path).unwrap(), &usvg::Options::default()).unwrap();
        let mut masks = Vec::new();
        for size in [16, 20, 24, 32] {
            let mut icon = tiny_skia::Pixmap::new(size, size).unwrap();
            let scale = size as f32 / svg.size().width();
            resvg::render(&svg, tiny_skia::Transform::from_scale(scale, scale), &mut icon.as_mut());
            masks.extend(icon.pixels().iter().map(|pixel| pixel.alpha()));
        }
        std::fs::write(out.join(format!("{name}.alpha")), masks).unwrap();
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../windows_resources.rs");
    let config = slint_build::CompilerConfiguration::new().embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("../../ui/dashboard.slint", config).expect("Failed to compile dashboard");
    println!("cargo:rerun-if-changed=../../assets/icons/Wing.svg");
    let svg = usvg::Tree::from_data(include_bytes!("../../assets/icons/Wing.svg"), &usvg::Options::default()).unwrap();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    menu_icons(&out);
    std::fs::write(out.join("impeller.rgba"), impeller::bake()).unwrap();
    let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut res = Vec::new();
    resource(&mut res, 0, 0, &[]);
    let mut group = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut ico = group.clone();
    let mut pixels = Vec::new();
    for (index, size) in sizes.into_iter().enumerate() {
        let mut icon = tiny_skia::Pixmap::new(size, size).unwrap();
        let scale = size as f32 / svg.size().width();
        resvg::render(&svg, tiny_skia::Transform::from_scale(scale, scale), &mut icon.as_mut());
        let png = icon.encode_png().unwrap();
        if size == 32 {
            std::fs::write(out.join("wing.png"), &png).unwrap();
        }
        let id = (index + 1) as u16;
        resource(&mut res, 3, id, &png);
        for directory in [&mut group, &mut ico] {
            directory.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
            directory.extend((png.len() as u32).to_le_bytes());
        }
        group.extend(id.to_le_bytes());
        let offset = 6 + 16 * sizes.len() + pixels.len();
        ico.extend((offset as u32).to_le_bytes());
        pixels.extend(png);
    }
    let mut file = std::fs::File::create(out.join("RimePilot.ico")).unwrap();
    file.write_all(&ico).unwrap();
    file.write_all(&pixels).unwrap();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        resource(&mut res, 14, 1, &group);
        resource(&mut res, 16, 1, &version_info("RimePilot", "RimePilot.exe"));
        let path = out.join("RimePilot.res");
        std::fs::write(&path, res).unwrap();
        println!("cargo:rustc-link-arg-bins={}", path.display());
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker' uiAccess='false'");
    }
}
