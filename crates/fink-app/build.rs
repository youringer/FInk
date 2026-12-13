//! 把应用图标嵌入 Windows exe 资源。
//! 仅嵌入 ICON，不嵌入 manifest —— GPUI 的 windows-manifest 已提供清单，
//! 再塞一份会造成 "multiple non-default manifests" 链接警告。
//! windres 由构建环境（env.bat / PATH）提供；不可用时跳过，不影响功能。

#[cfg(windows)]
fn main() {
    use std::path::PathBuf;
    use std::process::Command;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let icon = manifest_dir.join("../../assets/fink.ico");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = out_dir.join("fink-icon.rc");
    let obj = out_dir.join("fink-icon.o");

    println!("cargo:rerun-if-changed={}", icon.display());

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
