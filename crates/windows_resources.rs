// Write ordinal resources directly so building from a regular PowerShell
// prompt does not depend on rc.exe being on PATH.
pub fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32_u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, id, 0, 0, if kind == 0 { 0 } else { 0x1030 }, 0, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

// VERSIONINFO for Windows Explorer and MSI version comparisons.
pub fn version_info(name: &str, filename: &str) -> Vec<u8> {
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
        ("FileDescription", name),
        ("ProductName", "RimePilot"),
        ("FileVersion", version),
        ("ProductVersion", version),
        ("OriginalFilename", filename),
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
