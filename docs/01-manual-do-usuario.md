# 01. Manual do usuário

Para quem usa o DultPães no balcão e para o administrador. As telas de **Ajustes** e **Auditoria** só aparecem para o administrador.

[Voltar ao documento geral](README.md)

---

## Entrar no programa

1. Digite o **usuário** e a **senha** e aperte **Enter** (ou clique em **Entrar**).
2. Se a senha não entrar, veja se aparece o aviso amarelo **"Caps Lock está ligado"**. A senha diferencia maiúsculas de minúsculas.
3. **Mostrar senha** mostra o que foi digitado, em vez das bolinhas.
4. **Sair** (no alto, à direita) volta para a tela de entrada, com usuário e senha em branco. A venda que estava no caixa continua lá.

**Primeiro acesso:** quando ainda não existe administrador, o programa pede para criar um. Logo depois ele mostra um **código de recuperação**, que aparece uma vez só. Anote num papel e guarde.

**Esqueci a senha do administrador:** clique no link da tela de entrada, digite o código de recuperação e escolha a senha nova.

## Barra de cima

- **Selo vermelho "N produtos com estoque baixo":** clique para ver o que precisa repor.
- **Selo amarelo "N encomendas para hoje":** clique para ver as encomendas do dia.
- Nome de quem está usando, botão **Sair**, data e hora.
- **F11** liga e desliga a tela cheia.

---

## Caixa (vendas no balcão)

### Pôr produtos na venda

- **Clique no cartão do produto.** Os botões de categoria (Todos, Pães...) filtram os cartões.
- **Fotos:** produtos com foto mostram a foto no cartão. Parando o mouse em cima do cartão, a foto aparece maior. Depois de posto na venda (pelo clique ou pelo leitor), o item aparece na lista com a foto ao lado, para conferir se é o produto certo.
- **Busca:** digite parte do nome (pode ser sem acento) e aperte **Enter** para pôr o primeiro da lista.
- **Leitor de código de barras:** é só passar o produto. Se nenhum campo estiver selecionado, a leitura vai sozinha para a busca. Se o código não estiver cadastrado, o programa avisa e oferece cadastrar.
- **Quantidade:** digite antes de clicar no produto (ex.: 6) para pôr várias unidades de uma vez.
- **Produtos por quilo** (pão francês, frios): ao clicar, o programa pede o peso.
  - `0,350` ou `0,35` = 350 gramas
  - `350` = 350 gramas (números a partir de 30 são lidos como gramas)
  - `350 g` e `0,35 kg` também valem
  - **Enter** confirma e **Esc** cancela.
- Na lista da venda: **−** e **+** mudam a quantidade, e **✖** tira o item. **Limpar** esvazia a venda.

### Desconto

- Digite o valor e escolha **R$** (em reais) ou **%** (porcentagem do subtotal).
- Quem não é administrador tem um limite de desconto (10% no começo; o administrador muda em Ajustes). Acima dele, aparece um aviso vermelho e a venda não é finalizada.

### Forma de pagamento

- **Uma forma:** escolha Dinheiro, Pix, Débito, Crédito ou Fiado.
  - **Dinheiro:** digite o **valor recebido** para ver o troco.
  - **Pix, Débito, Crédito:** confirme na maquininha ou no Pix antes de finalizar.
  - **Fiado:** escolha o cliente. A lista mostra quanto cada cliente deve e quanto ainda pode comprar (se tiver limite).
- **Dividir em mais formas** (link azul): aparece um campo para cada forma.
  - Digite quanto vai em cada uma. O botão **resto** preenche com o que falta.
  - A linha embaixo diz se a soma confere com o total ("falta R$ X", "passou R$ X" ou "confere").
  - Com parte em dinheiro, digite o **recebido em dinheiro** para ver o troco.
  - Com parte em fiado, escolha o cliente.
  - **Uma forma só** volta ao normal.

### Finalizar

- **Finalizar venda** ou **F2**. Aparece o aviso verde com o número da venda (e o troco).
- Se algo estiver faltando (cliente do fiado, soma diferente do total, desconto acima do limite, limite de crédito do cliente), o aviso vermelho explica o que é.

---

## Produtos

