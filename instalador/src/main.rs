//! Instalador do DultPães.
//!
//! - Sem argumentos: instala (ou atualiza) o programa na pasta do usuário
//!   (%LOCALAPPDATA%\Programs\DultPaes), cria os atalhos na Área de Trabalho e no
//!   Menu Iniciar e registra em "Aplicativos instalados" do Windows (com desinstalar).
//! - `--desinstalar`: tira o programa, os atalhos e o registro. Os dados da padaria
//!   (%APPDATA%\PadariaFacil) ficam guardados.
//!
//! Não precisa de administrador: tudo fica na conta do usuário.

#![windows_subsystem = "windows"]

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// O programa vai dentro do instalador.
static PROGRAMA: &[u8] = include_bytes!(env!("PADARIA_EXE"));
const VERSAO: &str = env!("PADARIA_VERSAO");

const NOME: &str = "DultPães";
const CHAVE_REGISTRO: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\DultPaes";
/// Processos auxiliares sem abrir janela preta.
const SEM_JANELA: u32 = 0x0800_0000;

// ---------- Caixas de mensagem do Windows ----------

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(janela: *mut u8, texto: *const u16, titulo: *const u16, tipo: u32) -> i32;
}

const MB_OK: u32 = 0x0;
const MB_SIM_NAO: u32 = 0x4;
const MB_ERRO: u32 = 0x10;
const MB_PERGUNTA: u32 = 0x20;
const MB_INFO: u32 = 0x40;
const ID_SIM: i32 = 6;

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn mensagem(texto: &str, tipo: u32) -> i32 {
    let (t, titulo) = (largo(texto), largo(&format!("{NOME} — Instalação")));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), titulo.as_ptr(), tipo) }
}

fn perguntar(texto: &str) -> bool {
    mensagem(texto, MB_SIM_NAO | MB_PERGUNTA) == ID_SIM
}

fn avisar(texto: &str) {
    mensagem(texto, MB_OK | MB_INFO);
}

fn erro(texto: &str) {
    mensagem(texto, MB_OK | MB_ERRO);
}

// ---------- Pastas ----------

fn pasta_programa() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs").join("DultPaes"))
}

fn pasta_dados() -> String {
    std::env::var("APPDATA")
        .map(|p| format!(r"{p}\PadariaFacil"))
        .unwrap_or_else(|_| r"%APPDATA%\PadariaFacil".into())
}

// ---------- PowerShell (atalhos) ----------

