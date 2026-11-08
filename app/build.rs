//! Grava o ícone e o nome "DultPães" dentro do padaria.exe, para aparecerem no
//! Explorador de Arquivos, nos atalhos e no Gerenciador de Tarefas.
//! Usa o `windres` do MinGW (o mesmo kit que compila o programa).

#[path = "src/icone_desenho.rs"]
mod icone_desenho;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icone_desenho.rs");

    let manifesto = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Uma cópia do ícone fica em assets\ para quem quiser usar num atalho.
    let ico = icone_desenho::gerar_ico(&[16, 20, 24, 32, 40, 48, 64, 96, 128, 256]);
    let pasta_assets = manifesto.join("assets");
    let _ = fs::create_dir_all(&pasta_assets);
    let caminho_ico = pasta_assets.join("dultpaes.ico");
    if fs::read(&caminho_ico).ok().as_deref() != Some(&ico[..]) {
        fs::write(&caminho_ico, &ico).expect("não consegui gravar o ícone");
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=Ícone do .exe só é embutido com o kit MinGW (windows-gnu).");
        return;
    }

    let versao = env::var("CARGO_PKG_VERSION").unwrap();
    let v: Vec<&str> = versao.split('.').collect();
    let num = format!("{},{},{},0", v[0], v[1], v[2]);
    let rc = format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {num}
PRODUCTVERSION {num}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041604B0"
    BEGIN
      VALUE "CompanyName", "DultPães"
      VALUE "FileDescription", "DultPães — Caixa e Gestão"
      VALUE "ProductName", "DultPães"
      VALUE "FileVersion", "{versao}"
      VALUE "ProductVersion", "{versao}"
      VALUE "OriginalFilename", "padaria.exe"
      VALUE "InternalName", "padaria"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x416, 1200
  END
END
"#,
        ico = caminho_ico.display().to_string().replace('\\', "/"),
    );
    let arq_rc = out.join("padaria.rc");
    fs::write(&arq_rc, rc).unwrap();
    let obj = out.join("padaria_recursos.o");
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
        println!("cargo:warning=windres não encontrado ou falhou: o padaria.exe ficará sem ícone.");
    }
}