- **Clique no nome** de um produto para editar no painel da direita: nome, código de barras, categoria, vendido por unidade ou por quilo, preço, custo, se controla estoque, estoque atual e mínimo.
- O **lucro e a margem** aparecem embaixo do custo, enquanto você digita.
- **Novo** limpa o formulário para cadastrar outro produto. **Excluir** tira o produto da venda (o histórico das vendas antigas continua).
- **Buscar nome ou bipar código:** filtra a lista. Com o leitor, **Enter** abre o produto daquele código ou, se o código for novo, começa o cadastro já com ele.
- **Nome e foto pela internet:** ao começar o cadastro de um código de barras novo, o programa procura o produto no **Open Food Facts** (base gratuita de alimentos) e preenche sozinho o nome e a foto da embalagem. Confira e informe o preço. Se não achar, ou se estiver sem internet, é só digitar. O botão **Buscar nome e foto na internet**, embaixo do código, faz a busca de novo.
- **Categorias e Só estoque baixo:** os botões acima da tabela filtram por categoria; **Só estoque baixo** mostra só o que precisa repor (selo vermelho **Repor**).
- **Entrada de estoque / produção:** com o produto aberto, digite a quantidade que saiu do forno ou chegou do fornecedor e clique em **Lançar entrada**.
- **Foto (opcional):** no cadastro, embaixo do estoque.
  1. Clique em **Escolher foto…** e escolha uma imagem do computador (JPG, PNG, WebP ou BMP). Pode ser uma foto tirada com o celular e passada para o computador.
  2. A foto aparece na prévia. Clique em **Salvar** para gravar.
  3. Para mudar, use **Trocar foto…**. Para ficar sem foto, **Tirar a foto** e depois **Salvar**.
  4. Num produto já cadastrado, com código de barras e sem foto, aparece também **Buscar foto na internet**, que procura a foto da embalagem no Open Food Facts. Costuma achar produtos industrializados (refrigerante, leite, biscoito). Para pães e doces feitos na padaria, use uma foto sua.

  A foto aparece no caixa: no cartão do produto e na lista da venda. Produtos sem foto continuam funcionando como antes.

- **Perdas e sobras:** abre uma janela para lançar o que saiu do estoque sem ser vendido.
  1. Escolha o motivo: Sobrou, Estragou ou venceu, Queimou ou caiu, Consumo da equipe.
  2. Digite a quantidade em cada produto.
  3. Clique em **Registrar perdas**.

  Embaixo ficam as perdas lançadas hoje, com **Desfazer** para corrigir enganos.

- **Importar nota:** cadastra e dá entrada no estoque a partir do **XML da nota fiscal (NF-e)** do fornecedor (o arquivo que vem por e-mail ou que se baixa no portal do fornecedor).
  1. Clique em **Importar nota** e escolha o arquivo `.xml`.
  2. Confira os itens. Cada um já vem ligado a um produto seu quando o código de barras ou o nome batem; os outros aparecem como **Cadastrar como novo**, com nome, categoria e custo preenchidos.
  3. Se um item é um produto que você já tem com outro nome ("REFRIG COLA 2L" = "Refrigerante 2L"), escolha-o na coluna **No DultPães**. Se ele ainda não tinha código, passa a ter o da nota.
  4. Informe o **preço de venda** dos novos, ou use **Sugerir preços** (custo + a margem, arredondado para cima de 10 em 10 centavos).
  5. Clique em **Importar**.

  O custo de cada item já inclui desconto, frete, IPI e ST da nota. Quando a nota vem em caixas, o programa usa a quantidade de unidades, se a nota informar; se não, corrija a **Entrada** e o **Custo un.** antes de importar. Desmarque um item para pular. Se a mesma nota for aberta de novo, aparece um aviso em vermelho (importar outra vez soma o estoque de novo).

Itens feitos na hora (café, pão na chapa) podem ficar **sem controle de estoque**: são vendidos sem contagem.

---

## Encomendas

### Anotar uma encomenda (painel da direita)

1. **Cliente**, **telefone** (com DDD, para o WhatsApp), **data e hora de entrega**.
2. **Endereço:** deixe vazio se o cliente vai retirar na padaria.
3. **Itens:** busque um produto do cadastro ou digite um item à mão (nome, quantidade, preço), por exemplo "Bolo personalizado".
4. **Observações:** o que escrever no bolo, vela etc.
5. **Taxa de entrega**, **sinal pago** e a forma do sinal.
6. Clique em **Anotar encomenda**. Aparece uma faixa com **Gerar PDF** e **Enviar pelo WhatsApp**.

### Lista de encomendas

- Filtros: **Em aberto**, **Para hoje**, **Todas** e **Agenda e produção**.
- Cada cartão mostra:
  - o pedido e as observações;
  - a entrega (em vermelho se for hoje ou se estiver atrasada) e o endereço;
  - os valores.
- **Situação:** Pendente, Em produção, Pronta, Entregue ou Cancelada.
- **Receber R$ X:** recebe o que falta e pergunta a forma de pagamento.
- **WhatsApp:** abre a conversa com o resumo da encomenda já escrito. Sem DDD, a mensagem é copiada para colar.
- **PDF:** gera o pedido em PDF para mandar ao cliente.
- **Editar** e **Excluir** (pede confirmação; o sinal pago sai do relatório).

### Agenda e produção

- Mostra a **semana** ou o **mês**, com as setas para avançar e voltar.
- Em cada dia aparece **"Produzir:"** com a soma de tudo o que precisa ser feito para as encomendas daquele dia.

---

## Fiado

- **Novo cliente:** nome e telefone, depois **Cadastrar**.
- **No topo:** total a receber, clientes devendo e clientes atrasados (há mais de 30 dias).
- **Busca** por nome ou telefone. **Só atrasados** filtra.
- **A lista** mostra quanto cada um deve e **há quanto tempo**. A etiqueta vermelha **Atrasado** marca quem deve há mais de 30 dias, e "acima do limite" aparece quando o cliente passou do limite de crédito.

