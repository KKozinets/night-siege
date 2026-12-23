//! Сведения о программе для Windows: значок, название, версия и права. Без них Windows показывает безымянный файл,
//! а антивирусы относятся к нему хуже.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico")
            .set("ProductName", "Night Siege")
            .set("FileDescription", "Night Siege")
            .set("CompanyName", "Night Siege")
            .set("OriginalFilename", "night-siege.exe")
            .set("InternalName", "night-siege")
            .set("LegalCopyright", "Night Siege")
            .set_language(0x0409)
            // Права обычные: администратор игре не нужен.
            .set_manifest(MANIFEST);
        r.compile().expect("rc.exe есть в Windows SDK, он ставится вместе с Visual Studio Build Tools");
    }
}

#[cfg(windows)]
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings><longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware></windowsSettings>
  </application>
</assembly>"#;
