use std::{env, fs, path::PathBuf};

fn arrows(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let step = 88.0 / (size * 8) as f32;
    for y in 0..size {
        for x in 0..size {
            let mut coverage = 0u32;
            for sy in 0..8 {
                let dy = ((y * 8 + sy) as f32 * step + 0.5 * step - 44.0).abs();
                for sx in 0..8 {
                    let dx = (x * 8 + sx) as f32 * step + 0.5 * step - 4.0;
                    if (0.0..80.0).contains(&dx) && dy <= (dx % 40.0) * 0.7 {
                        coverage += 1;
                    }
                }
            }
            pixels.extend_from_slice(&[0xf2, 0xa5, 0x41, ((coverage * 255 + 32) / 64) as u8]);
        }
    }
    pixels
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tracker.manifest");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    let mut icons = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let pixels = arrows(size);
        if size == 64 {
            fs::write(out.join("window.rgba"), &pixels)?;
        }
        let icon = ico::IconImage::from_rgba_data(size, size, pixels);
        icons.add_entry(ico::IconDirEntry::encode(&icon)?);
    }
    let path = out.join("tracker.ico");
    icons.write(fs::File::create(&path)?)?;
    let rc = out.join("tracker.rc");
    let manifest = env::current_dir()?.join("tracker.manifest");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{}"
1 24 "{}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "RWND Tracker"
            VALUE "FileVersion", "{version}"
            VALUE "ProductName", "RWND Tracker"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#,
            path.display(),
            manifest.display()
        )
        .replace('\\', "/"),
    )?;
    embed_resource::compile_for(rc, ["rwnd-tracker"], embed_resource::NONE).manifest_required()?;
    Ok(())
}
