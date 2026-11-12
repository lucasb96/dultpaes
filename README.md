# DultPães: Caixa e Gestão

Programa para Windows que cuida do dia a dia de uma padaria: vendas no balcão, produtos e estoque, encomendas, fiado, caixa, relatórios, usuários e auditoria. Funciona sem internet (a internet só é usada, se houver, para buscar o nome e a foto de um produto pelo código de barras). Os dados ficam num banco SQLite no próprio computador.

![Caixa](docs/imagens/caixa.png)

## O que faz

- **Caixa:**
  - produtos por unidade ou por quilo, com foto (opcional), e leitor de código de barras;
  - desconto em R$ ou %, com limite para quem não é administrador;
  - pagamento numa forma ou dividido (dinheiro, Pix, débito, crédito, fiado), com troco;
  - F2 para finalizar.
- **Produtos:**
  - preço, custo e margem, estoque mínimo, foto opcional, categorias com cores, entrada de produção, perdas e sobras;
  - **importar a nota fiscal (XML da NF-e) do fornecedor:** cadastra os produtos e dá entrada no estoque com o custo da nota;
  - nome e foto de produto novo buscados pelo código de barras no Open Food Facts.
- **Encomendas:** itens, sinal, taxa de entrega, situação, agenda de produção, PDF e WhatsApp para o cliente.
- **Fiado:** contas de clientes, limite de crédito, contas atrasadas, cobrança pelo WhatsApp.
- **Relatório:**
  - dia, semana, mês ou datas escolhidas;
  - conferência da gaveta, lucro e perdas;
  - vendas por hora e comparação com o período anterior;
  - exportação em PDF e Excel.
- **Segurança:** usuários (administrador e caixa) com senha protegida (Argon2), código de recuperação e auditoria de tudo o que é feito.
- **Dados:** gravação segura (transações), cópias automáticas diárias, restaurar cópias, recuperação de banco danificado.

| | |
| --- | --- |
| ![Entrada](docs/imagens/entrada.png) | ![Encomendas](docs/imagens/encomendas.png) |
| ![Fiado](docs/imagens/fiado.png) | ![Relatório](docs/imagens/relatorio.png) |

## Instalar

Baixe o **`Instalar DultPães.exe`** na página de [Releases](../../releases) e dê dois cliques. Ele cria os atalhos na Área de Trabalho e no Menu Iniciar. Não precisa de senha de administrador do Windows. Detalhes em [docs/07](docs/07-instalacao-e-compilacao.md).

## Compilar

Requer Rust com o kit `stable-x86_64-pc-windows-gnu` (MinGW).

```text
cd app
cargo test --release
cargo build --release          # app\target\release\padaria.exe

cd ..\instalador
cargo build --release          # instalador com o programa dentro
```

## Documentação

Toda a documentação está em [`docs/`](docs/README.md):

| | |
| --- | --- |
| [Manual do usuário](docs/01-manual-do-usuario.md) | [Regras de negócio](docs/02-regras-de-negocio.md) |
| [Banco de dados](docs/03-banco-de-dados.md) | [Arquitetura do código](docs/04-arquitetura-do-codigo.md) |
| [Segurança e auditoria](docs/05-seguranca-e-auditoria.md) | [Backup e recuperação](docs/06-backup-e-recuperacao.md) |
| [Instalação e compilação](docs/07-instalacao-e-compilacao.md) | [Relatórios e exportação](docs/08-relatorios-e-exportacao.md) |
| [Histórico de mudanças](docs/09-historico-de-mudancas.md) | |

## Estrutura

```text
app/          o programa (Rust + egui + SQLite)
instalador/   o instalador (leva o padaria.exe dentro)
docs/         documentação
```
