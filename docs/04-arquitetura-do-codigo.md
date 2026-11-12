# 04. Arquitetura do código

Para quem for manter ou mudar o programa. Explica como o código está organizado, como os dados circulam e os cuidados para não quebrar nada.

[Voltar ao documento geral](README.md)

---

## Em uma frase

Um programa Rust com interface **egui** (redesenhada a cada quadro). Ele guarda todos os dados numa estrutura em memória (`Dados`) e, a cada ação da pessoa, grava no **SQLite** só o que mudou.

## Módulos (`app/src`)

| Arquivo | Linhas* | Responsabilidade |
| --- | --- | --- |
| `main.rs` | ~1.470 | Início do programa, estado da interface (`App`), tema visual, barra de cima, menu lateral, avisos, componentes comuns (`cartao`, `indicador`, `selo`, `botao_confirmar`...), opções de linha de comando, ícones do menu |
| `modelo.rs` | ~2.250 | **Regras e estruturas de dados**: `Produto`, `Venda`, `Cliente`, `Encomenda`, `Perda`, `Usuario`, `Categoria`, `Dados`; contas (arredondar, ler números e pesos, formatar R$); senhas; zerar e restaurar; trava de uso; **testes** |
| `banco.rs` | ~1.190 | **SQLite**: esquema, migrações, leitura, gravação incremental, cópias automáticas e manuais, recuperação de banco danificado, importação do formato antigo |
| `caixa.rs` | ~1.000 | Tela do caixa: cartões de produto, busca e código de barras, peso, carrinho, desconto, pagamento (simples e dividido), finalizar venda |
| `telas.rs` | ~2.900 | Telas de Produtos, Fiado, Relatório (com o gráfico por hora) e Ajustes; dados de demonstração (`dados_demo`) |
| `encomendas.rs` | ~1.040 | Tela de encomendas: formulário, cartões, receber, PDF, WhatsApp |
| `agenda.rs` | ~390 | Agenda de encomendas (semana/mês) com a produção do dia |
| `perdas.rs` | ~330 | Janela de perdas e sobras |
| `fotos.rs` | ~310 | Fotos dos produtos: preparar a imagem escolhida (`preparar_foto`), texturas já abertas (`CacheFotos`), desenho (`desenhar_foto`), campo "Foto" do cadastro |
| `nfe.rs` | ~980 | Importar a NF-e do fornecedor: leitura do XML (`ler_nfe`), ligação com os produtos (`preparar`), conferência e gravação (`importar`), janela; nome e foto de um código de barras pelo Open Food Facts (`buscar_na_internet`, numa thread) |
| `relatorio.rs` | ~2.010 | Cálculo do relatório (`Resumo`), PDF do relatório e da encomenda, planilha Excel, períodos e comparação |
| `usuarios.rs` | ~1.000 | Tela de entrada, primeiro acesso, recuperação de senha, aviso de Caps Lock, cartão de usuários e "Zerar dados" |
| `auditoria.rs` | ~540 | Tela de auditoria (filtros, Excel) e "Restaurar uma cópia" |
| `categorias.rs` | ~320 | Cartão de categorias em Ajustes |
| `calendario.rs` | ~240 | Botão de data com calendário |
| `icone_desenho.rs` | ~140 | Desenho do ícone (usado pelo `build.rs` e pela janela) |

\* Contagens aproximadas na data desta documentação.

O **instalador** é um projeto separado (`instalador/`), descrito em [07. Instalação e compilação](07-instalacao-e-compilacao.md).

## Fluxo de dados

