# 06. Backup e recuperação

Onde ficam os dados, as cópias que o programa faz sozinho e o que fazer se algo der errado. Para o dono e para o administrador.

[Voltar ao documento geral](README.md)

---

## Onde ficam os dados

Pasta dos dados: **`%APPDATA%\PadariaFacil`**. Normalmente é `C:\Users\<nome>\AppData\Roaming\PadariaFacil`. Em Ajustes, **Abrir a pasta dos dados** abre essa pasta.

```text
PadariaFacil\
├── padaria.db                     o banco de dados (tudo)
├── em-uso.trava                   avisa que o programa está aberto
├── copias\
│   ├── auto-2026-11-08\padaria.db         cópia automática do dia
│   ├── auto-2026-11-07\padaria.db
│   ├── manual-2026-11-08_14-30-05\padaria.db   cópia feita pela pessoa
│   └── ...
├── padaria.db.problema-AAAA-MM-DD_HH-MM-SS   (só se o banco estragou um dia)
└── formato-antigo-AAAA-MM-DD_HH-MM-SS\       (só se havia dados da versão em JSON)
```

O **programa** fica em outro lugar (`%LOCALAPPDATA%\Programs\DultPaes`). Desinstalar o programa **não apaga** os dados.

## Cópias automáticas

- Antes da **primeira alteração de cada dia**, o programa guarda uma cópia completa do banco em `copias\auto-AAAA-MM-DD`.
- Ficam as **30 cópias automáticas mais recentes**. As mais antigas são apagadas sozinhas.
- A cópia é feita com `VACUUM INTO` do SQLite, que gera uma cópia íntegra mesmo com o banco em uso.

As **fotos dos produtos** ficam dentro do `padaria.db`. Por isso entram em todas as cópias, e não há pasta de fotos para copiar à parte. Com muitas fotos, cada cópia fica um pouco maior: algo como 2 a 4 MB a mais para 100 produtos com foto.

## Cópias manuais

- Em **Ajustes → Fazer cópia de segurança agora** é criada a pasta `copias\manual-AAAA-MM-DD_HH-MM-SS`.
- O programa também faz uma cópia manual sozinho **antes de zerar dados** e **antes de restaurar uma cópia**.
- As cópias manuais **nunca são apagadas** pelo programa.

## Restaurar uma cópia

Em **Ajustes → Restaurar uma cópia**:

1. A lista mostra as cópias da mais nova para a mais antiga. Para cada uma aparecem a data, se foi automática ou manual, o número de vendas e de produtos e a última venda. Cópias estragadas aparecem marcadas.
2. Escolha a cópia, digite **a sua senha** (de administrador) e confirme.
3. O programa:
   - guarda a situação atual como cópia manual (dá para voltar atrás);
   - troca os dados pelos da cópia, mas **mantém** os usuários, o código de recuperação e a auditoria atuais;
   - anota a restauração na auditoria.

O que foi feito **depois** da data da cópia precisa ser lançado de novo.

## Se o banco estragar

Ao abrir, se o SQLite disser que o arquivo está danificado:

1. O arquivo com problema é renomeado para `padaria.db.problema-...` (não é apagado).
2. O programa recupera **a cópia mais recente que consegue ler** (automática ou manual).
3. Um aviso vermelho no alto da tela explica de quando é a cópia. O que foi feito depois dela precisa ser lançado de novo.
4. Se não houver cópia nenhuma, o programa começa com o catálogo de exemplo, e o arquivo estragado continua guardado.

Se o problema for outro (arquivo em uso por outro programa, sem permissão), o programa abre **só para consulta** e não grava nada por cima. Feche e abra de novo.

## Recomendações

1. **Cópia fora do computador** (a mais importante). As cópias automáticas ficam no mesmo disco: se o computador estragar ou for roubado, elas vão junto. Uma vez por semana, copie a pasta `copias` (ou só o `padaria.db`, **com o programa fechado**) para um pen drive ou para uma pasta do OneDrive ou do Google Drive.
2. **Não abra o `padaria.db` em outro programa com o DultPães aberto.**
3. **Guarde o código de recuperação** em papel, longe do computador.
4. Antes de trocar de computador, veja a seção abaixo.

## Levar os dados para outro computador

1. No computador antigo, **feche o DultPães**.
2. Copie o arquivo `padaria.db` (da pasta `%APPDATA%\PadariaFacil`) para um pen drive.
3. No computador novo, instale o DultPães com o `Instalar DultPães.exe` e **abra e feche** o programa uma vez. Isso cria a pasta.
4. Com o programa fechado, cole o `padaria.db` em `%APPDATA%\PadariaFacil`, substituindo o que estiver lá.
5. Abra o programa e entre com o usuário e a senha de sempre.

## Importação da versão antiga (JSON)

Versões bem antigas guardavam os dados em `dados.json` e na pasta `vendas\`. Ao encontrar esses arquivos sem um `padaria.db`, o programa importa tudo para o banco e move os arquivos originais para `formato-antigo-...`. Nada é apagado.
