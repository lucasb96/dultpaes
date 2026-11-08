# 08. Relatórios e exportação

Como cada número do relatório é calculado e o que vai no PDF e no Excel. Para o dono conferir os números e para quem for programar. O código está em `app/src/relatorio.rs` (`Resumo::calcular`). Os mesmos números são usados na tela, no PDF e no Excel.

[Voltar ao documento geral](README.md)

---

## Período

| Modo | De / até | Comparado com |
| --- | --- | --- |
| **Dia** | O dia escolhido | O **mesmo dia da semana passada** (ex.: sábado com o sábado anterior) |
| **Semana** | Segunda a domingo | A semana anterior |
| **Mês** | Dia 1 ao último dia | O mês anterior |
| **Escolher datas** | As datas escolhidas | O mesmo número de dias logo antes |

Uma venda entra no período pela **data e hora em que foi feita**. Um pagamento de fiado ou de encomenda entra pela **data em que foi recebido**.

## Indicadores

| Indicador | Cálculo |
| --- | --- |
| **Faturamento (vendas)** | Soma do `total` das vendas **não canceladas** (já com os descontos) |
| **Vendas** | Número de vendas não canceladas |
| **Ticket médio** | Faturamento ÷ número de vendas |
| **Recebido de fiado e encomendas** | Pagamentos de fiado + sinais e restantes de encomendas recebidos no período |
| **Lucro bruto (x%)** | Receita dos itens com custo − custo desses itens. A % é sobre a receita com custo. |
| **Média por dia** | Faturamento ÷ número de dias do período (só quando o período tem mais de um dia) |

**Comparação** (embaixo de faturamento, vendas e ticket médio):

- "+12% vs sáb. passado" (verde) ou "−8% vs mês passado" (vermelho);
- "sem mudança vs ..." quando a diferença é menor que 0,5%;
- "mês passado: —" quando o período anterior não teve vendas.

## Por forma de pagamento

Para cada forma (Dinheiro, Pix, Débito, Crédito, Fiado):

- **Vendas:** soma do que foi pago **naquela forma**. Na venda dividida, cada parte entra na sua forma (`Venda::valor_em`).
- **Recebimentos:** fiado e encomendas recebidos naquela forma. No fiado não há recebimento, porque fiado não é dinheiro que entrou.
- **Entrou:** Vendas + Recebimentos. Para o Fiado aparece "a receber".

**Entrou no período** = faturamento − vendas em fiado + recebimentos. É o que de fato entrou.

## Dinheiro na gaveta

```text
  Fundo de troco
+ Vendas em dinheiro            (só a parte em dinheiro das vendas divididas)
+ Fiado pago em dinheiro
+ Encomendas pagas em dinheiro  (sinal e restante)
+ Suprimentos
− Sangrias
= Esperado na gaveta
```

- **Contado na gaveta:** a pessoa digita o que contou. O programa mostra "Caixa confere", "Sobra R$ X" ou "Falta R$ X".
- Em períodos de mais de um dia, os valores são somados ("soma do período").

## Produtos, custo e lucro

- **O desconto é repartido entre os itens**, em proporção ao valor de cada um. Exemplo: numa venda de R$ 100 com R$ 10 de desconto, cada item vale 90% do preço cheio (`receita`).
- **Custo de cada item:**
  - o custo guardado no dia da venda (`custo_unit`);
  - em vendas antigas sem custo guardado, o custo atual do produto;
  - sem custo nenhum, o item fica **fora** da conta do lucro e aparece em "Vendas de produtos sem custo cadastrado".
- **Mais vendidos:** por faturamento (preço cheio) ou por lucro.
- **Lucro depois das perdas** = lucro bruto − valor das perdas pelo custo.

## Perdas e sobras

- Total pelo **custo** (só as perdas com custo cadastrado) e pelo **preço de venda**.
- Por produto:
  - quantidade perdida e valor;
  - **% perdida** = perdido ÷ (vendido + perdido) no período.
- Lista com data, produto, quantidade e motivo.

## Vendas por hora

- Uma barra por hora do dia: o faturamento das vendas feitas naquela hora, somando todos os dias do período.
- A escala vai **pelo menos das 6h às 20h**, para o desenho não mudar de um dia para outro. Horas com vendas fora desse intervalo estendem a escala.
- **Horário de pico:** a barra mais alta, em marrom escuro, com o valor escrito. O título mostra o valor e o número de vendas.
- Passando o mouse numa barra: "8h às 9h: R$ 49,00 em 2 vendas".
- **Só na tela** (não vai para o PDF nem para o Excel).

## Lista de vendas

- **Dia:** todas as vendas do dia com número, hora, itens, pagamento (com as partes, quando dividido, e o cliente do fiado), usuário e total. As canceladas aparecem riscadas. Na tela há o botão **Cancelar**.
- **Semana, mês e datas:** resumo por dia (vendas, faturamento, recebimentos, entrou), com **Ver dia**.
- **Vendas por usuário:** quantas vendas e quanto cada pessoa vendeu (quando há vendas com usuário).

---

## Exportar PDF

Botão **Exportar PDF**. Nome sugerido: `Relatório <Padaria> <dd-mm-aaaa>.pdf` ou `... <de> a <até>.pdf`.

Conteúdo, nesta ordem:

1. Cabeçalho: padaria, "Relatório de vendas e caixa", período e "Gerado em".
2. Indicadores: faturamento, vendas, ticket médio, recebido de fiado e encomendas, descontos dados, vendas canceladas, entrou no período.
3. Por forma de pagamento.
4. Dinheiro na gaveta.
5. Vendas por usuário (quando há vendas com usuário).
6. Custo e lucro (quando há produtos com custo).
7. Resumo por dia (períodos de mais de um dia).
8. Produtos vendidos.
9. Perdas e sobras (quando houver).
10. Recebimentos de fiado e encomendas (quando houver).
11. Movimentos de caixa (quando houver).
12. Vendas: a lista de todas as vendas, com as canceladas marcadas.

O PDF é gerado pelo próprio programa (A4), sem precisar de outro programa instalado.

## Exportar Excel

Botão **Exportar Excel**. Planilha `.xlsx` com uma aba para cada assunto, com datas e valores em formato de número (dá para somar e filtrar):

| Aba | Conteúdo |
| --- | --- |
| **Resumo** | Indicadores, formas de pagamento e gaveta |
| **Vendas** | Uma linha por venda: nº, data e hora, itens, pagamento (com as partes), cliente, desconto, total, situação, usuário (com filtro) |
| **Itens vendidos** | Uma linha por item: venda, data, produto, quantidade, unidade, preço, subtotal |
| **Produtos** | Por produto: quantidade, total, após descontos, custo, lucro, margem |
| **Perdas e sobras** | Cada perda: data, produto, quantidade, unidade, motivo, valor pelo custo e pelo preço |
| **Por dia** | Resumo por dia |
| **Recebimentos** | Pagamentos de fiado e de encomendas |
| **Movimentos de caixa** | Fundo de troco, suprimentos, sangrias |

## Outras exportações

| Onde | O quê |
| --- | --- |
| **Encomendas → PDF** | Pedido em A4 para o cliente: padaria (nome, telefone, endereço), cliente, entrega ou retirada, endereço, itens, taxa, total, pago, falta, observações. Nome: `Encomenda nº 34 - Juliana.pdf` |
| **Encomendas → WhatsApp** | Abre o WhatsApp com o resumo da encomenda escrito (negritos do WhatsApp) |
| **Fiado → Cobrar pelo WhatsApp** | Lembrete com o saldo e a data "desde" |
| **Auditoria → Exportar Excel** | Os registros filtrados |
