# 03. Banco de dados

Como os dados ficam guardados. Para quem for programar, consultar os dados ou fazer integrações. O código está em `app/src/banco.rs`, e as estruturas, em `app/src/modelo.rs`.

[Voltar ao documento geral](README.md)

---

## Visão geral

- **Arquivo:** `%APPDATA%\PadariaFacil\padaria.db`, um banco **SQLite** de um arquivo só. A variável de ambiente `PADARIA_PASTA` troca a pasta (usada nos testes).
- **Modo de gravação:**
  - `journal_mode = DELETE` (sem arquivos `-wal`/`-shm` ao lado);
  - `synchronous = FULL` (cada gravação vai de fato para o disco);
  - espera de até 5 segundos se o arquivo estiver ocupado.
- **Gravação incremental:** a cada alteração, só as linhas que mudaram são gravadas, numa **única transação**. Uma queda de energia no meio deixa o banco como estava antes. Detalhes em [04. Arquitetura](04-arquitetura-do-codigo.md#gravação).
- **Versão do esquema:** `PRAGMA user_version = 2`. As colunas novas são acrescentadas automaticamente ao abrir um banco antigo (`atualizar_esquema`).
- **Nomes em português**, para dar para abrir o arquivo no [DB Browser for SQLite](https://sqlitebrowser.org/).

> **Atenção:** não altere o banco com o DultPães aberto. Para consultar, prefira abrir uma **cópia** (por exemplo, da pasta `copias`). O programa mantém os dados em memória e grava por cima com base no que ele sabe.

## Diagrama

```mermaid
erDiagram
    usuarios ||--o{ vendas : "fez"
    usuarios ||--o{ auditoria : "fez"
    clientes ||--o{ vendas : "fiado de"
    clientes ||--o{ fiado_pagamentos : "pagou"
    vendas ||--|{ venda_itens : "tem"
    produtos ||--o{ venda_itens : "vendido em"
    produtos ||--o{ perdas : "perdido em"
    produtos |o--o{ encomenda_itens : "pedido em"
    produtos ||--o| produto_fotos : "foto de"
    encomendas ||--|{ encomenda_itens : "tem"
    encomendas ||--o{ encomenda_pagamentos : "recebeu"

    produtos { int id PK }
    clientes { int id PK }
    usuarios { int id PK }
    vendas { int id PK }
    encomendas { int id PK }
```

As tabelas `config` e `caixa_movimentos` não se ligam às outras.

**O banco não tem chaves estrangeiras (`FOREIGN KEY`):** as ligações são mantidas pelo programa. Produtos e usuários excluídos não são apagados, só marcados como inativos (`ativo = 0`), para o histórico continuar ligado a eles.

## Formatos

| Tipo de dado | Como fica no banco | Exemplo |
| --- | --- | --- |
| Data e hora | Texto `AAAA-MM-DD HH:MM:SS` (horário local) | `2026-11-07 08:35:00` |
| Data | Texto `AAAA-MM-DD` | `2026-11-08` |
| Hora (encomenda) | Texto `HH:MM` | `16:00` |
| Sim/não | Inteiro `0` ou `1` | `1` |
| Dinheiro | Número real, em reais (2 casas) | `16.9` |
| Quantidade | Número real (quilos com até 3 casas) | `0.45` |
| Unidade | `Un` ou `Kg` | `Kg` |
| Forma de pagamento | `Dinheiro`, `Pix`, `Debito`, `Credito`, `Fiado` | `Pix` |
| Situação da encomenda | `Pendente`, `EmProducao`, `Pronta`, `Entregue`, `Cancelada` | `EmProducao` |
| Motivo da perda | `Sobra`, `Estragou`, `Queimou`, `Consumo` | `Sobra` |
| Movimento de caixa | `Abertura` (fundo de troco), `Suprimento`, `Sangria` | `Abertura` |

**Números de registro (`id`):** um contador único para quase todas as tabelas (`config.proximo_id`). Uma venda e um produto nunca têm o mesmo número, e números não são reaproveitados. A `auditoria` tem a própria numeração (1, 2, 3...).

---

## Tabelas

### `config`: configurações (chave e valor)

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `chave` | TEXT (PK) | Nome da configuração |
| `valor` | TEXT | Valor (sempre texto) |

| Chave | Conteúdo |
| --- | --- |
| `nome_padaria` | Nome mostrado no topo, nos relatórios e nos PDFs |
| `telefone_padaria` | Telefone impresso no PDF da encomenda |
| `endereco_padaria` | Endereço impresso no PDF da encomenda |
| `proximo_id` | Próximo número de registro |
| `codigo_recuperacao` | **Resumo Argon2** do código de recuperação do administrador (o código em si não é guardado) |
| `desconto_max_pct` | Desconto máximo (%) para quem não é administrador; `0` = sem limite |
| `categorias` | Lista em JSON: `[{"nome":"Pães","cor":[246,224,186]}, ...]`, na ordem dos filtros |

### `produtos`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do produto |
| `nome` | TEXT | Nome |
| `categoria` | TEXT | Nome da categoria (igual a um nome de `config.categorias`) |
| `unidade` | TEXT | `Un` ou `Kg` |
| `preco` | REAL | Preço de venda (por unidade ou por quilo) |
| `custo` | REAL | Custo (por unidade ou por quilo); `0` = não informado |
| `estoque` | REAL | Estoque atual |
| `estoque_minimo` | REAL | Abaixo disso (ou igual) aparece "Repor" |
| `controla_estoque` | INTEGER | `0` = feito na hora, sem contagem |
| `ativo` | INTEGER | `0` = excluído (continua para o histórico) |
| `codigo` | TEXT | Código de barras ou código curto; vazio = sem código |

### `produto_fotos`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `produto_id` | INTEGER (PK) | → `produtos.id` |
| `imagem` | BLOB | A foto em JPEG, já reduzida (até 320 × 320 pixels) |

Só os produtos que têm foto aparecem aqui. A tabela é separada de `produtos` para a foto só ser regravada quando ela muda. *(Tabela nova, da versão 0.3.0. Em bancos antigos é criada vazia ao abrir.)*

### `clientes` (fiado)

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do cliente |
| `nome` | TEXT | Nome |
| `telefone` | TEXT | Telefone, como foi digitado |
| `saldo_devedor` | REAL | Quanto deve agora (valor acumulado, ver [02](02-regras-de-negocio.md#5-fiado)) |
| `limite` | REAL | Limite de crédito; `0` = sem limite. *(Coluna nova, acrescentada a bancos antigos com valor 0.)* |

### `fiado_pagamentos`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do pagamento |
| `cliente_id` | INTEGER | → `clientes.id` |
| `quando` | TEXT | Data e hora |
| `valor` | REAL | Valor pago |
| `forma` | TEXT | `Dinheiro`, `Pix`, `Debito` ou `Credito` |

### `vendas`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número da venda |
| `quando` | TEXT | Data e hora |
| `desconto` | REAL | Desconto em R$ (mesmo quando digitado em %) |
| `total` | REAL | Total pago (subtotal − desconto) |
| `pagamento` | TEXT | Forma de pagamento. Na venda dividida, é a forma da primeira parte. |
| `recebido` | REAL | Total + troco (o que foi entregue a mais em dinheiro) |
| `cliente_id` | INTEGER (pode ser vazio) | → `clientes.id` quando houve fiado |
| `cancelada` | INTEGER | `1` = cancelada (não conta nos totais) |
| `usuario_id` | INTEGER (pode ser vazio) | → `usuarios.id`: quem vendeu (vendas de antes dos usuários não têm) |
| `partes` | TEXT | Vazio = pagamento numa forma só. Senão, JSON: `[{"forma":"Dinheiro","valor":20.0},{"forma":"Pix","valor":18.61}]`. A soma é igual a `total`. *(Coluna nova.)* |

**Para saber quanto foi pago em cada forma:** se `partes` estiver vazio, todo o `total` foi na forma de `pagamento`. Senão, use as partes.

### `venda_itens`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `venda_id` | INTEGER (PK 1/2) | → `vendas.id` |
| `ordem` | INTEGER (PK 2/2) | Posição do item na venda (0, 1, 2...) |
| `produto_id` | INTEGER | → `produtos.id` |
| `nome` | TEXT | Nome do produto **no dia da venda** |
| `unidade` | TEXT | `Un` ou `Kg` |
| `qtd` | REAL | Quantidade (quilos para `Kg`) |
| `preco_unit` | REAL | Preço no dia |
| `custo_unit` | REAL (pode ser vazio) | Custo no dia; vazio = não informado na época |

### `encomendas`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número da encomenda |
| `cliente` | TEXT | Nome do cliente (texto livre, **não** ligado a `clientes`) |
| `telefone` | TEXT | Telefone |
| `observacoes` | TEXT | Observações. Em encomendas muito antigas, o pedido inteiro. |
| `entrega` | TEXT | Data de entrega `AAAA-MM-DD` |
| `hora` | TEXT | Hora de entrega `HH:MM` |
| `valor` | REAL | Total = itens + taxa de entrega |
| `pago` | REAL | Quanto já foi pago (sinal e restante) |
| `situacao` | TEXT | `Pendente`, `EmProducao`, `Pronta`, `Entregue`, `Cancelada` |
| `criada` | TEXT | Quando foi anotada |
| `endereco` | TEXT | Endereço de entrega; vazio = retirada na padaria |
| `taxa_entrega` | REAL | Taxa de entrega |

### `encomenda_itens`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `encomenda_id` | INTEGER (PK 1/2) | → `encomendas.id` |
| `ordem` | INTEGER (PK 2/2) | Posição do item |
| `produto_id` | INTEGER (pode ser vazio) | → `produtos.id`; vazio = item digitado à mão |
| `nome` | TEXT | Nome do item |
| `unidade` | TEXT | `Un` ou `Kg` |
| `qtd` | REAL | Quantidade |
| `preco_unit` | REAL | Preço combinado |

### `encomenda_pagamentos`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do pagamento |
| `encomenda_id` | INTEGER | → `encomendas.id` |
| `quando` | TEXT | Data e hora em que foi recebido |
| `valor` | REAL | Valor |
| `forma` | TEXT | Forma de pagamento |
| `tipo` | TEXT | `Sinal` ou `Restante` |

### `caixa_movimentos`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do movimento |
| `quando` | TEXT | Data e hora |
| `tipo` | TEXT | `Abertura` (fundo de troco), `Suprimento`, `Sangria` |
| `valor` | REAL | Valor |
| `observacao` | TEXT | Observação (opcional) |

### `perdas`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número da perda |
| `quando` | TEXT | Data e hora |
| `produto_id` | INTEGER | → `produtos.id` |
| `nome` | TEXT | Nome do produto no dia |
| `unidade` | TEXT | `Un` ou `Kg` |
| `qtd` | REAL | Quantidade perdida |
| `custo_unit` | REAL (pode ser vazio) | Custo no dia |
| `preco_unit` | REAL | Preço de venda no dia |
| `motivo` | TEXT | `Sobra`, `Estragou`, `Queimou`, `Consumo` |
| `baixou_estoque` | INTEGER | `1` = tirou do estoque (é devolvido se a perda for desfeita) |

### `usuarios`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Número do usuário |
| `nome` | TEXT | Nome da pessoa |
| `login` | TEXT | Usuário para entrar (minúsculas, sem acento nem espaço) |
| `senha_resumo` | TEXT | Resumo **Argon2id** da senha (formato PHC, com sal). A senha não é guardada. |
| `admin` | INTEGER | `1` = administrador |
| `ativo` | INTEGER | `0` = removido |

### `auditoria`

| Coluna | Tipo | Descrição |
| --- | --- | --- |
| `id` | INTEGER (PK) | Sequência própria (1, 2, 3...) |
| `quando` | TEXT | Data e hora |
| `usuario_id` | INTEGER (pode ser vazio) | → `usuarios.id`; vazio = o próprio programa ou alguém que errou a senha |
| `usuario` | TEXT | Nome da pessoa **naquele momento** (fica mesmo se o usuário for removido) |
| `acao` | TEXT | Assunto (lista em [05](05-seguranca-e-auditoria.md#auditoria)) |
| `detalhe` | TEXT | O que foi feito, em português |

A auditoria **só cresce**: o programa nunca apaga nem altera linhas dela, nem ao zerar os dados nem ao restaurar uma cópia.

### Índices

| Índice | Para quê |
| --- | --- |
| `auditoria_quando` em `auditoria(quando)` | Filtrar a auditoria por período |
| `vendas_quando` em `vendas(quando)` | Relatórios por período |
| `perdas_quando` em `perdas(quando)` | Relatórios por período |

---

## Importação de nota fiscal

A importação da NF-e (versão 0.2.0) **não criou tabelas nem colunas**:

- **Produtos novos** entram em `produtos`. As entradas somam em `produtos.estoque`. O custo da nota vai para `produtos.custo`, se a opção estiver marcada, e o código da nota vai para `produtos.codigo`, se o produto ainda não tinha código.
- **O registro da importação** fica em `auditoria`, com `acao = 'Nota fiscal'`. O `detalhe` contém a **chave de acesso** da nota, e é por ele que o programa avisa quando a mesma nota é aberta de novo.

> Por isso, os registros "Nota fiscal" da auditoria têm uma função além do histórico: sem eles, o aviso de nota repetida deixa de funcionar.

O XML da nota **não é guardado**. Guarde os arquivos `.xml` dos fornecedores, que são documentos fiscais.

## Mudanças de esquema (migrações)

Ao abrir o banco, `atualizar_esquema`:

1. Cria as tabelas e os índices que faltam (`CREATE TABLE IF NOT EXISTS`).
2. Acrescenta as colunas que bancos antigos não têm:

| Coluna | Desde | Valor nos registros antigos |
| --- | --- | --- |
| `vendas.usuario_id` | Usuários e senhas | vazio |
| `vendas.partes` | Pagamento dividido | `''` (pagamento numa forma) |
| tabela `produto_fotos` | Fotos dos produtos | tabela vazia (nenhum produto com foto) |
| `clientes.limite` | Limite de crédito | `0` (sem limite) |

3. Grava `user_version = 2`.

Há um teste automático que abre um banco no formato antigo e confere que tudo funciona (`banco_antigo_ganha_as_colunas_novas`).

**Formato mais antigo ainda (antes do SQLite):** `dados.json` e a pasta `vendas\`. Ao encontrar esses arquivos, o programa importa tudo para o banco e guarda os originais em `formato-antigo-AAAA-MM-DD_HH-MM-SS\`, sem apagar nada.

---

## Consultas úteis (SQL)

Para rodar no DB Browser for SQLite, de preferência numa **cópia** do banco.

**Faturamento por dia (sem canceladas):**

```sql
SELECT date(quando) AS dia, COUNT(*) AS vendas, ROUND(SUM(total), 2) AS faturamento
FROM vendas
WHERE cancelada = 0
GROUP BY dia
ORDER BY dia DESC;
```

**Quanto entrou em cada forma de pagamento num dia (considerando o pagamento dividido):**

```sql
SELECT COALESCE(json_extract(p.value, '$.forma'), v.pagamento) AS forma,
       ROUND(SUM(COALESCE(json_extract(p.value, '$.valor'), v.total)), 2) AS valor
FROM vendas v
LEFT JOIN json_each(CASE WHEN v.partes = '' THEN NULL ELSE v.partes END) p
WHERE v.cancelada = 0 AND date(v.quando) = '2026-11-07'
GROUP BY forma;
```

**Produtos mais vendidos no mês:**

```sql
SELECT i.nome, i.unidade, ROUND(SUM(i.qtd), 3) AS qtd, ROUND(SUM(i.qtd * i.preco_unit), 2) AS total
FROM venda_itens i
JOIN vendas v ON v.id = i.venda_id
WHERE v.cancelada = 0 AND strftime('%Y-%m', v.quando) = '2026-11'
GROUP BY i.nome, i.unidade
ORDER BY total DESC;
```

**Clientes que devem, do maior para o menor:**

```sql
SELECT nome, telefone, saldo_devedor, NULLIF(limite, 0) AS limite
FROM clientes
WHERE saldo_devedor > 0
ORDER BY saldo_devedor DESC;
```

**Vendas por hora (horário de pico):**

```sql
SELECT strftime('%H', quando) AS hora, COUNT(*) AS vendas, ROUND(SUM(total), 2) AS total
FROM vendas
WHERE cancelada = 0 AND date(quando) BETWEEN '2026-11-01' AND '2026-11-30'
GROUP BY hora
ORDER BY hora;
```

**O que cada usuário fez hoje:**

```sql
SELECT quando, usuario, acao, detalhe
FROM auditoria
WHERE date(quando) = date('now', 'localtime')
ORDER BY quando;
```

**Notas fiscais importadas:**

```sql
SELECT quando, usuario, detalhe
FROM auditoria
WHERE acao = 'Nota fiscal'
ORDER BY quando DESC;
```

**Produtos para repor:**

```sql
SELECT nome, estoque, estoque_minimo, unidade
FROM produtos
WHERE ativo = 1 AND controla_estoque = 1 AND estoque <= estoque_minimo
ORDER BY nome;
```
