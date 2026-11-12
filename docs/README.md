# DultPães: documentação

O DultPães é um programa para Windows que cuida do dia a dia de uma padaria: vendas no balcão, produtos e estoque, encomendas, fiado, caixa, relatórios, usuários e auditoria. Ele funciona sem internet. Tudo fica num banco de dados SQLite no próprio computador.

A internet só é usada para uma coisa, e só se estiver disponível: buscar o nome e a foto de um produto pelo código de barras no Open Food Facts. Detalhes em [05](05-seguranca-e-auditoria.md#acesso-à-internet).

Este é o documento geral. Cada assunto tem o seu documento, listado abaixo.

## Documentos

| Documento | Para quem | O que tem |
| --- | --- | --- |
| [01. Manual do usuário](01-manual-do-usuario.md) | Quem usa o caixa e o administrador | Como usar cada tela, atalhos de teclado, dúvidas comuns |
| [02. Regras de negócio](02-regras-de-negocio.md) | Dono, administrador, quem for programar | O que o programa faz em cada situação: vendas, desconto, pagamento, fiado, estoque, encomendas, perdas, caixa |
| [03. Banco de dados](03-banco-de-dados.md) | Quem for programar ou consultar os dados | Tabelas, colunas, ligações entre elas, configurações, consultas prontas |
| [04. Arquitetura do código](04-arquitetura-do-codigo.md) | Quem for programar | Módulos, como os dados fluem, como acrescentar um campo novo, testes |
| [05. Segurança e auditoria](05-seguranca-e-auditoria.md) | Dono e administrador | Senhas, permissões, código de recuperação, o que fica registrado |
| [06. Backup e recuperação](06-backup-e-recuperacao.md) | Dono e administrador | Onde ficam os dados, cópias automáticas, como restaurar, o que fazer se der problema |
| [07. Instalação e compilação](07-instalacao-e-compilacao.md) | Quem instala e quem programa | Instalar, atualizar, desinstalar, compilar, gerar o instalador |
| [08. Relatórios e exportação](08-relatorios-e-exportacao.md) | Dono e quem for programar | Como cada número do relatório é calculado, o que vai no PDF e no Excel |
| [09. Histórico de mudanças](09-historico-de-mudancas.md) | Todos | O que mudou em cada etapa |

## Visão geral

```mermaid
flowchart LR
    subgraph Telas
        L[Entrada<br/>usuário e senha]
        C[Caixa]
        P[Produtos]
        E[Encomendas]
        F[Fiado]
        R[Relatório]
        A[Ajustes<br/>só administrador]
        AU[Auditoria<br/>só administrador]
    end
    L --> C
    C & P & E & F & R & A --> D[(Dados em memória)]
    D -->|a cada alteração,<br/>só o que mudou| DB[(padaria.db<br/>SQLite)]
    DB -->|1ª alteração do dia| CP[copias\auto-AAAA-MM-DD]
    R --> PDF[PDF / Excel]
    E --> PDFE[PDF da encomenda<br/>e WhatsApp]
```

### Telas

| Tela | Quem acessa | Para que serve |
| --- | --- | --- |
| **Caixa** | Todos | Vender no balcão: produtos por unidade ou por quilo (com a foto, quando houver), leitor de código de barras, desconto em R$ ou %, pagamento numa forma ou dividido, fiado |
| **Produtos** | Todos | Preços, custos, margem, estoque, estoque mínimo, **foto opcional**, código de barras (com o nome buscado na internet), entrada de produção, perdas e sobras, **importar a nota fiscal (XML) do fornecedor** |
| **Encomendas** | Todos | Pedidos com data e hora de entrega, itens, sinal, taxa de entrega, situação, agenda de produção, PDF e WhatsApp para o cliente |
| **Fiado** | Todos (o limite de crédito só o administrador muda) | Contas de clientes, pagamentos, limite de crédito, contas atrasadas, cobrança pelo WhatsApp |
| **Relatório** | Todos | Vendas por dia, semana, mês ou período; formas de pagamento; conferência da gaveta; lucro; perdas; vendas por hora; comparação com o período anterior; PDF e Excel |
| **Ajustes** | Administrador | Dados da padaria, usuários, categorias, desconto máximo, código de recuperação, cópias de segurança, restaurar, zerar |
| **Auditoria** | Administrador | Tudo o que foi feito, por quem e quando (não pode ser apagada) |

### Tecnologia

| Parte | O que é usado |
| --- | --- |
| Linguagem | Rust (edição 2021), kit `stable-x86_64-pc-windows-gnu` (MinGW) |
| Interface | `eframe`/`egui` 0.31 (interface desenhada a cada quadro, "modo imediato") |
| Banco de dados | SQLite pelo `rusqlite` (com o SQLite embutido no programa) |
| Senhas | Argon2id (`argon2`) |
| Relatórios | PDF gerado pelo próprio programa; Excel com `rust_xlsxwriter` |
| Nota fiscal | Leitura do XML da NF-e com `roxmltree` |
| Internet | `ureq` (HTTPS pelo próprio Windows), só para consultar o Open Food Facts |
| Janelas de arquivo | `rfd` (Salvar como... do Windows) |
| Instalador | Programa próprio em Rust, sem dependências (pasta `instalador`) |

### Pastas do projeto

```text
um-aplicativo-desktop-windows-para\
├── app\                  o programa (código em app\src)
│   ├── src\              código-fonte (ver 04-arquitetura-do-codigo.md)
│   ├── assets\           ícone (gerado na compilação)
│   ├── build.rs          grava ícone e versão no padaria.exe
│   └── target\release\padaria.exe   o programa compilado
├── instalador\           o instalador (leva o padaria.exe dentro)
├── docs\                 esta documentação
└── Instalar DultPães.exe instalador pronto para usar
```

### Onde ficam os dados no computador da padaria

| O quê | Onde |
| --- | --- |
| Programa instalado | `%LOCALAPPDATA%\Programs\DultPaes\padaria.exe` |
| Banco de dados | `%APPDATA%\PadariaFacil\padaria.db` |
| Cópias de segurança | `%APPDATA%\PadariaFacil\copias\` |

`%APPDATA%` costuma ser `C:\Users\<nome>\AppData\Roaming`. Os detalhes estão em [06. Backup e recuperação](06-backup-e-recuperacao.md).

## Glossário

| Termo | Significado no programa |
| --- | --- |
| **Fiado** | Venda para pagar depois. O valor vai para a conta do cliente (saldo devedor). |
| **Saldo devedor** | Quanto o cliente deve no fiado. |
| **Limite de crédito** | Quanto o cliente pode dever no máximo. 0 = sem limite. |
| **Conta atrasada** | Cliente com uma compra fiado não paga há mais de 30 dias. |
| **Sinal** | Parte do valor da encomenda paga antecipadamente. |
| **Fundo de troco** | Dinheiro colocado na gaveta ao abrir o caixa. |
| **Suprimento** | Dinheiro colocado na gaveta durante o dia. |
| **Sangria** | Dinheiro retirado da gaveta durante o dia. |
| **Esperado na gaveta** | Quanto deveria haver em dinheiro na gaveta (ver [08](08-relatorios-e-exportacao.md)). |
| **Perda / sobra** | Produto que saiu do estoque sem ser vendido (sobrou, estragou, queimou, consumo da equipe). |
| **Ticket médio** | Faturamento dividido pelo número de vendas. |
| **Lucro bruto** | Receita das vendas menos o custo dos produtos vendidos (só dos que têm custo cadastrado). |
| **NF-e / XML da nota** | Nota fiscal eletrônica. O fornecedor manda o arquivo `.xml` por e-mail ou pelo portal dele. O DultPães lê esse arquivo para cadastrar produtos e dar entrada no estoque. |
| **Chave de acesso** | Número de 44 dígitos que identifica cada NF-e. É usado para avisar quando a mesma nota é importada duas vezes. |
| **Open Food Facts** | Base de dados gratuita e aberta de produtos alimentícios, consultada pelo código de barras para sugerir o nome e a foto de um produto. |
| **Pagamento dividido** | Uma venda paga em mais de uma forma (ex.: parte em dinheiro, parte no Pix). |
| **Administrador** | Usuário que acessa tudo, inclusive Ajustes e Auditoria. |
| **Caixa (usuário)** | Usuário comum: usa todas as telas, menos Ajustes e Auditoria. |
