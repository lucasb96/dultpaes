# 02. Regras de negócio

O que o programa faz em cada situação. Serve para conferir se o comportamento está certo e para quem for mudar o código saber o que não pode quebrar. Entre parênteses está onde a regra mora no código.

[Voltar ao documento geral](README.md)

---

## 1. Valores, números e datas

- **Dinheiro** é guardado em reais com casas decimais (`f64`) e arredondado a 2 casas a cada conta (`arred` em `modelo.rs`). Na tela aparece como `R$ 1.234,56` (`brl`).
- **Quantidades por quilo** são arredondadas a 3 casas, ou seja, ao grama (`arred3`).
- **Números digitados** aceitam vírgula ou ponto, com ou sem "R$" (`ler_num`): `12,50`, `R$ 3`, `1.234,5`.
- **Peso digitado** (`ler_peso`):
  - `0,350` ou `1,2` são lidos como quilos;
  - números a partir de 30 sem unidade, como `350`, são lidos como gramas;
  - `350 g` e `0,35 kg` também valem.
- **Datas e horas** são as do relógio do computador, no horário local (`agora`, `hoje`).
- **Números de registro:** produtos, vendas, clientes, encomendas, pagamentos, perdas, movimentos e usuários compartilham um contador único que só cresce (`Dados::novo_id`, gravado em `config.proximo_id`). Um número nunca é reaproveitado. A auditoria tem a sua própria numeração.

## 2. Produtos e estoque

