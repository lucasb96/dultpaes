# 05. Segurança e auditoria

Como o acesso é controlado e o que fica registrado. Para o dono, para o administrador e para quem for programar.

[Voltar ao documento geral](README.md)

---

## Usuários e permissões

Há dois tipos de usuário:

| Tipo | Pode |
| --- | --- |
| **Administrador** | Tudo: as telas de **Ajustes** e **Auditoria**; dar desconto acima do limite; vender fiado acima do limite de crédito; mudar o limite de crédito; zerar dados; restaurar cópias |
| **Caixa** | Caixa, Produtos, Encomendas, Fiado e Relatório, dentro dos limites definidos pelo administrador |

Regras:

- Sempre existe **pelo menos um administrador**. O último não pode ser removido nem virar "Caixa".
- Ninguém remove o **próprio** usuário.
- Remover um usuário só o **desativa**: o nome continua nas vendas e na auditoria.
- Se o usuário que está usando o programa for removido, ele volta para a tela de entrada.

## Senhas

- **Mínimo de 4 caracteres.** Recomendação: use 6 ou mais e não repita a senha de outros lugares.
- **Como a senha é guardada:** só um **resumo Argon2id** com sal aleatório (`resumo_senha`). A senha em si nunca é gravada. Nem quem abrir o banco consegue lê-la.
- **Conferência:** `senha_confere`, com o mesmo algoritmo. A versão de testes compila o Argon2 otimizado, para a conferência não demorar.
- **Usuário para entrar:** sem acento, espaço ou maiúscula ("Ana Paula" → `anapaula`). Assim, "ANA PAULA" também entra.
- **Na tela de entrada:**
  - aviso de **Caps Lock ligado** (consultado no Windows, `GetKeyState`);
  - opção **Mostrar senha**;
  - ao **Sair**, usuário e senha ficam em branco para a próxima pessoa.
- **Senha errada:** a mensagem é sempre "Usuário ou senha incorretos.", sem dizer qual dos dois está errado. A tentativa vai para a auditoria (ação **Entrada**, sem usuário).
  > O programa **não bloqueia** depois de várias tentativas. Num caixa de padaria isso costuma bastar, mas as tentativas ficam visíveis na auditoria (filtro de usuário "sem usuário").

## Código de recuperação

- É criado junto com o primeiro administrador e **aparece uma vez só**. O administrador gera um código novo em Ajustes, e o anterior deixa de valer.
- **Formato:** `XXXX-XXXX-XXXX`, com 12 letras e números sorteados pelo gerador do sistema. Ficam de fora os caracteres que se confundem (0/O, 1/I/L).
- **Como é guardado:** só o resumo Argon2 (`config.codigo_recuperacao`). Na hora de conferir, traços, espaços e minúsculas são ignorados.
- **Uso:** na tela de entrada, em "Esqueci a senha do administrador", com o código, o usuário do administrador e a senha nova. Depois de usado, o programa gera e mostra um **código novo**.
- **Guarde o código em papel, longe do computador.** Sem ele e sem nenhum administrador que lembre a senha, não há como entrar pelo programa.

## Ações protegidas por senha

Além de entrar no programa, pedem a **senha do administrador de novo**:

- **Zerar dados** (também é preciso digitar `ZERAR`);
- **Restaurar uma cópia**.

As duas fazem uma cópia de segurança antes. Se a cópia falhar, nada é feito.

## Programa aberto duas vezes

Ao abrir, o programa reserva o arquivo `em-uso.trava` na pasta dos dados, sem compartilhamento (`travar_uso`). Uma segunda janela percebe isso e abre **só para consulta**, com um aviso no alto. Assim, duas janelas não gravam uma por cima da outra.

## Auditoria

Tudo o que muda dados é anotado em `auditoria`: data e hora, usuário (o nome **daquele momento**), ação e detalhe em português.

**A auditoria não pode ser apagada pelo programa:**

- nem pela tela;
- nem ao zerar os dados;
- nem ao restaurar uma cópia (a auditoria atual é mantida).

