fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/streamforge.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon = std::path::Path::new("../../assets/icons/streamforge.ico")
        .canonicalize()
        .unwrap();
    let icon = icon.to_string_lossy().replace('\\', "\\\\");
    let version = env!("CARGO_PKG_VERSION");
    let major = env!("CARGO_PKG_VERSION_MAJOR");
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    let rc = out.join("streamforge.rc");
    let res = out.join("streamforge.res");
    std::fs::write(
        &rc,
        format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "Juanppdev\0"
   VALUE "FileDescription", "StreamForge Studio\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "ProductName", "StreamForge\0"
   VALUE "ProductVersion", "{version}\0"
   VALUE "OriginalFilename", "streamforge.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        ),
    )
    .unwrap();
    let status = std::process::Command::new("rc.exe")
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&rc)
        .status()
        .expect("Run from a Visual Studio Developer PowerShell (rc.exe required)");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg-bin=streamforge={}", res.display());
}
