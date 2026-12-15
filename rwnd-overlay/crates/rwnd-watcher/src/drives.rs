pub fn installation_roots() -> Vec<std::path::PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let drives = unsafe { GetLogicalDrives() };
    let mut roots = Vec::new();
    for (index, letter) in ('A'..='Z').enumerate() {
        if drives & (1u32 << index) == 0 {
            continue;
        }
        let drive = format!("{letter}:\\");
        let wide: Vec<_> = drive.encode_utf16().chain([0]).collect();
        if unsafe { GetDriveTypeW(wide.as_ptr()) } == 3 {
            roots.extend(["RWND", "RWND-Data"].map(|name| std::path::Path::new(&drive).join(name)));
        }
    }
    roots
}