| Ação | Quando é registrada | Exemplo de detalhe |
| --- | --- | --- |
| **Entrada** | Entrar, sair, senha errada | "Tentativa de entrar com senha errada (usuário "maria")" |
| **Venda** | Venda finalizada | "Venda nº 32: R$ 24,00 (Dinheiro R$ 20,00 + Pix R$ 4,00, desconto R$ 1,00): 4 Sonho de creme" |
| **Venda cancelada** | Cancelamento | "Cancelou a venda nº 30 de 07/11/2026 08:35 (R$ 28,00, feita por Lucas): ..." |
| **Produto** | Criar, alterar, excluir produto; pôr, trocar ou tirar a foto | "Alterou Pão francês: preço R$ 16,50 para R$ 16,90; foto adicionada" |
| **Estoque** | Entrada de produção | "Entrada de 40 un em Pão de queijo (estoque agora 69)" |
| **Perda** | Lançar ou desfazer perdas | "Lançou perdas (sobrou): 0,8 kg Pão francês" |
| **Nota fiscal** | Importar o XML da NF-e do fornecedor | "Importou a NF-e nº 1234 de Distribuidora Exemplo (chave 3526…). Cadastrou: …. Entrada em: Leite integral 1L +24 un" |
| **Encomenda** | Anotar, alterar, mudar a situação, receber, excluir | "Encomenda nº 34 de Juliana: Pendente para Em produção" |
| **Fiado** | Cadastrar ou remover cliente, receber, mudar o limite, cobrar pelo WhatsApp | "Limite de crédito de Dona Maria: sem limite para R$ 100,00" |
| **Caixa** | Fundo de troco, suprimento, sangria | "Fundo de troco: R$ 100,00 (Troco do dia)" |
| **Usuários** | Criar, alterar, remover usuário; novo código de recuperação | |
| **Categoria** | Criar, renomear, excluir, mudar a cor e a ordem | "Renomeou a categoria "Salgados" para "Salgados assados" (3 produtos)" |
| **Ajustes** | Dados da padaria, desconto máximo | "Desconto máximo do caixa: 10% para 15%" |
| **Dados** | Zerar dados, restaurar cópia | "Restaurou a cópia de 06/11/2026 (como estava antes ficou em copias\manual-...)" |

Na tela **Auditoria** dá para filtrar por período, usuário, ação e texto, e exportar para Excel.

## Acesso à internet

O DultPães funciona **sem internet**. A internet é usada para uma única coisa: **buscar o nome e a foto de um produto pelo código de barras** no [Open Food Facts](https://world.openfoodfacts.org), uma base de dados gratuita e aberta de alimentos.

| | |
| --- | --- |
| **Quando** | Ao começar o cadastro de um código de barras novo (tela Produtos ou aviso do caixa), ou pelos botões "Buscar nome e foto na internet" e "Buscar foto na internet" |
| **O que é enviado** | Só o **código de barras** do produto, numa consulta HTTPS a `world.openfoodfacts.org`. Se o produto tiver foto, o programa baixa a imagem, também por HTTPS, de um endereço do próprio Open Food Facts. |
| **Identificação** | O programa se apresenta como `DultPaes/<versão> (app de padaria)`. Não envia nome da padaria, usuário, e-mail, valores, vendas nem clientes. |
| **O que volta** | Nome, marca, quantidade da embalagem e a foto da frente. Servem só para **sugerir** o nome e a foto no formulário. Nada é gravado antes de a pessoa clicar em Salvar. |
| **Proteção** | A foto só é baixada de endereços `https` do Open Food Facts, com limite de 8 MB. A imagem é aberta e regravada pelo programa, e não é guardada como veio. |
| **Sem internet** | A consulta desiste em até 10 segundos e mostra "Não deu para consultar a internet agora". Nada mais muda. |
| **Segurança da conexão** | HTTPS com os certificados do próprio Windows |

As fotos do Open Food Facts são enviadas por voluntários e têm licença aberta (Creative Commons). Para usar dentro do programa da padaria isso não traz obrigação nenhuma.

Os dados da padaria nunca saem do computador por esse caminho. O XML de notas fiscais é lido do disco e **não é enviado** a lugar nenhum.

## Limites conhecidos (para decidir no futuro)

| Ponto | Situação atual | Sugestão |
| --- | --- | --- |
| Banco de dados | Sem criptografia: quem tiver acesso ao Windows do usuário consegue abrir o arquivo (as senhas continuam protegidas) | Proteger a conta do Windows com senha e manter o computador da padaria só para o caixa |
| Tentativas de senha | Sem bloqueio | Bloqueio temporário depois de N erros |
| Cancelar venda | Qualquer usuário cancela | Exigir a senha do administrador |
| Auditoria | Protegida no programa, mas não contra quem edita o arquivo do banco | Guardar as cópias também fora do computador (ver [06](06-backup-e-recuperacao.md)) |