/// Base64 do texto em UTF-16 (o formato que o PowerShell aceita em -EncodedCommand;
/// assim os acentos de "DultPães" chegam certos).
fn base64_utf16(s: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn powershell(script: &str) -> bool {
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
        .arg(base64_utf16(script))
        .creation_flags(SEM_JANELA)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Texto entre aspas simples no PowerShell.
fn ps(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Pastas onde ficam os atalhos: Área de Trabalho e Menu Iniciar (do usuário).
const PASTAS_ATALHO: &str =
    "@([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))";

fn criar_atalhos(exe: &Path) -> bool {
    atalhos_em(exe, PASTAS_ATALHO)
}

/// Cria o atalho em cada pasta da lista (expressão do PowerShell).
fn atalhos_em(exe: &Path, pastas: &str) -> bool {
    let pasta = exe.parent().unwrap_or(exe);
    powershell(&format!(
        "$ErrorActionPreference = 'Stop'
         $w = New-Object -ComObject WScript.Shell
         foreach ($p in {pastas}) {{
           $a = $w.CreateShortcut((Join-Path $p {lnk}))
           $a.TargetPath = {exe}
           $a.WorkingDirectory = {pasta}
           $a.IconLocation = {icone}
           $a.Description = {desc}
           $a.Save()
         }}",
        lnk = ps(&format!("{NOME}.lnk")),
        exe = ps(&exe.display().to_string()),
        pasta = ps(&pasta.display().to_string()),
        icone = ps(&format!("{},0", exe.display())),
        desc = ps(&format!("{NOME} — Caixa e Gestão")),
    ))
}

fn apagar_atalhos() {
    powershell(&format!(
        "foreach ($p in {PASTAS_ATALHO}) {{
           Remove-Item -LiteralPath (Join-Path $p {lnk}) -Force -ErrorAction SilentlyContinue
         }}",
        lnk = ps(&format!("{NOME}.lnk")),
    ));
}

// ---------- Registro ("Aplicativos instalados") ----------

fn reg_add(nome: &str, tipo: &str, valor: &str) {
    let _ = Command::new("reg")
        .args(["add", CHAVE_REGISTRO, "/v", nome, "/t", tipo, "/d", valor, "/f"])
        .creation_flags(SEM_JANELA)
        .status();
}

fn registrar(pasta: &Path, exe: &Path, desinstalador: &Path) {
    reg_add("DisplayName", "REG_SZ", NOME);
    reg_add("DisplayVersion", "REG_SZ", VERSAO);
    reg_add("Publisher", "REG_SZ", NOME);
    reg_add("DisplayIcon", "REG_SZ", &format!("{},0", exe.display()));
    reg_add("InstallLocation", "REG_SZ", &pasta.display().to_string());
    reg_add(
        "UninstallString",
        "REG_SZ",
        &format!("\"{}\" --desinstalar", desinstalador.display()),
    );
    reg_add("NoModify", "REG_DWORD", "1");
    reg_add("NoRepair", "REG_DWORD", "1");
    reg_add("EstimatedSize", "REG_DWORD", &(PROGRAMA.len() / 1024).to_string());
}

fn desregistrar() {
    let _ = Command::new("reg")
        .args(["delete", CHAVE_REGISTRO, "/f"])
        .creation_flags(SEM_JANELA)
        .status();
}

// ---------- Instalar ----------

fn instalar() {
    let Some(pasta) = pasta_programa() else {
        erro("Não foi possível achar a pasta de programas do usuário (LOCALAPPDATA).");
        return;
    };
    let exe = pasta.join("padaria.exe");
    let desinstalador = pasta.join("desinstalar.exe");
    let atualizando = exe.is_file();
    let pergunta = if atualizando {
        format!(
            "O {NOME} já está instalado neste computador.\n\n\
             Atualizar para esta versão ({VERSAO})?\n\n\
             Os dados da padaria (vendas, produtos, clientes...) continuam como estão."
        )
    } else {
        format!(
            "Instalar o {NOME} neste computador?\n\n\
             • O programa fica em:\n   {}\n\
             • Atalhos na Área de Trabalho e no Menu Iniciar.\n\
             • Para tirar depois: Configurações > Aplicativos > Aplicativos instalados > {NOME}.",
            pasta.display()
        )
    };
    if !perguntar(&pergunta) {
        return;
    }
    if let Err(e) = fs::create_dir_all(&pasta) {
        erro(&format!("Não foi possível criar a pasta {}:\n{e}", pasta.display()));
        return;
    }
    // Grava num arquivo temporário e troca no fim: se der errado, o antigo fica intacto.
    let novo = pasta.join("padaria.exe.novo");
    let gravou = fs::write(&novo, PROGRAMA).and_then(|_| fs::rename(&novo, &exe));
    if let Err(e) = gravou {
        let _ = fs::remove_file(&novo);
        erro(&format!(
            "Não foi possível copiar o programa.\n\n\
             Se o {NOME} estiver aberto, feche-o e rode o instalador de novo.\n\n({e})"
        ));
        return;
    }
    // Uma cópia deste instalador serve de desinstalador.
    if let Ok(eu) = std::env::current_exe() {
        if eu != desinstalador {
            let _ = fs::copy(&eu, &desinstalador);
        }
    }
    let atalhos = criar_atalhos(&exe);
    registrar(&pasta, &exe, &desinstalador);

    let mut fim = if atualizando {
        format!("{NOME} atualizado para a versão {VERSAO}.")
    } else {
        format!("{NOME} instalado!")
    };
    if !atalhos {
        fim.push_str(&format!(
            "\n\nNão consegui criar os atalhos. Abra o programa por:\n{}",
            exe.display()
        ));
    }
    fim.push_str("\n\nAbrir o programa agora?");
    if perguntar(&fim) {
        let _ = Command::new(&exe).current_dir(&pasta).spawn();
    }
}

// ---------- Desinstalar ----------

fn desinstalar() {
    let Some(pasta) = pasta_programa() else {
        return;
    };
    if !perguntar(&format!(
        "Desinstalar o {NOME}?\n\n\
         O programa e os atalhos serão removidos.\n\
         Os dados da padaria NÃO são apagados: ficam em\n   {}\n\
         (se instalar de novo, tudo volta como estava).",
        pasta_dados()
    )) {
        return;
    }
    let exe = pasta.join("padaria.exe");
    if exe.is_file() {
        if let Err(e) = fs::remove_file(&exe) {
            erro(&format!(
                "Não foi possível remover o programa.\n\n\
                 Se o {NOME} estiver aberto, feche-o e tente de novo.\n\n({e})"
            ));
            return;
        }
    }
    apagar_atalhos();
    desregistrar();
    // Este desinstalador está aberto e não pode se apagar: um "cmd" espera ele fechar
    // e então apaga a pasta.
    let _ = Command::new("cmd")
        .arg("/C")
        .raw_arg(format!(
            "ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            pasta.display()
        ))
        .creation_flags(SEM_JANELA)
        .spawn();
    avisar(&format!(
        "{NOME} desinstalado.\n\nOs dados da padaria continuam guardados em\n{}",
        pasta_dados()
    ));
}

fn main() {
    if std::env::args().any(|a| a == "--desinstalar") {
        desinstalar();
    } else {
        instalar();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn base64_igual_ao_do_windows() {
        // "Aã" em UTF-16LE = 41 00 E3 00 → "QQDjAA=="
        assert_eq!(base64_utf16("Aã"), "QQDjAA==");
        assert_eq!(base64_utf16("ab"), "YQBiAA==");
        assert_eq!(base64_utf16("abc"), "YQBiAGMA");
    }

    #[test]
    fn cria_atalho_com_acento() {
        let tmp = std::env::temp_dir().join(format!("dultpaes-atalho-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert!(atalhos_em(&exe, &format!("@({})", ps(&tmp.display().to_string()))));
        let lnk = tmp.join(format!("{NOME}.lnk"));
        assert!(lnk.is_file(), "atalho não foi criado");
        // O atalho aponta mesmo para o programa?
        let saida = Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(format!(
                "[Console]::OutputEncoding = [Text.Encoding]::UTF8;                  (New-Object -ComObject WScript.Shell).CreateShortcut({}).TargetPath",
                ps(&lnk.display().to_string())
            ))
            .output()
            .unwrap();
        let alvo = String::from_utf8_lossy(&saida.stdout).trim().to_string();
        assert_eq!(alvo.to_lowercase(), exe.display().to_string().to_lowercase());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn aspas_do_powershell() {
        assert_eq!(ps(r"C:\Users\D'Ávila"), r"'C:\Users\D''Ávila'");
    }
}