```mermaid
sequenceDiagram
    participant P as Pessoa
    participant T as Tela (egui)
    participant A as App (estado da tela)
    participant D as Dados (memória)
    participant B as banco.rs
    participant S as padaria.db

    Note over A,S: Ao abrir
    A->>B: Dados::carregar()
    B->>S: abre, migra o esquema, lê tudo
    B-->>A: Carga { dados, aviso, somente_leitura }

    Note over P,S: A cada ação (ex.: finalizar venda)
    P->>T: clique / tecla
    T->>A: finalizar_venda()
    A->>D: altera (estoque, saldo, nova venda)
    A->>D: auditar("Venda", ...)
    A->>B: salvar()
    B->>S: 1ª vez no dia: cópia em copias\auto-...
    B->>S: transação: só linhas alteradas
    A->>T: aviso verde/vermelho
```

### Estado

- **`Dados`** (`modelo.rs`) é o que é gravado: produtos, clientes, vendas, encomendas, pagamentos, movimentos, perdas, usuários, auditoria e configurações.
- **`App`** (`main.rs`) é o estado da interface: aba atual, textos digitados, carrinho, filtros, formulários, usuário que entrou. **Nada de `App` é gravado**, a não ser o que passa para `Dados`.
- A interface é **modo imediato**: a cada quadro, cada tela é desenhada de novo a partir do estado. Um botão devolve "fui clicado" e a ação acontece ali.

### Padrão das ações

1. Durante o desenho, a tela só **anota** o que foi pedido (por exemplo `let mut excluir = None;` ou um `enum Acao`). Isso evita usar `self` duas vezes ao mesmo tempo dentro dos *closures* do egui.
2. Depois do desenho, aplica a ação: valida, altera `Dados`, chama `self.auditar(...)`, `self.salvar()` e `self.avisar(msg, ok)`.
3. Em caso de erro, `avisar(..., false)` mostra o aviso vermelho e **nada é alterado**. Valide tudo antes de mexer em `Dados`.

### Fotos na tela

- As fotos ficam em `Dados.fotos`, como os bytes do JPEG dentro de um `Arc`.
- Para desenhar, `CacheFotos` (em `App.fotos_tex`) abre o JPEG e guarda a textura do egui.
- A textura vale enquanto o `Arc` for o mesmo (`Arc::ptr_eq`). Trocar a foto, restaurar uma cópia ou zerar os dados cria outro `Arc`, e a textura é refeita sozinha, sem precisar avisar o cache.
- No máximo 6 fotos são abertas por quadro, para a tela não engasgar ao abrir o caixa com muitos produtos. As outras aparecem nos quadros seguintes.

### Tarefas em segundo plano

A interface nunca pode esperar a internet. A consulta ao Open Food Facts (`nfe.rs`) funciona assim:

1. `buscar_na_internet` abre uma *thread* que faz a consulta e manda o resultado por um canal (`std::sync::mpsc`).
2. O canal fica guardado em `App.consulta`.
3. A cada quadro, `conferir_consulta` olha o canal sem esperar (`try_recv`):
   - sem resposta ainda, pede para redesenhar daqui a 150 ms;
   - com resposta, aplica o nome só se o formulário ainda for o do mesmo produto novo.

Siga o mesmo padrão para qualquer outra tarefa demorada (rede, arquivos grandes).

### Gravação
`banco::salvar` (chamado por `App::salvar`):

- **Configurações:** todas são regravadas a cada vez (são poucas).
- **Produtos, clientes, encomendas, pagamentos, movimentos, perdas e usuários:** cada linha tem uma "marca", um *hash* do conteúdo serializado (`marca`, `Gravado`). Só grava as linhas cuja marca mudou e **apaga do banco** as que sumiram da memória (`sincronizar`).
- **Fotos dos produtos:** são grandes, então ficam fora da comparação por marca. Só gravam (ou apagam) as fotos dos produtos listados em `Dados.fotos_alteradas`. Sempre mude a foto por `dados.definir_foto(id, ...)`, que já marca.
- **Vendas:** são muitas, então não são comparadas uma a uma. Só gravam as vendas listadas em `Dados.vendas_alteradas`.
  > **Regra importante:** quem alterar uma venda que já existe (cancelar, por exemplo) **precisa** chamar `dados.venda_alterada(id)`. Venda nova entra por `dados.registrar_venda(v)`, que já marca.
