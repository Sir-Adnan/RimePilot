use resvg::{tiny_skia, usvg};
use std::io::Write;
mod impeller;

// Write ordinal resources directly so building from a regular PowerShell
// prompt does not depend on rc.exe being on PATH.
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32_u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, id, 0, 0, if kind == 0 { 0 } else { 0x1030 }, 0, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

// VERSIONINFO for Windows Explorer and MSI version comparisons.
fn version_info() -> Vec<u8> {
    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }
    fn block(key: &str, value: &[u8], text: bool, children: Vec<Vec<u8>>) -> Vec<u8> {
        let count = if text { value.len() / 2 } else { value.len() };
        let mut bytes = vec![0, 0, count as u8, 0, u8::from(text), 0];
        bytes.extend(wide(key));
        for part in std::iter::once(value).chain(children.iter().map(Vec::as_slice)) {
            bytes.resize(bytes.len().next_multiple_of(4), 0);
            bytes.extend_from_slice(part);
        }
        let length = bytes.len() as u16;
        bytes[..2].copy_from_slice(&length.to_le_bytes());
        bytes
    }
    let version = env!("CARGO_PKG_VERSION");
    let [a, b, c]: [u16; 3] = version.split('.').map(|s| s.parse().unwrap()).collect::<Vec<_>>().try_into().unwrap();
    let ms = (u32::from(a) << 16) | u32::from(b);
    let ls = u32::from(c) << 16;
    let fixed = [0xfeef04bd, 0x10000, ms, ls, ms, ls, 0x3f, 0, 0x40004, 1, 0, 0, 0];
    let data: Vec<u8> = fixed.into_iter().flat_map(u32::to_le_bytes).collect();
    let strings = [
        ("FileDescription", "RimePilot"),
        ("ProductName", "RimePilot"),
        ("FileVersion", version),
        ("ProductVersion", version),
        ("OriginalFilename", "RimePilot.exe"),
    ]
    .into_iter()
    .map(|(key, value)| block(key, &wide(value), true, vec![]))
    .collect();
    block(
        "VS_VERSION_INFO",
        &data,
        false,
        vec![
            block("StringFileInfo", &[], true, vec![block("040904B0", &[], true, strings)]),
            block("VarFileInfo", &[], true, vec![block("Translation", &[9, 4, 176, 4], false, vec![])]),
        ],
    )
}

fn main() {
    let config = slint_build::CompilerConfiguration::new().embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("../../ui/dashboard.slint", config).expect("Failed to compile dashboard");
    println!("cargo:rerun-if-changed=../../assets/icons/Wing.svg");
    let svg = usvg::Tree::from_data(include_bytes!("../../assets/icons/Wing.svg"), &usvg::Options::default()).unwrap();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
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
        resource(&mut res, 16, 1, &version_info());
        let path = out.join("RimePilot.res");
        std::fs::write(&path, res).unwrap();
        println!("cargo:rustc-link-arg-bins={}", path.display());
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker' uiAccess='false'");
    }
}
