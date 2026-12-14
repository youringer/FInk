//! 把应用图标嵌入 Windows exe 资源（资源 ID 1 = assets/fink.ico）。
//!
//! 清单说明：MinGW 的 windres 总会自行生成一份默认 manifest，若此处再显式声明
//! RT_MANIFEST，exe 就会出现两份 ID 1 的清单，链接器报
//! ".rsrc merge failure: multiple non-default manifests"，且生效的清单不确定。
//! 因此这里只嵌图标：
//!   · DPI 感知改为运行时调用 SetProcessDpiAwarenessContext（见 main.rs）
//!   · UIAccess 超级置顶需要受信任路径 + 签名，故主 exe 保持 uiAccess=false
//!     （绿色版可从任意目录启动）；变体见 assets/app.uia.manifest
//! windres 由构建环境（env.bat / PATH）提供；不可用时跳过，不影响功能。

#[cfg(windows)]
fn main() {
    use std::path::PathBuf;
    use std::process::Command;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let icon = manifest_dir.join("../../assets/fink.ico");
    let manifest = manifest_dir.join("../../assets/app.manifest");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = out_dir.join("fink-icon.rc");
    let obj = out_dir.join("fink-icon.o");

    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", manifest.display());

    if !icon.exists() {
        println!("cargo:warning=图标文件缺失，跳过嵌入: {}", icon.display());
        return;
    }

    // RC 用正斜杠路径，避免反斜杠转义问题
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", icon_path)).ok();

    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    match Command::new(&windres)
        .arg("-i").arg(&rc)
        .arg("-o").arg(&obj)
        .arg("-O").arg("coff")
        .status()
    {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", obj.display()),
        _ => println!("cargo:warning=windres 不可用，exe 将不含图标资源"),
    }
}

#[cfg(not(windows))]
fn main() {}
