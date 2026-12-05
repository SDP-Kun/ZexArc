//! 把应用图标嵌入 Windows exe 资源；没有资源文件时静默跳过。
//!
//! GNU 与 MSVC 工具链需要不同的资源格式：`windres` 生成 COFF object，
//! `rc.exe` 生成 `.res`。两个产物都随仓库提交，构建时按 target env 选择。

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/zexarch-gnu-res.o");
    println!("cargo:rerun-if-changed=assets/icon/zexarch-msvc.res");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let resource = match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("gnu") => "assets/icon/zexarch-gnu-res.o",
        Ok("msvc") => "assets/icon/zexarch-msvc.res",
        _ => return,
    };
    let manifest = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"),
    );
    let resource = manifest.join(resource);
    if resource.is_file() {
        println!("cargo:rustc-link-arg={}", resource.display());
    }
}
