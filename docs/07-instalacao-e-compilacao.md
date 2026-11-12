# 07. Instalação e compilação

A primeira parte é para quem instala o programa na padaria. A segunda, para quem compila e gera novas versões.

[Voltar ao documento geral](README.md)

---

## Parte 1: instalar, atualizar e desinstalar

### Requisitos

- Windows 10 ou 11, 64 bits.
- Não precisa de senha de administrador do Windows: tudo fica na conta do usuário.
- A internet é **opcional**. Só é usada para sugerir o nome e a foto de um produto pelo código de barras (ver [05](05-seguranca-e-auditoria.md#acesso-à-internet)).
- Tela de pelo menos 1100 × 640. O programa abre maximizado.

### Instalar

1. Dê dois cliques em **`Instalar DultPães.exe`**.
2. Confirme em **Sim**. O instalador:
   - copia o programa para `%LOCALAPPDATA%\Programs\DultPaes\padaria.exe`;
   - cria o atalho **DultPães** na **Área de Trabalho** e no **Menu Iniciar**;
   - registra o DultPães em **Configurações → Aplicativos → Aplicativos instalados**;
   - guarda uma cópia de si mesmo como `desinstalar.exe`, na mesma pasta.
3. No fim, ele pergunta se quer abrir o programa.
4. Na primeira abertura, crie o administrador e **anote o código de recuperação**.

> O Windows pode mostrar o aviso "O Windows protegeu o computador" (SmartScreen), porque o instalador não tem assinatura digital. Clique em **Mais informações → Executar assim mesmo**.

### Atualizar

- Feche o DultPães e rode o instalador da versão nova. Ele avisa que já está instalado e pergunta se quer atualizar.
- Os **dados são mantidos**: ficam em outra pasta (`%APPDATA%\PadariaFacil`).
- Se o programa estiver aberto, o instalador avisa para fechar e não mexe em nada.
- O programa novo é gravado num arquivo temporário e só então troca o antigo. Se algo falhar, o antigo continua funcionando.

### Desinstalar

- Em **Configurações → Aplicativos → Aplicativos instalados → DultPães → Desinstalar**.
- Remove o programa, os atalhos e o registro.
- **Os dados não são apagados.** Se instalar de novo, tudo volta como estava. Para apagar os dados de vez, apague a pasta `%APPDATA%\PadariaFacil` à mão, depois de fazer uma cópia.

---

## Parte 2: compilar

### Ferramentas

- **Rust** (rustup) com o kit **`stable-x86_64-pc-windows-gnu`** (MinGW).
- **`windres`** do MinGW no PATH, para gravar o ícone e a versão no `.exe`. Sem ele, o programa compila, mas fica sem ícone.

### Compilar o programa

```text
cd app
cargo build --release
```

O resultado fica em `app\target\release\padaria.exe` (cerca de 19 MB, sem informações de depuração).

- A versão de testes (`cargo build`) fica em `app\target\debug\` e é mais lenta. **Use sempre a release na padaria.**
- O `build.rs` desenha o ícone (`icone_desenho.rs`), salva em `app\assets\dultpaes.ico` e grava o ícone e a versão dentro do `.exe`.
- A **versão** do programa é a de `app\Cargo.toml` (hoje, `version = "0.3.1"`). Aumente a cada versão entregue: ela aparece em "Aplicativos instalados" e no título da janela do programa.

### Rodar os testes

```text
cd app
cargo test --release
cd ..\instalador
cargo test --release
```

### Gerar o instalador
O instalador leva o `padaria.exe` dentro dele. **Compile o programa antes.**

```text
cd app
cargo build --release
cd ..\instalador
cargo build --release
copy target\release\instalar-dultpaes.exe "..\Instalar DultPães.exe"
```

- O `instalador\build.rs` aponta para `app\target\release\padaria.exe`. Se o arquivo não existir, a compilação para com uma mensagem explicando.
- O instalador não tem dependências: usa as caixas de mensagem do Windows, o PowerShell (para os atalhos) e o `reg.exe` (para o registro).

### Como o instalador funciona (`instalador\src\main.rs`)

| Etapa | Como |
| --- | --- |
| Perguntas e avisos | `MessageBoxW` (Windows) |
| Copiar o programa | Grava `padaria.exe.novo` e renomeia para `padaria.exe` |
| Atalhos | PowerShell com `WScript.Shell`. O script vai em `-EncodedCommand` (UTF-16), para o "ã" de "DultPães" chegar certo. |
| Aplicativos instalados | `reg add HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\DultPaes` |
| Desinstalar | `desinstalar.exe --desinstalar`: apaga o programa, os atalhos e a chave do registro. Um `cmd` espera o desinstalador fechar e apaga a pasta. |

### Gerar capturas de tela e exemplos

```text
padaria.exe --screenshot caixa.png
padaria.exe --exportar-exemplo C:\temp\exemplos
```

As opções completas estão em [04. Arquitetura](04-arquitetura-do-codigo.md#demonstração-e-capturas-de-tela).

### Lista para entregar uma versão nova

1. Aumentar `version` em `app\Cargo.toml`.
2. `cargo test --release` em `app` e em `instalador`: tudo passando.
3. `cargo build --release` em `app` e depois em `instalador`.
4. Copiar o instalador para `Instalar DultPães.exe`.
5. Testar num computador: instalar por cima da versão anterior, abrir, conferir que os dados continuam.
6. Anotar as mudanças em [09. Histórico de mudanças](09-historico-de-mudancas.md).