- **Unidade:** cada produto é vendido por **unidade** (`Un`) ou por **quilo** (`Kg`).
- **Controle de estoque:** é opcional por produto (`controla_estoque`). Sem controle (café, pão na chapa), a venda não mexe no estoque e o produto nunca fica "baixo".
- **Estoque baixo:** produto ativo, com controle, e estoque ≤ estoque mínimo (`Produto::estoque_baixo`). Ele aparece no selo vermelho do topo, no número ao lado de "Produtos" e na etiqueta "Repor".
- **Venda:** tira a quantidade do estoque, sem deixar negativo (`baixar_estoque`).
- **Cancelar uma venda e entrada de produção:** somam ao estoque (`repor_estoque`).
- **Custo** = 0 quer dizer "não informado". Sem custo, o produto fica fora da conta do lucro.
- **Margem** = (preço − custo) ÷ preço.
- **Custo histórico:** o custo do dia é guardado em cada item vendido (`ItemVenda.custo_unit`). Mudar o custo depois não altera o lucro das vendas passadas. Vendas muito antigas, sem custo guardado, usam o custo atual.
- **Excluir produto:** o produto é marcado como inativo (`ativo = false`), não é apagado. Vendas antigas continuam mostrando o nome.
- **Código de barras:** fica só com letras e números (`limpar_codigo`) e é procurado entre os produtos ativos (`produto_por_codigo`). Na busca, um texto só com números é tratado como código (`parece_codigo`).
- **Entrada pela nota fiscal e nome pela internet:** ver a [seção 12](#12-nota-fiscal-do-fornecedor-e-nome-pela-internet).

### Fotos dos produtos

O código está em `app/src/fotos.rs`.

- **A foto é opcional.** Um produto sem foto funciona igual em todas as telas.
- **Ao escolher a imagem** (`preparar_foto`):
  - são aceitos JPG, PNG, WebP e BMP, de até 40 MB;
  - fotos de celular que vêm "deitadas" são desviradas (pela orientação gravada no arquivo);
  - a imagem é reduzida para caber em 320 × 320 pixels, mantendo a proporção. Imagens menores ficam do tamanho que vieram;
  - fundo transparente vira branco;
  - o resultado é gravado em JPEG (qualidade 85). Cada foto costuma ocupar de 15 a 40 KB.
- **O arquivo original não é usado depois.** Pode ser apagado ou movido: a foto fica guardada dentro do banco.
- **Só vale ao salvar:** escolher, trocar ou tirar a foto muda só o formulário. A mudança é gravada quando a pessoa clica em **Salvar**.
- **Auditoria:** entra no registro do produto como "foto adicionada", "foto trocada" ou "foto removida". Num produto novo, "com foto".
- **Excluir o produto** apaga a foto dele.
- **No caixa:**
  - se algum produto da lista tem foto, todos os cartões ficam um pouco maiores, para ficarem iguais;
  - nos cartões e na lista da venda, a foto preenche um quadrado e as sobras são cortadas pelo centro;
  - parando o mouse no cartão, a foto aparece inteira e maior.
- **Cópias de segurança, zerar e restaurar:** as fotos vão junto com o banco. "Zerar tudo" apaga as fotos com os produtos. "Zerar movimento" não mexe nelas.
- **Venda:** a venda guarda o nome e o preço do dia, mas **não** guarda a foto. A lista da venda mostra a foto atual do produto.

## 3. Categorias

- A lista é editável pelo administrador em Ajustes (`categorias.rs`, `Dados::criar_categoria` e seguintes). Cada categoria tem **nome** e **cor** (uma das 12 cores claras da paleta).
- **Nome:**
  - os espaços extras são tirados;
  - não pode ser vazio nem ter mais de 30 letras;
  - não pode repetir outra categoria, sem contar maiúsculas e acentos ("pães" = "Pães").
- **Renomear** muda também a categoria de todos os produtos que a usavam.
- **Excluir** só funciona sem produtos ativos na categoria. Também não deixa excluir a última categoria. Produtos inativos que ainda tinham aquele nome passam para a primeira categoria da lista.
- **A ordem da lista** define a ordem dos botões de filtro (Caixa e Produtos), da tabela de produtos e da janela de perdas.
- **Produto novo** começa na primeira categoria da lista.
- **Programa novo** começa com 6 categorias: Pães, Doces e bolos, Salgados, Bebidas, Frios e laticínios, Outros.

## 4. Venda no caixa

### 4.1 Total e desconto (`caixa.rs: total_carrinho`)

- **Subtotal** = soma de (quantidade × preço) de cada item, arredondando cada item.
- **Desconto em R$:** o valor digitado, limitado ao subtotal.
- **Desconto em %:** subtotal × porcentagem ÷ 100, com a porcentagem limitada a 100.
- **Total** = subtotal − desconto.

### 4.2 Limite de desconto (`erro_desconto`)

- Vale só para quem **não** é administrador.
- O limite é `desconto_max_pct` (Ajustes → Desconto no caixa). Num programa novo é **10%**. 0 = sem limite.
- A venda é bloqueada se o desconto passar de subtotal × limite ÷ 100.

### 4.3 Formas de pagamento

- As formas são **Dinheiro, Pix, Débito, Crédito e Fiado**.
- **Uma forma:** o total inteiro vai nela.
- **Dividido** (`partes` na venda):
  - cada forma recebe um valor;
  - a soma precisa ser **igual ao total**, com tolerância de 1 centavo;
  - formas com 0 ou vazias são ignoradas;
  - se sobrar uma forma só, a venda é gravada como pagamento simples.
- Para os cálculos, toda venda é lida como uma lista de partes (`Venda::por_forma`, `Venda::valor_em`). Uma venda simples vira uma parte única com o total.

### 4.4 Troco (`finalizar_venda`)

- Só existe sobre a **parte em dinheiro**.
- O valor recebido não pode ser menor que a parte em dinheiro.
- A venda guarda `recebido = total + troco`. Sem valor digitado, `recebido = total`.

### 4.5 Fiado na venda

- Se houver parte em fiado, o cliente é obrigatório.
- **Limite de crédito:**
  - se o cliente tem limite e a parte em fiado é maior que o que ele ainda pode comprar (limite − saldo), a venda é **bloqueada** para quem não é administrador;
  - o **administrador** consegue vender mesmo assim, e a auditoria anota "acima do limite".
- **Só a parte em fiado** vai para o saldo devedor do cliente.

### 4.6 Ao finalizar (nesta ordem)

1. Valida desconto, partes, troco e fiado. Qualquer erro mostra um aviso e **nada é gravado**.
2. Tira cada item do estoque e guarda o custo do dia no item.
3. Soma a parte em fiado ao saldo do cliente.
4. Registra a venda com o usuário que a fez e anota na auditoria (ação **Venda**).
5. Grava no banco e limpa o caixa: desconto, pagamento, divisão e cliente.

### 4.7 Cancelar venda (`telas.rs: cancelar_venda`)

- A venda é marcada como cancelada (não é apagada) e continua aparecendo riscada.
- Os itens voltam ao estoque e a **parte em fiado** sai do saldo do cliente.
- A auditoria anota a ação **Venda cancelada**, com quem fez a venda original.
- Hoje qualquer usuário pode cancelar. Uma sugestão para o futuro é exigir o administrador.

## 5. Fiado

- **Saldo devedor** (`Cliente.saldo`) é um valor acumulado que fica guardado:
  - sobe com a parte em fiado das vendas;
  - desce com os pagamentos e com o cancelamento de vendas fiado.
- **Pagamento** (`receber_fiado`): o valor precisa ser maior que 0. Entra em `fiado_pagamentos` com a forma (Dinheiro, Pix, Débito ou Crédito).
- **Limite de crédito** (`Cliente.limite`):
  - 0 = sem limite;
  - só o administrador muda, e cada mudança vai para a auditoria;
  - "Pode comprar" = limite − saldo (nunca negativo) (`Cliente::disponivel`).
- **Devendo desde** (`Dados::devendo_desde`):
  1. Junta as compras fiado do cliente (só a parte em fiado de cada venda não cancelada), da mais antiga para a mais nova.
  2. Soma tudo o que o cliente já pagou e usa esse valor para quitar as compras, começando pela mais antiga.
  3. A primeira compra que não fica totalmente paga dá a data "devendo desde".
  4. Sem saldo, ou sem histórico que explique o saldo, não há data.
- **Atrasado:** "devendo desde" há mais de **30 dias** (`DIAS_FIADO_ATRASADO`).
- **Remover cliente:** só com saldo zerado.
- **Cobrança pelo WhatsApp:**
  - a mensagem leva o primeiro nome, o nome da padaria, o saldo e a data "desde";
  - sem telefone com DDD, a mensagem é copiada para colar;
  - a cobrança é anotada na auditoria.

## 6. Encomendas

- **Valor** = soma dos itens + taxa de entrega.
- **Itens** podem ser produtos do cadastro ou digitados à mão (`produto_id` vazio).
- **Para anotar** é preciso: cliente, pelo menos um item, data `dd/mm/aaaa`, hora `hh:mm`, e quantidades e preços válidos.
- **Sinal:** se informado ao anotar, vira um pagamento do tipo **Sinal** (`encomenda_pagamentos`).
- **Receber o restante:**
  - registra um pagamento do tipo **Restante** com o valor que falta (valor − já pago);
  - marca a encomenda como totalmente paga;
  - o valor entra no relatório **no dia em que foi recebido**.
- **Situação:** Pendente → Em produção → Pronta → Entregue, ou Cancelada. "Em aberto" é qualquer situação, menos Entregue e Cancelada.
- **Excluir** apaga a encomenda **e os pagamentos dela**: o sinal some dos relatórios.
- **Encomendas não mexem no estoque.** A produção de encomenda é controlada pela agenda, não pela baixa de estoque.
- **Produção do dia** (`producao_do_dia`):
  - soma os itens das encomendas em aberto daquele dia;
  - produtos do cadastro são juntados pelo número do produto, e itens digitados à mão pelo nome sem acento;
  - a unidade é mantida.
- **Encomendas antigas** (só com texto) viram um item digitado à mão quando são editadas.
- **WhatsApp e PDF:** levam o resumo da encomenda, os valores, a entrega e o endereço. O PDF leva também o telefone e o endereço da padaria.

## 7. Perdas e sobras

- **Motivos:** Sobrou, Estragou ou venceu, Queimou ou caiu, Consumo da equipe.
- **Ao lançar** (`registrar_perda`):
  - a quantidade sai do estoque (se o produto controla estoque);
  - o custo e o preço do dia ficam guardados na perda.
- **Valor da perda:** pelo custo (se houver) e pelo preço de venda (quanto deixou de vender).
- **Desfazer** (`desfazer_perda`): apaga a perda e devolve a quantidade ao estoque, se tinha tirado.

## 8. Caixa (gaveta)

- **Movimentos:**
  - **Fundo de troco** (abertura);
  - **Suprimento** (põe dinheiro);
  - **Sangria** (tira dinheiro).
- **Esperado na gaveta** = fundo + suprimentos − sangrias + vendas em dinheiro + fiado pago em dinheiro + encomendas pagas em dinheiro. As vendas entram só com a parte paga em dinheiro.
- **Contado na gaveta:** a diferença aparece como "Caixa confere", "Sobra R$ X" ou "Falta R$ X". O contado não é gravado: serve só para a conferência na hora.

## 9. Usuários e permissões

| | Administrador | Caixa |
| --- | --- | --- |
| Caixa, Produtos, Encomendas, Fiado, Relatório | Sim | Sim |
| Ajustes e Auditoria | Sim | Não (as abas não aparecem) |
| Desconto acima do limite | Sim | Não |
| Vender fiado acima do limite de crédito | Sim (fica anotado) | Não |
| Mudar o limite de crédito | Sim | Não (só vê) |

- **Usuário para entrar:** sem acento, sem espaço e em minúsculas ("Ana Paula" → `anapaula`) (`normalizar_login`). Não pode repetir entre os usuários ativos.
- **Senha:** pelo menos 4 caracteres.
- **Remover usuário:** o usuário é marcado como inativo. Ninguém remove a si mesmo, e sempre precisa haver pelo menos um administrador.
- **Sair** limpa usuário e senha da tela de entrada. A venda em andamento no caixa continua.

Mais detalhes em [05. Segurança e auditoria](05-seguranca-e-auditoria.md).

## 10. Zerar e restaurar

- **Zerar movimento** apaga vendas, pagamentos de fiado, encomendas e os pagamentos delas, movimentos de caixa e perdas. O saldo de todos os clientes volta a 0. Produtos (com o estoque), clientes, usuários e dados da padaria ficam.
- **Zerar tudo** faz o mesmo e também apaga **produtos e clientes**.
- **Os dois pedem:**
  - a senha de um administrador;
  - que a palavra ZERAR seja digitada;
  - e fazem uma cópia de segurança antes. Se a cópia falhar, nada é apagado.
- **Restaurar uma cópia:**
  - troca os dados pelos da cópia, mas mantém os usuários, o código de recuperação e a auditoria atuais;
  - o contador de números nunca volta para trás;
  - pede a senha do administrador;
  - guarda antes uma cópia da situação atual.

## 11. Programa aberto duas vezes

- Ao abrir, o programa reserva o arquivo `em-uso.trava` na pasta dos dados (`travar_uso`).
- Se outra janela já está aberta, a nova janela fica **só para consulta**: mostra o aviso e não grava nada.

## 12. Nota fiscal do fornecedor e nome pela internet

O código está em `app/src/nfe.rs`.

### 12.1 Leitura do XML (`ler_nfe`)

- Aceita o XML da **NF-e** (com ou sem o envelope `nfeProc`). Se o arquivo não for XML, não for uma NF-e ou não tiver produtos, aparece um aviso e nada muda.
- **Da nota** são lidos:
  - chave de acesso (atributo `Id`, sem o "NFe");
  - número (`nNF`);
  - data de emissão;
  - fornecedor (nome fantasia `xFant` ou, se não houver, a razão social `xNome`);
  - total (`vNF`).
- **De cada item** (`det/prod`) são lidos a descrição, o código do fornecedor, o NCM, a unidade e a quantidade.
- **Código de barras e quantidade:** a nota pode vir em caixas, com o código da caixa. Por isso o programa escolhe, nesta ordem:
  1. o código da **unidade tributável** (`cEANTrib`), com a quantidade e a unidade dela (`qTrib`, `uTrib`), se o código for válido;
  2. senão, o código comercial (`cEAN`), com `qCom` e `uCom`;
  3. senão (por exemplo, "SEM GTIN"), sem código, com `qCom` e `uCom`.
- **Código válido** (`gtin_valido`): 8, 12, 13 ou 14 dígitos, com o dígito verificador certo.
- **Por quilo:** o item é vendido por quilo quando a unidade é `KG`, `KGS` ou `QUILO`.
- **Custo de uma unidade** = (valor dos produtos − desconto + frete + seguro + outras despesas + IPI + ICMS-ST) ÷ quantidade. Os campos são `vProd`, `vDesc`, `vFrete`, `vSeg`, `vOutro`, `vIPI`, `vICMSST`.
- **Nome sugerido** (`nome_bonito`): a descrição da nota com só a primeira letra maiúscula em cada palavra. Palavras com números ficam como estão ("REFRIG COLA 2L PET" vira "Refrig Cola 2L Pet").

### 12.2 Ligação com os produtos (`preparar`)

- **Cada item é ligado** a um produto ativo que tenha o **mesmo código de barras** ou, se não houver, o **mesmo nome** (sem contar maiúsculas e acentos).
- **Itens sem ligação** viram **Cadastrar como novo**, na categoria **Outros** (ou na primeira categoria, se "Outros" não existir).
- **Margem sugerida:** começa em 50%. "Sugerir preços" preenche só os **produtos novos ainda sem preço** e com custo: custo × (1 + margem ÷ 100), arredondado para cima de 10 em 10 centavos.
- **Nota repetida:** se a **chave de acesso** já aparece num registro "Nota fiscal" da auditoria, a janela mostra quando ela foi importada. Mesmo assim, deixa importar de novo, porque pode ser intencional. Importar de novo soma o estoque outra vez.

### 12.3 Importar (`importar`)

**Primeiro, tudo é conferido.** Se qualquer item tiver problema, aparece o aviso e **nada é alterado**:

- quantidade, custo e preço precisam ser números válidos;
- produto novo precisa de nome e de preço de venda;
- o nome de um produto novo não pode ser igual ao de um produto que já existe, nem ao de outro item novo da mesma nota;
- um código de barras não pode pertencer a outro produto, nem aparecer duas vezes na nota para produtos diferentes;
- pelo menos um item precisa estar marcado.

**Depois, a nota é aplicada:**

- **Produto que já existe:**
  - soma a quantidade ao estoque;
  - troca o custo pelo da nota, se "atualizar o custo" estiver marcado (vem marcado);
  - troca o preço, se ele foi mudado na janela;
  - ganha o código da nota, se ainda não tinha código.
- **Produto novo:** é cadastrado com o nome, a categoria, a unidade, o preço, o custo, o código e o estoque da nota. Ele controla estoque e começa com estoque mínimo 0.
- **Auditoria:** fica um registro com o assunto **Nota fiscal**, com o número, o fornecedor, a **chave**, os produtos cadastrados e as entradas. É esse registro que permite avisar quando a mesma nota é aberta de novo.
- A importação **não cria vendas nem pagamentos**. Ela mexe só em produtos e estoque, então não aparece no faturamento do relatório.

### 12.4 Nome e foto pela internet (`buscar_na_internet`)

- **Quando busca:** ao começar o cadastro de um **código de barras novo**, seja pela tela Produtos ou pelo aviso "código não cadastrado" do caixa. A busca também roda pelo botão **Buscar nome e foto na internet**. Num produto já cadastrado, com código válido e sem foto, há o botão **Buscar foto na internet**.
- **Só para códigos válidos**, e nunca no modo de demonstração.
- **Como consulta:** `https://world.openfoodfacts.org/api/v2/product/<código>.json`, em segundo plano. A tela não trava. O limite é de **10 segundos**.
- **Nome montado** (`nome_off`):
  - o nome em português (`product_name_pt`) ou, na falta dele, o nome geral ou a descrição genérica;
  - mais a primeira marca, se ela ainda não estiver no nome;
  - mais a quantidade da embalagem (o sinal ℮ é tirado), se ainda não estiver no nome.
- **Foto** (`foto_off`, `baixar_foto`):
  - é a foto da frente da embalagem (`image_front_url` ou, na falta dela, `image_url`);
  - o endereço só é aceito se for **https** e do próprio Open Food Facts (`openfoodfacts.org` ou um subdomínio dele). Qualquer outro endereço é ignorado;
  - o arquivo baixado tem limite de 8 MB e passa pelo mesmo preparo das fotos escolhidas à mão (reduzir e gravar em JPEG);
  - se a foto falhar por qualquer motivo, o nome é preenchido assim mesmo.
- **Só preenche** se o cadastro ainda estiver no mesmo produto e com o mesmo código. O nome só entra se estiver vazio, e a foto só entra se o formulário estiver sem foto. O que a pessoa já digitou ou escolheu nunca é trocado.
- **A foto só é gravada ao clicar em Salvar**, como qualquer outra foto.
- **Respostas:**
  - achou: "Encontrado na internet: ..." (confira e informe o preço), dizendo quando veio com foto;
  - achou só a foto (produto já cadastrado): "Foto encontrada na internet";
  - não achou: aviso para preencher à mão;
  - sem internet ou erro: aviso para preencher à mão. Nada mais muda.