### Conta do cliente (painel da direita)

- **Saldo devedor** e **"Devendo desde"**.
- **Cobrar pelo WhatsApp:** abre a conversa com um lembrete educado, com o valor e desde quando o cliente deve.
- **Limite de crédito:** só o administrador muda. Vazio = sem limite. Embaixo aparece quanto o cliente ainda pode comprar.
- **Receber pagamento:**
  1. Digite o valor (ou clique em **Tudo** para a conta inteira).
  2. Escolha a forma de pagamento.
  3. Clique em **Receber pagamento**.
- **Remover cliente:** só aparece quando o saldo está zerado.
- **Histórico:** compras (+) e pagamentos (−).

---

## Relatório

- **Dia, Semana, Mês ou Escolher datas**, com as setas e o calendário para mudar o período.
- **Indicadores:**
  - faturamento, número de vendas e ticket médio, com a comparação com o período anterior (ex.: "+12% vs sáb. passado");
  - recebido de fiado e encomendas;
  - lucro bruto;
  - média por dia (quando o período tem mais de um dia).
- **Vendas por hora:** o gráfico mostra o horário de pico. Passe o mouse numa barra para ver o valor e o número de vendas.
- **Por forma de pagamento** e **mais vendidos** (ordenar por faturamento ou por lucro).
- **Dinheiro na gaveta:**
  - **Lançar movimento:** fundo de troco, suprimento ou sangria.
  - **Contado na gaveta:** digite o que foi contado no fim do dia. O programa mostra a diferença em relação ao esperado.
- **Vendas do dia:** lista com **Cancelar**. Cancelar devolve os itens ao estoque e tira a parte em fiado da conta do cliente.
- **Exportar PDF** e **Exportar Excel** (ver [08. Relatórios e exportação](08-relatorios-e-exportacao.md)).

---

## Ajustes (administrador)

- **Nome, telefone e endereço da padaria:** aparecem no topo, nos relatórios e no PDF das encomendas.
- **Seus dados:** mostra onde o banco está guardado. Também tem **Fazer cópia de segurança agora** e **Abrir a pasta dos dados**.
- **Usuários:** criar, editar ou remover; tipo Caixa ou Administrador.
  - Ninguém remove o próprio usuário.
  - Sempre precisa existir pelo menos um administrador.
- **Código de recuperação:** gera um código novo, e o antigo deixa de valer.
- **Categorias de produtos:**
  - criar, escolher a cor do cartão, renomear (os produtos acompanham), mudar a ordem com Subir e Descer;
  - excluir, só quando a categoria não tem produtos.
- **Desconto no caixa:** o máximo, em %, para quem não é administrador. Vazio = sem limite.
- **Zerar dados:**
  - *Zerar movimento* apaga vendas, encomendas, fiado, caixa e perdas.
  - *Zerar tudo* apaga também produtos e clientes.
  - Pede a senha e que você digite ZERAR. Antes de apagar, o programa faz uma cópia de segurança.
- **Restaurar uma cópia:** escolha uma cópia da lista e confirme com a sua senha. A situação de antes também fica guardada como cópia.

## Auditoria (administrador)

- Lista tudo o que foi feito: data e hora, usuário, ação e detalhe.
- Filtros: período (Hoje, 7 dias, 30 dias ou datas), usuário, ação e busca no texto.
- **Exportar Excel** salva a lista filtrada.
- Os registros não podem ser apagados.

---

## Atalhos de teclado

| Tecla | Onde | O que faz |
| --- | --- | --- |
| **F2** | Caixa | Finaliza a venda |
| **Enter** | Busca do caixa | Põe o produto encontrado (ou o do código lido) |
| **Enter** | Peso | Confirma o peso |
| **Esc** | Peso | Cancela |
| **Enter** | Usuário e senha | Passa para a senha / entra |
| **F11** | Qualquer tela | Liga e desliga a tela cheia |

## Dúvidas comuns

**"O DultPães já está aberto em outra janela."**
O programa só pode ficar aberto uma vez, para uma janela não apagar o que a outra gravou. A segunda janela só mostra os dados. Use a primeira.

**O leitor de código de barras não põe o produto.**
Veja se o código está cadastrado no produto (campo Código). Clique fora de qualquer campo e passe o leitor de novo.

**A venda fiado não passa.**
O cliente pode ter chegado ao limite de crédito. O aviso mostra quanto ele ainda pode comprar. O administrador consegue liberar.

**O relatório não bate com a gaveta.**
Confira se o fundo de troco, os suprimentos e as sangrias do dia foram lançados. Vendas pagas em parte no dinheiro entram só com a parte em dinheiro.

**Apareceu um aviso vermelho no alto da tela ao abrir.**
É um aviso importante sobre os dados (por exemplo, o banco foi recuperado de uma cópia). Veja [06. Backup e recuperação](06-backup-e-recuperacao.md).
