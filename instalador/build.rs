//! Prepara o instalador:
//! - aponta para o padaria.exe (versão release) que vai dentro do instalador;
//! - grava o ícone do DultPães no instalar-dultpaes.exe (com o `windres` do MinGW).
//!
//! Antes de compilar o instalador, gere o programa: `cargo build --release` na pasta app.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifesto = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let app = manifesto.join("..").join("app");
    let exe = app.join("target").join("release").join("padaria.exe");
    let ico = app.join("assets").join("dultpaes.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", exe.display());
    if !exe.is_file() {
        panic!(
            "Não achei {}. Gere o programa antes (cargo build --release na pasta app).",
            exe.display()
        );
    }
    println!("cargo:rustc-env=PADARIA_EXE={}", exe.display());

    // Versão do programa (lida do Cargo.toml do app), para o "Aplicativos instalados".
    let versao = fs::read_to_string(app.join("Cargo.toml"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.trim_start().starts_with("version"))
                .and_then(|l| l.split('"').nth(1).map(str::to_string))
        })
        .unwrap_or_else(|| "0.1.0".into());
    println!("cargo:rustc-env=PADARIA_VERSAO={versao}");

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") || !ico.is_file() {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = format!(
        r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041604B0"
    BEGIN
      VALUE "CompanyName", "DultPães"
      VALUE "FileDescription", "Instalador do DultPães"
      VALUE "ProductName", "DultPães"
      VALUE "FileVersion", "{versao}"
      VALUE "ProductVersion", "{versao}"
      VALUE "OriginalFilename", "instalar-dultpaes.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x416, 1200
  END
END
"#,
        ico.display().to_string().replace('\\', "/")
    );
    let arq_rc = out.join("instalador.rc");
    fs::write(&arq_rc, rc).unwrap();
    let obj = out.join("instalador_recursos.o");
    let ok = Command::new("windres")
        .args(["-c", "65001", "-O", "coff", "-i"])
        .arg(&arq_rc)
        .arg("-o")
        .arg(&obj)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres falhou: o instalador ficará sem ícone.");
    }
}