- **Auditoria:** só acrescenta as linhas novas (`auditoria_gravada`).
- **Transação:** tudo numa transação só. Ou grava tudo, ou nada.
- **Gravação completa** (`salvar_completo`): grava num `padaria.db.novo` e troca o arquivo de uma vez. É usada ao criar o banco, depois de zerar, restaurar ou importar. O banco antigo só é substituído quando o novo está pronto.

### Demonstração e capturas de tela
`--screenshot <arquivo.png>` liga o **modo demonstração**:

- usa dados de exemplo (`telas::dados_demo`) e **não grava nada**;
- entra direto como administrador;
- ignora o mouse;
- tira a foto da janela depois de alguns quadros e fecha.

Outras opções (só para capturas e testes):

| Opção | Efeito |
| --- | --- |
| `--aba produtos\|encomendas\|fiado\|relatorio\|ajustes\|auditoria` | Abre nessa tela |
| `--periodo dia\|semana\|mes\|datas` | Período do relatório |
| `--calendario` | Abre o calendário do relatório |
| `--agenda semana\|mes` | Encomendas na agenda |
| `--perdas` | Abre a janela de perdas |
| `--nfe <arquivo.xml>` | Abre a importação dessa nota fiscal |
| `--por-lucro` | Mais vendidos ordenados por lucro |
| `--entrar` / `--entrar criar` | Mostra a tela de entrada / primeiro acesso |
| `--rolar <px>` | Rola Ajustes (e lista as cópias) |
| `--paleta` | Abre a paleta de cor de uma categoria |
| `--dividir` | Caixa com pagamento dividido e desconto em % |
| `--exportar-exemplo <pasta>` | Grava PDFs e Excel de exemplo e sai |

Exemplo:

```text
padaria.exe --screenshot caixa.png
padaria.exe --screenshot rel.png --aba relatorio --periodo mes
```

## Visual (tema)

- **Cores** em `main.rs`:
  - `CREME` (fundo), `MARROM` (títulos), `DOURADO` (seleção);
  - `VERDE` (ok/dinheiro), `VERMELHO` (alerta), `AZUL` (links), `CINZA` (texto de apoio).
- **Tema** em `aplicar_tema`: botões de 30 px de altura, barras de rolagem fixas e claras.
- **Campos de texto:** todos usam `.margin(MARGEM_CAMPO)`, para o texto não colar na borda.
- **Componentes reaproveitáveis:** `cartao`, `indicador` / `indicador_comp`, `selo`, `selo_pequeno`, `botao_cor`, `botao_confirmar` (o primeiro clique pergunta, o segundo faz), `escolher_forma`, `titulo`.
- **Fonte:** a padrão do egui. **Alguns símbolos não existem nela** (por exemplo, ✕ e várias setas). Prefira texto ("Subir", "Descer") ou desenhe com o `painter`, como os ícones do menu lateral (`desenhar_icone`).

## Receitas

### Acrescentar um campo novo a uma estrutura gravada
Exemplo: um campo novo em `Cliente`.

1. **`modelo.rs`:** acrescente o campo com `#[serde(default)]`, para o formato antigo em JSON continuar abrindo.
2. **Todos os lugares que criam a estrutura** (`Cliente { ... }`): o compilador aponta cada um.
3. **`banco.rs`:**
   - acrescente a coluna no `ESQUEMA` (`CREATE TABLE`), com `DEFAULT`;
   - acrescente o par (tabela, coluna, tipo) na lista de `atualizar_esquema`, para os bancos antigos ganharem a coluna;
   - no `SELECT` de `ler_tudo`, leia a coluna nova;
   - no `INSERT` de `gravar_...`, **use a lista de colunas com nome** (`INSERT ... (col1, col2) VALUES ...`). Um `INSERT` sem os nomes quebra quando o banco antigo ganha uma coluna a mais.
