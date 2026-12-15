use std::path::Path;
fn uuid(s: &str) -> Option<String> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(
        format!(
            "{}-{}-{}-{}-{}",
            &s[..8],
            &s[8..12],
            &s[12..16],
            &s[16..20],
            &s[20..]
        )
        .to_ascii_lowercase(),
    )
}
fn discover(roots: impl IntoIterator<Item = std::path::PathBuf>) -> Option<String> {
    let mut found = None;
    for root in roots {
        let dir = root.join("Parabellum/ShadowLegacy/Instances");
        let Ok(entries) = dir.read_dir() else {
            continue;
        };
        for entry in entries.flatten() {
            let Some(id) = entry.file_name().to_str().and_then(uuid) else {
                continue;
            };
            if !entry.path().join("RainbowSix.exe").is_file() {
                continue;
            }
            if found.as_ref().is_some_and(|old| old != &id) {
                return None;
            }
            found = Some(id);
        }
    }
    found
}
pub fn installed() -> Option<String> {
    let local = std::env::var_os("LOCALAPPDATA").map(|dir| Path::new(&dir).join("RWND"));
    discover(local.into_iter().chain(rwnd_watcher::installation_roots()))
}
pub fn launcher_detected() -> bool {
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|dir| {
            ["RWND/RWND.exe", "Programs/RWND/RWND.exe"]
                .iter()
                .any(|file| Path::new(&dir).join(file).is_file())
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roots_require_one_distinct_installed_profile() {
        let base = std::env::temp_dir().join(format!(
            "rwnd-accounts-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&base).unwrap();
        let roots = ["RWND", "RWND-Data"].map(|name| base.join(name));
        let add = |which: usize, id: &str| {
            let folder = roots[which]
                .join("Parabellum/ShadowLegacy/Instances")
                .join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::File::create(folder.join("RainbowSix.exe")).unwrap();
        };
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(discover(roots.clone()), None);
        add(1, id);
        assert_eq!(discover(roots.clone()), uuid(id));
        add(0, &id.to_ascii_uppercase());
        assert_eq!(discover(roots.clone()), uuid(id));
        add(0, "not-a-profile");
        assert_eq!(discover(roots.clone()), uuid(id));
        add(0, "11111111111111111111111111111111");
        assert_eq!(discover(roots.clone()), None);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn instance_uuid() {
        assert_eq!(
            uuid("0123456789ABCDEF0123456789abcdef").as_deref(),
            Some("01234567-89ab-cdef-0123-456789abcdef")
        );
        assert!(uuid("another directory").is_none());
    }
}
