# 09. Histórico de mudanças

O que mudou em cada etapa, da mais recente para a mais antiga. Ao entregar uma versão nova, acrescente uma seção no topo (veja a lista em [07](07-instalacao-e-compilacao.md#lista-para-entregar-uma-versão-nova)).

[Voltar ao documento geral](README.md)

---

## 12/11/2026: versão 0.3.1, versão no título da janela

- O título da janela mostra a versão: "DultPães — Caixa e Gestão — versão 0.3.1". O número vem do `app/Cargo.toml` e acompanha sozinho as próximas versões.

## 11/11/2026: versão 0.3.0, fotos dos produtos

- **Foto opcional no cadastro de produto:** escolher, trocar ou tirar. Aceita JPG, PNG, WebP e BMP. A foto é reduzida e guardada dentro do banco, então entra nas cópias de segurança.
  - Banco: tabela nova `produto_fotos`.
- **No caixa:** a foto aparece no cartão do produto, maior ao parar o mouse em cima, e na lista da venda ao lado de cada item.
- **Foto pela internet:** ao cadastrar um código de barras novo, a foto da embalagem vem do Open Food Facts junto com o nome. Em produtos já cadastrados, há o botão "Buscar foto na internet".
- O cadastro de produto ganhou rolagem, para caber em telas baixas.
- Dependências: a biblioteca `image` passou a abrir também JPEG, WebP e BMP.
- Testes novos: preparar a foto e gravar, trocar, tirar, copiar e restaurar no banco.

## 09/11/2026: versão 0.2.0, importar nota fiscal e nome pela internet

- Documentação atualizada:
  - regras da importação e da busca do nome ([02](02-regras-de-negocio.md#12-nota-fiscal-do-fornecedor-e-nome-pela-internet));
  - onde a importação grava e a consulta de notas importadas ([03](03-banco-de-dados.md#importação-de-nota-fiscal));
  - o que é enviado para a internet ([05](05-seguranca-e-auditoria.md#acesso-à-internet));
  - tarefas em segundo plano ([04](04-arquitetura-do-codigo.md#tarefas-em-segundo-plano));
  - os dois READMEs.

- **Produtos → Importar nota:** lê o XML da NF-e do fornecedor, liga os itens aos produtos existentes (pelo código de barras ou pelo nome), cadastra os novos e dá entrada no estoque, com o custo da nota (desconto, frete, IPI e ST rateados). Usa o código e a quantidade da unidade quando a nota vem em caixas. Avisa se a nota já foi importada.
  - Auditoria: assunto novo **Nota fiscal**, com a chave da nota.
- **Código de barras novo:** o nome é buscado no **Open Food Facts** e preenchido sozinho (também ao cadastrar pelo caixa).
- "Só estoque baixo" passou para a linha das categorias.
- Dependências novas: `roxmltree` e `ureq`. Opção de captura `--nfe`.

## 08/11/2026: documentação

- Pasta `docs/` com o documento geral e nove documentos: manual, regras, banco, arquitetura, segurança, backup, instalação, relatórios e este histórico.

## 08/11/2026: pagamento dividido, desconto, fiado, relatório e instalador

- **Pagamento em mais de uma forma** no caixa, com o botão "resto", conferência da soma, troco sobre a parte em dinheiro e fiado sobre a parte em fiado.
  - Banco: coluna nova `vendas.partes`.
- **Desconto em R$ ou %.** **Limite de desconto** para quem não é administrador (10% no começo), configurável em Ajustes.
  - Banco: configuração `desconto_max_pct`.
- **Fiado:**
  - **limite de crédito** por cliente (banco: coluna nova `clientes.limite`);
  - "devendo desde" e contas **atrasadas** (mais de 30 dias), com etiqueta, indicador e o filtro "Só atrasados";
  - **Cobrar pelo WhatsApp**.
- **Relatório:**
  - comparação com o período anterior (mesmo dia da semana passada, semana, mês, datas);
  - **gráfico de vendas por hora**, com o horário de pico.
- **Instalador** (`Instalar DultPães.exe`): atalhos na Área de Trabalho e no Menu Iniciar, item em "Aplicativos instalados", atualização sem perder dados, desinstalador.
- O programa ficou menor (de 22 MB para 17 MB), sem informações de depuração.
- Testes novos: pagamento dividido, limite e "devendo desde"; abrir um banco do formato anterior; criação de atalho com acento.

## 07/11/2026: categorias editáveis

- **Ajustes → Categorias de produtos:** criar, renomear (os produtos acompanham), escolher a cor do cartão no caixa (12 cores claras), mudar a ordem, excluir (só sem produtos).
  - Banco: configuração `categorias`.

## 07/11/2026: revisão de interface e tela de entrada

- **Tela de entrada maior:**
  - cartão centralizado, logo e campos maiores;
  - "Mostrar senha";
  - aviso de **Caps Lock**;
  - recados em faixa colorida.
- **Ao sair**, usuário e senha ficam em branco.
- **Em todo o programa:**
  - campos de texto com folga interna;
  - botões mais altos;
  - barras de rolagem visíveis;
  - selos arredondados no topo;
  - avisos com sombra;
  - **ícones no menu lateral**.
- **Encomendas:** cartão reorganizado (o telefone não fica mais escondido, valores numa linha, ações noutra).
- **Fiado:** indicadores no topo, busca por nome ou telefone, tabela na largura toda.
- **Produtos:** filtro por categoria.
- **Caixa:** botões de pagamento dentro do painel; a lista de itens encolhe para o pagamento caber.

## Até 07/11/2026: versão inicial

- Caixa com produtos por unidade e por quilo, leitor de código de barras, desconto, formas de pagamento, fiado e F2 para finalizar.
- Produtos com custo, margem, estoque, estoque mínimo, entrada de produção, perdas e sobras.
- Encomendas com itens, sinal, taxa de entrega, endereço, situação, agenda e produção do dia, PDF e WhatsApp.
- Fiado com contas, pagamentos e histórico.
- Relatório por dia, semana, mês ou datas, com a conferência da gaveta, o lucro, as perdas, PDF e Excel.
- Usuários (administrador e caixa) com senha Argon2, código de recuperação e auditoria.
- Banco SQLite com gravação incremental, cópias automáticas diárias, restauração, recuperação de banco danificado e importação do formato antigo (JSON).
- Programa aberto só uma vez (trava de uso). Tela cheia com F11.