4. **Teste:** grave e leia de novo (veja os testes `pagamento_dividido_limite_e_devendo_desde` e `banco_antigo_ganha_as_colunas_novas`).
5. Atualize [03. Banco de dados](03-banco-de-dados.md).

> As tabelas `produtos`, `usuarios`, `fiado_pagamentos`, `encomendas`, `encomenda_itens`, `encomenda_pagamentos`, `caixa_movimentos`, `perdas`, `venda_itens` e `auditoria` ainda usam `INSERT ... VALUES` sem os nomes das colunas. Ao acrescentar uma coluna numa delas, mude o `INSERT` para ter os nomes.

### Acrescentar uma configuração

1. Campo em `Dados` (com valor no `Default`).
2. Em `banco.rs`: leia em `ler_tudo` (de `config`) e grave na lista de `escrever`.
3. Tela em Ajustes (exemplo: `cartao_desconto` em `telas.rs`), com `auditar("Ajustes", ...)`.

### Acrescentar uma tela

1. Uma variante em `enum Aba` e um item em `navegacao` (`main.rs`), com um ícone em `desenhar_icone`.
2. O `match self.aba` em `update`.
3. Se a tela for só do administrador, inclua-a nos dois filtros de `Aba::Ajustes | Aba::Auditoria`.

### Registrar na auditoria
Use `self.auditar("Assunto", "Detalhe em português")` em toda ação que muda dados. Os assuntos existentes estão em [05](05-seguranca-e-auditoria.md#auditoria). Para gravar sem aviso na tela, use `salvar_quieto()`.

## Testes

```text
cd app
cargo test --release
```

São **27 testes**, a maioria em `modelo.rs`, mais um que consulta a internet de verdade e só roda com `cargo test --release -- --ignored`:

- leitura de números, pesos e moeda;
- código de barras, link do WhatsApp, produção do dia das encomendas;
- banco: gravar, ler, gravar só o que mudou, banco danificado e recuperação, formato antigo, migração de colunas;
- usuários, senhas e código de recuperação;
- zerar e restaurar;
- perdas;
- categorias;
- pagamento dividido, limite de crédito e "devendo desde";
- nota fiscal: leitura do XML, código de barras (dígito verificador), custo com desconto e impostos, importação (cadastra, dá entrada, recusa sem mudar nada, avisa nota repetida);
- nome montado a partir da resposta do Open Food Facts, e o endereço da foto (só aceita https do próprio serviço);
- fotos: reduzir e converter (PNG, JPG, BMP, transparência, arquivo que não é imagem); gravar, trocar e tirar no banco; cópia, zerar e restaurar.

O instalador tem mais **3 testes** (`cd instalador && cargo test --release`), entre eles a criação real de um atalho com acento numa pasta temporária.

Os testes usam pastas temporárias (`pasta_teste`) e nunca tocam nos dados reais.

## Dependências (`app/Cargo.toml`)

| Biblioteca | Para quê |
| --- | --- |
| `eframe` 0.31 | Janela e interface (egui) |
| `rusqlite` (bundled) | SQLite embutido |
| `serde`, `serde_json` | Serialização (marcas de gravação, JSON de categorias e partes, formato antigo) |
| `chrono` | Datas e horas |
| `argon2`, `getrandom` | Resumo de senhas, código de recuperação |
| `rust_xlsxwriter` | Planilhas Excel |
| `rfd` | Janela "Salvar como" do Windows |
| `image` (png, jpeg, webp, bmp) | Abrir e reduzir as fotos dos produtos; salvar as capturas de tela em PNG |
| `roxmltree` | Ler o XML da NF-e |
| `ureq` (native-tls) | Consultar o Open Food Facts (HTTPS pelo próprio Windows) |

O PDF é gerado pelo próprio código (`relatorio.rs`), sem biblioteca.
