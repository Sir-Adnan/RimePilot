#[path = "../windows_resources.rs"]
mod windows_resources;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let mut res = Vec::new();
        windows_resources::resource(&mut res, 0, 0, &[]);
        let info = windows_resources::version_info("RimePilot Control", "RimePilotService.exe");
        windows_resources::resource(&mut res, 16, 1, &info);
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("service.res");
        std::fs::write(&path, res).unwrap();
        println!("cargo:rustc-link-arg-bins={}", path.display());
    }
}
