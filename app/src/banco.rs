//! Banco de dados SQLite: o arquivo `padaria.db` na pasta dos dados.
//!
//! - Cada coisa tem a sua tabela (produtos, vendas, venda_itens, encomendas...), com nomes
//!   em português, para dar para abrir o arquivo em programas como o "DB Browser for SQLite".
//! - A cada alteração, só o que mudou é gravado, dentro de uma transação: ou grava tudo,
//!   ou nada (uma queda de energia no meio não deixa o banco pela metade).
//! - Antes da primeira alteração do dia, uma cópia do banco vai para `copias\auto-AAAA-MM-DD`.
//! - Na primeira vez, os arquivos do formato antigo (dados.json e a pasta vendas) são
//!   importados e guardados na pasta `formato-antigo-...`, sem apagar nada.

use crate::modelo::*;
use chrono::{Local, NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, ErrorCode, Transaction};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Nome do arquivo do banco de dados.
pub const ARQUIVO: &str = "padaria.db";

/// Quantas cópias automáticas diárias ficam guardadas.
const COPIAS_AUTOMATICAS: usize = 30;

const FMT_DH: &str = "%Y-%m-%d %H:%M:%S";
const FMT_D: &str = "%Y-%m-%d";

/// Marca de cada linha já gravada: (tabela, id) para resumo do conteúdo.
pub type Gravado = HashMap<(&'static str, u32), u64>;

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS config (
    chave TEXT PRIMARY KEY,
    valor TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS produtos (
    id INTEGER PRIMARY KEY, nome TEXT NOT NULL, categoria TEXT NOT NULL,
    unidade TEXT NOT NULL, preco REAL NOT NULL, custo REAL NOT NULL,
    estoque REAL NOT NULL, estoque_minimo REAL NOT NULL,
    controla_estoque INTEGER NOT NULL, ativo INTEGER NOT NULL, codigo TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS produto_fotos (
    produto_id INTEGER PRIMARY KEY, imagem BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS clientes (
    id INTEGER PRIMARY KEY, nome TEXT NOT NULL, telefone TEXT NOT NULL,
    saldo_devedor REAL NOT NULL, limite REAL NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS fiado_pagamentos (
    id INTEGER PRIMARY KEY, cliente_id INTEGER NOT NULL, quando TEXT NOT NULL,
    valor REAL NOT NULL, forma TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS encomendas (
    id INTEGER PRIMARY KEY, cliente TEXT NOT NULL, telefone TEXT NOT NULL,
    observacoes TEXT NOT NULL, entrega TEXT NOT NULL, hora TEXT NOT NULL,
    valor REAL NOT NULL, pago REAL NOT NULL, situacao TEXT NOT NULL,
    criada TEXT NOT NULL, endereco TEXT NOT NULL, taxa_entrega REAL NOT NULL);
CREATE TABLE IF NOT EXISTS encomenda_itens (
    encomenda_id INTEGER NOT NULL, ordem INTEGER NOT NULL, produto_id INTEGER,
    nome TEXT NOT NULL, unidade TEXT NOT NULL, qtd REAL NOT NULL,
    preco_unit REAL NOT NULL, PRIMARY KEY (encomenda_id, ordem));
CREATE TABLE IF NOT EXISTS encomenda_pagamentos (
    id INTEGER PRIMARY KEY, encomenda_id INTEGER NOT NULL, quando TEXT NOT NULL,
    valor REAL NOT NULL, forma TEXT NOT NULL, tipo TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS caixa_movimentos (
    id INTEGER PRIMARY KEY, quando TEXT NOT NULL, tipo TEXT NOT NULL,
    valor REAL NOT NULL, observacao TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS perdas (
    id INTEGER PRIMARY KEY, quando TEXT NOT NULL, produto_id INTEGER NOT NULL,
    nome TEXT NOT NULL, unidade TEXT NOT NULL, qtd REAL NOT NULL, custo_unit REAL,
    preco_unit REAL NOT NULL, motivo TEXT NOT NULL, baixou_estoque INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS vendas (
    id INTEGER PRIMARY KEY, quando TEXT NOT NULL, desconto REAL NOT NULL,
    total REAL NOT NULL, pagamento TEXT NOT NULL, recebido REAL NOT NULL,
    cliente_id INTEGER, cancelada INTEGER NOT NULL, usuario_id INTEGER,
    partes TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS venda_itens (
    venda_id INTEGER NOT NULL, ordem INTEGER NOT NULL, produto_id INTEGER NOT NULL,
    nome TEXT NOT NULL, unidade TEXT NOT NULL, qtd REAL NOT NULL,
    preco_unit REAL NOT NULL, custo_unit REAL, PRIMARY KEY (venda_id, ordem));
CREATE TABLE IF NOT EXISTS usuarios (
    id INTEGER PRIMARY KEY, nome TEXT NOT NULL, login TEXT NOT NULL,
    senha_resumo TEXT NOT NULL, admin INTEGER NOT NULL, ativo INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS auditoria (
    id INTEGER PRIMARY KEY, quando TEXT NOT NULL, usuario_id INTEGER,
    usuario TEXT NOT NULL, acao TEXT NOT NULL, detalhe TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS auditoria_quando ON auditoria(quando);
CREATE INDEX IF NOT EXISTS vendas_quando ON vendas(quando);
CREATE INDEX IF NOT EXISTS perdas_quando ON perdas(quando);
";

// ----------------------------------------------------------------------
// Conversões
// ----------------------------------------------------------------------

/// Texto de um valor fixo (unidade, forma de pagamento...): "Kg", "Pix", "EmProducao".
fn txt<T: Serialize>(x: &T) -> String {
    serde_json::to_value(x)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

fn falha_conv(e: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn de_txt<T: DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(s)).map_err(falha_conv)
}

fn dh(q: NaiveDateTime) -> String {
    q.format(FMT_DH).to_string()
}

fn ler_dh(s: String) -> rusqlite::Result<NaiveDateTime> {
    NaiveDateTime::parse_from_str(&s, FMT_DH).map_err(falha_conv)
}

fn ler_d(s: String) -> rusqlite::Result<NaiveDate> {
    NaiveDate::parse_from_str(&s, FMT_D).map_err(falha_conv)
}

/// Resumo do conteúdo de uma linha, para saber se ela mudou desde a última gravação.
fn marca<T: Serialize>(x: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_vec(x).unwrap_or_default().hash(&mut h);
    h.finish()
}

// ----------------------------------------------------------------------
// Abrir
// ----------------------------------------------------------------------

fn abrir(caminho: &Path) -> rusqlite::Result<Connection> {
    let con = Connection::open(caminho)?;
    con.busy_timeout(std::time::Duration::from_secs(5))?;
    // Um arquivo só (sem arquivos extras ao lado) e gravação garantida no disco.
    con.pragma_update(None, "journal_mode", "DELETE")?;
    con.pragma_update(None, "synchronous", "FULL")?;
    atualizar_esquema(&con)?;
    Ok(con)
}

/// Cria as tabelas que faltam e acrescenta as colunas novas a um banco de uma versão anterior.
fn atualizar_esquema(con: &Connection) -> rusqlite::Result<()> {
    con.execute_batch(ESQUEMA)?;
    let tem: i64 = con.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('vendas') WHERE name = 'usuario_id'",
        [],
        |r| r.get(0),
    )?;
    if tem == 0 {
        con.execute_batch("ALTER TABLE vendas ADD COLUMN usuario_id INTEGER")?;
    }
    // Colunas novas (bancos de versões anteriores não têm).
    for (tabela, coluna, tipo) in [
        ("vendas", "partes", "TEXT NOT NULL DEFAULT ''"),
        ("clientes", "limite", "REAL NOT NULL DEFAULT 0"),
    ] {
        let tem: i64 = con.query_row(
            &format!("SELECT COUNT(*) FROM pragma_table_info('{tabela}') WHERE name = '{coluna}'"),
            [],
            |r| r.get(0),
        )?;
        if tem == 0 {
            con.execute_batch(&format!("ALTER TABLE {tabela} ADD COLUMN {coluna} {tipo}"))?;
        }
    }
    con.pragma_update(None, "user_version", 2)?;
    Ok(())
}

/// Por que o banco não pôde ser lido.
pub enum Falha {
    /// O arquivo está estragado: vale recuperar uma cópia.
    Danificado,
    /// Outro problema (arquivo em uso, sem permissão...): melhor não gravar nada por cima.
    Outro(String),
}

fn classificar(e: rusqlite::Error) -> Falha {
    match &e {
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) =>
        {
            Falha::Danificado
        }
        _ => Falha::Outro(e.to_string()),
    }
}

// ----------------------------------------------------------------------
// Ler
// ----------------------------------------------------------------------

/// Lê todo o banco. As linhas lidas ficam marcadas como já gravadas.
pub fn ler(caminho: &Path) -> Result<Dados, Falha> {
    let con = Connection::open(caminho).map_err(classificar)?;
    con.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(classificar)?;
    let verif: String = con
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(classificar)?;
    if verif != "ok" {
        return Err(Falha::Danificado);
    }
    atualizar_esquema(&con).map_err(classificar)?;
    ler_tudo(&con).map_err(classificar)
}

fn ler_tudo(con: &Connection) -> rusqlite::Result<Dados> {
    let mut d = Dados::default();

    let mut st = con.prepare("SELECT chave, valor FROM config")?;
    let config: HashMap<String, String> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some(v) = config.get("nome_padaria") {
        d.nome_padaria = v.clone();
    }
    d.telefone_padaria = config.get("telefone_padaria").cloned().unwrap_or_default();
    d.endereco_padaria = config.get("endereco_padaria").cloned().unwrap_or_default();
    d.proximo_id = config
        .get("proximo_id")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    d.recuperacao = config.get("codigo_recuperacao").cloned().unwrap_or_default();
    if let Some(v) = config.get("desconto_max_pct").and_then(|v| v.parse().ok()) {
        d.desconto_max_pct = v;
    }
    // Categorias (lista com nome e cor). Sem a chave (banco antigo): as que vêm prontas.
    if let Some(cats) = config
        .get("categorias")
        .and_then(|v| serde_json::from_str::<Vec<Categoria>>(v).ok())
        .filter(|c| !c.is_empty())
    {
        d.categorias = cats;
    }

    let mut st = con.prepare(
        "SELECT id, nome, login, senha_resumo, admin, ativo FROM usuarios ORDER BY id",
    )?;
    d.usuarios = st
        .query_map([], |r| {
            Ok(Usuario {
                id: r.get(0)?,
                nome: r.get(1)?,
                login: r.get(2)?,
                senha: r.get(3)?,
                admin: r.get(4)?,
                ativo: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut st = con.prepare(
        "SELECT id, nome, categoria, unidade, preco, custo, estoque, estoque_minimo,
                controla_estoque, ativo, codigo FROM produtos ORDER BY id",
    )?;
    d.produtos = st
        .query_map([], |r| {
            Ok(Produto {
                id: r.get(0)?,
                nome: r.get(1)?,
                categoria: r.get(2)?,
                unidade: de_txt(r.get(3)?)?,
                preco: r.get(4)?,
                custo: r.get(5)?,
                estoque: r.get(6)?,
                estoque_min: r.get(7)?,
                controla_estoque: r.get(8)?,
                ativo: r.get(9)?,
                codigo: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut st = con.prepare("SELECT produto_id, imagem FROM produto_fotos")?;
    d.fotos = st
        .query_map([], |r| Ok((r.get::<_, u32>(0)?, std::sync::Arc::new(r.get::<_, Vec<u8>>(1)?))))?
        .collect::<rusqlite::Result<_>>()?;

    let mut st =
        con.prepare("SELECT id, nome, telefone, saldo_devedor, limite FROM clientes ORDER BY id")?;
    d.clientes = st
        .query_map([], |r| {
            Ok(Cliente {
                id: r.get(0)?,
                nome: r.get(1)?,
                telefone: r.get(2)?,
                saldo: r.get(3)?,
                limite: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut st = con.prepare(
        "SELECT id, cliente_id, quando, valor, forma FROM fiado_pagamentos ORDER BY id",
    )?;
    d.recebimentos = st
        .query_map([], |r| {
            Ok(Recebimento {
                id: r.get(0)?,
                cliente_id: r.get(1)?,
                quando: ler_dh(r.get(2)?)?,
                valor: r.get(3)?,
                forma: de_txt(r.get(4)?)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut itens_enc: HashMap<u32, Vec<ItemEncomenda>> = HashMap::new();
    let mut st = con.prepare(
        "SELECT encomenda_id, produto_id, nome, unidade, qtd, preco_unit
         FROM encomenda_itens ORDER BY encomenda_id, ordem",
    )?;
    for x in st.query_map([], |r| {
        Ok((
            r.get::<_, u32>(0)?,
            ItemEncomenda {
                produto_id: r.get(1)?,
                nome: r.get(2)?,
                unidade: de_txt(r.get(3)?)?,
                qtd: r.get(4)?,
                preco_unit: r.get(5)?,
            },
        ))
    })? {
        let (id, it) = x?;
        itens_enc.entry(id).or_default().push(it);
    }
    let mut st = con.prepare(
        "SELECT id, cliente, telefone, observacoes, entrega, hora, valor, pago, situacao,
                criada, endereco, taxa_entrega FROM encomendas ORDER BY id",
    )?;
    d.encomendas = st
        .query_map([], |r| {
            let id: u32 = r.get(0)?;
            Ok(Encomenda {
                id,
                cliente: r.get(1)?,
                telefone: r.get(2)?,
                descricao: r.get(3)?,
                entrega: ler_d(r.get(4)?)?,
                hora: r.get(5)?,
                valor: r.get(6)?,
                sinal: r.get(7)?,
                status: de_txt(r.get(8)?)?,
                criada: ler_dh(r.get(9)?)?,
                itens: Vec::new(),
                endereco: r.get(10)?,
                taxa_entrega: r.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for e in &mut d.encomendas {
        e.itens = itens_enc.remove(&e.id).unwrap_or_default();
    }

    let mut st = con.prepare(
        "SELECT id, encomenda_id, quando, valor, forma, tipo FROM encomenda_pagamentos ORDER BY id",
    )?;
    d.pag_encomendas = st
        .query_map([], |r| {
            Ok(PagEncomenda {
                id: r.get(0)?,
                encomenda_id: r.get(1)?,
                quando: ler_dh(r.get(2)?)?,
                valor: r.get(3)?,
                forma: de_txt(r.get(4)?)?,
                tipo: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut st = con.prepare(
        "SELECT id, quando, tipo, valor, observacao FROM caixa_movimentos ORDER BY id",
    )?;
    d.movimentos = st
        .query_map([], |r| {
            Ok(MovCaixa {
                id: r.get(0)?,
                quando: ler_dh(r.get(1)?)?,
                tipo: de_txt(r.get(2)?)?,
                valor: r.get(3)?,
                obs: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut st = con.prepare(
        "SELECT id, quando, produto_id, nome, unidade, qtd, custo_unit, preco_unit, motivo,
                baixou_estoque FROM perdas ORDER BY id",
    )?;
    d.perdas = st
        .query_map([], |r| {
            Ok(Perda {
                id: r.get(0)?,
                quando: ler_dh(r.get(1)?)?,
                produto_id: r.get(2)?,
                nome: r.get(3)?,
                unidade: de_txt(r.get(4)?)?,
                qtd: r.get(5)?,
                custo_unit: r.get(6)?,
                preco_unit: r.get(7)?,
                motivo: de_txt(r.get(8)?)?,
                baixou_estoque: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut itens_venda: HashMap<u32, Vec<ItemVenda>> = HashMap::new();
    let mut st = con.prepare(
        "SELECT venda_id, produto_id, nome, unidade, qtd, preco_unit, custo_unit
         FROM venda_itens ORDER BY venda_id, ordem",
    )?;
    for x in st.query_map([], |r| {
        Ok((
            r.get::<_, u32>(0)?,
            ItemVenda {
                produto_id: r.get(1)?,
                nome: r.get(2)?,
                unidade: de_txt(r.get(3)?)?,
                qtd: r.get(4)?,
                preco_unit: r.get(5)?,
                custo_unit: r.get(6)?,
            },
        ))
    })? {
        let (id, it) = x?;
        itens_venda.entry(id).or_default().push(it);
    }
    let mut st = con.prepare(
        "SELECT id, quando, desconto, total, pagamento, recebido, cliente_id, cancelada,
                usuario_id, partes FROM vendas ORDER BY quando, id",
    )?;
    d.vendas = st
        .query_map([], |r| {
            Ok(Venda {
                id: r.get(0)?,
                quando: ler_dh(r.get(1)?)?,
                itens: Vec::new(),
                desconto: r.get(2)?,
                total: r.get(3)?,
                pagamento: de_txt(r.get(4)?)?,
                recebido: r.get(5)?,
                cliente_id: r.get(6)?,
                cancelada: r.get(7)?,
                usuario_id: r.get(8)?,
                partes: {
                    let t: String = r.get(9)?;
                    if t.is_empty() {
                        vec![]
                    } else {
                        serde_json::from_str(&t).unwrap_or_default()
                    }
                },
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for v in &mut d.vendas {
        v.itens = itens_venda.remove(&v.id).unwrap_or_default();
    }

    let mut st = con.prepare(
        "SELECT id, quando, usuario_id, usuario, acao, detalhe FROM auditoria ORDER BY id",
    )?;
    d.auditoria = st
        .query_map([], |r| {
            Ok(Registro {
                id: r.get(0)?,
                quando: ler_dh(r.get(1)?)?,
                usuario_id: r.get(2)?,
                usuario: r.get(3)?,
                acao: r.get(4)?,
                detalhe: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    d.auditoria_gravada = d.auditoria.len();

    d.gravado = marcas(&d);
    Ok(d)
}

/// Marcas de todas as linhas (menos as vendas, que são acompanhadas uma a uma).
fn marcas(d: &Dados) -> Gravado {
    let mut m = Gravado::new();
    for x in &d.produtos {
        m.insert(("produtos", x.id), marca(x));
    }
    for x in &d.clientes {
        m.insert(("clientes", x.id), marca(x));
    }
    for x in &d.recebimentos {
        m.insert(("fiado_pagamentos", x.id), marca(x));
    }
    for x in &d.encomendas {
        m.insert(("encomendas", x.id), marca(x));
    }
    for x in &d.pag_encomendas {
        m.insert(("encomenda_pagamentos", x.id), marca(x));
    }
    for x in &d.movimentos {
        m.insert(("caixa_movimentos", x.id), marca(x));
    }
    for x in &d.perdas {
        m.insert(("perdas", x.id), marca(x));
    }
    for x in &d.usuarios {
        m.insert(("usuarios", x.id), marca(x));
    }
    m
}

fn gravar_usuario(tx: &Transaction, u: &Usuario) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO usuarios VALUES (?1,?2,?3,?4,?5,?6)",
        params![u.id, u.nome, u.login, u.senha, u.admin, u.ativo],
    )?;
    Ok(())
}

// ----------------------------------------------------------------------
// Gravar
// ----------------------------------------------------------------------

fn gravar_produto(tx: &Transaction, p: &Produto) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO produtos VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            p.id,
            p.nome,
            p.categoria,
            txt(&p.unidade),
            p.preco,
            p.custo,
            p.estoque,
            p.estoque_min,
            p.controla_estoque,
            p.ativo,
            p.codigo
        ],
    )?;
    Ok(())
}

fn gravar_cliente(tx: &Transaction, c: &Cliente) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO clientes (id, nome, telefone, saldo_devedor, limite)
             VALUES (?1,?2,?3,?4,?5)",
        params![c.id, c.nome, c.telefone, c.saldo, c.limite],
    )?;
    Ok(())
}

fn gravar_recebimento(tx: &Transaction, r: &Recebimento) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO fiado_pagamentos VALUES (?1,?2,?3,?4,?5)",
        params![r.id, r.cliente_id, dh(r.quando), r.valor, txt(&r.forma)],
    )?;
    Ok(())
}

fn gravar_encomenda(tx: &Transaction, e: &Encomenda) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO encomendas VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            e.id,
            e.cliente,
            e.telefone,
            e.descricao,
            e.entrega.format(FMT_D).to_string(),
            e.hora,
            e.valor,
            e.sinal,
            txt(&e.status),
            dh(e.criada),
            e.endereco,
            e.taxa_entrega
        ],
    )?;
    tx.execute("DELETE FROM encomenda_itens WHERE encomenda_id = ?1", [e.id])?;
    for (i, it) in e.itens.iter().enumerate() {
        tx.execute(
            "INSERT INTO encomenda_itens VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![e.id, i as u32, it.produto_id, it.nome, txt(&it.unidade), it.qtd, it.preco_unit],
        )?;
    }
    Ok(())
}

fn gravar_pag_encomenda(tx: &Transaction, p: &PagEncomenda) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO encomenda_pagamentos VALUES (?1,?2,?3,?4,?5,?6)",
        params![p.id, p.encomenda_id, dh(p.quando), p.valor, txt(&p.forma), p.tipo],
    )?;
    Ok(())
}

fn gravar_movimento(tx: &Transaction, m: &MovCaixa) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO caixa_movimentos VALUES (?1,?2,?3,?4,?5)",
        params![m.id, dh(m.quando), txt(&m.tipo), m.valor, m.obs],
    )?;
    Ok(())
}

fn gravar_perda(tx: &Transaction, p: &Perda) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO perdas VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            p.id,
            dh(p.quando),
            p.produto_id,
            p.nome,
            txt(&p.unidade),
            p.qtd,
            p.custo_unit,
            p.preco_unit,
            txt(&p.motivo),
            p.baixou_estoque
        ],
    )?;
    Ok(())
}

fn gravar_venda(tx: &Transaction, v: &Venda) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO vendas (id, quando, desconto, total, pagamento, recebido,
             cliente_id, cancelada, usuario_id, partes) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            v.id,
            dh(v.quando),
            v.desconto,
            v.total,
            txt(&v.pagamento),
            v.recebido,
            v.cliente_id,
            v.cancelada,
            v.usuario_id,
            if v.partes.is_empty() {
                String::new()
            } else {
                serde_json::to_string(&v.partes).unwrap_or_default()
            }
        ],
    )?;
    tx.execute("DELETE FROM venda_itens WHERE venda_id = ?1", [v.id])?;
    for (i, it) in v.itens.iter().enumerate() {
        tx.execute(
            "INSERT INTO venda_itens VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                v.id,
                i as u32,
                it.produto_id,
                it.nome,
                txt(&it.unidade),
                it.qtd,
                it.preco_unit,
                it.custo_unit
            ],
        )?;
    }
    Ok(())
}

/// Grava as linhas novas ou alteradas de uma tabela e apaga as que sumiram.
#[allow(clippy::too_many_arguments)]
fn sincronizar<T: Serialize>(
    tx: &Transaction,
    tabela: &'static str,
    filhos: Option<(&str, &str)>,
    linhas: &[T],
    id: impl Fn(&T) -> u32,
    gravar: impl Fn(&Transaction, &T) -> rusqlite::Result<()>,
    antes: &Gravado,
    depois: &mut Gravado,
) -> rusqlite::Result<()> {
    let mut vistos = HashSet::new();
    for x in linhas {
        let chave = (tabela, id(x));
        let m = marca(x);
        if antes.get(&chave) != Some(&m) {
            gravar(tx, x)?;
        }
        vistos.insert(chave.1);
        depois.insert(chave, m);
    }
    for (t, i) in antes.keys() {
        if *t == tabela && !vistos.contains(i) {
            tx.execute(&format!("DELETE FROM {tabela} WHERE id = ?1"), [i])?;
            if let Some((ft, fc)) = filhos {
                tx.execute(&format!("DELETE FROM {ft} WHERE {fc} = ?1"), [i])?;
            }
        }
    }
    Ok(())
}

/// Grava no banco o que mudou (ou tudo, com `tudo`). Devolve as novas marcas.
fn escrever(con: &mut Connection, d: &Dados, tudo: bool) -> rusqlite::Result<Gravado> {
    let tx = con.transaction()?;
    let vazio = Gravado::new();
    let antes = if tudo { &vazio } else { &d.gravado };
    let mut depois = Gravado::new();

    for (chave, valor) in [
        ("nome_padaria", d.nome_padaria.clone()),
        ("telefone_padaria", d.telefone_padaria.clone()),
        ("endereco_padaria", d.endereco_padaria.clone()),
        ("proximo_id", d.proximo_id.to_string()),
        ("codigo_recuperacao", d.recuperacao.clone()),
        ("desconto_max_pct", d.desconto_max_pct.to_string()),
        (
            "categorias",
            serde_json::to_string(&d.categorias).unwrap_or_else(|_| "[]".into()),
        ),
    ] {
        tx.execute(
            "INSERT OR REPLACE INTO config (chave, valor) VALUES (?1, ?2)",
            params![chave, valor],
        )?;
    }

    sincronizar(&tx, "produtos", None, &d.produtos, |x| x.id, gravar_produto, antes, &mut depois)?;
    sincronizar(&tx, "clientes", None, &d.clientes, |x| x.id, gravar_cliente, antes, &mut depois)?;
    sincronizar(
        &tx,
        "fiado_pagamentos",
        None,
        &d.recebimentos,
        |x| x.id,
        gravar_recebimento,
        antes,
        &mut depois,
    )?;
    sincronizar(
        &tx,
        "encomendas",
        Some(("encomenda_itens", "encomenda_id")),
        &d.encomendas,
        |x| x.id,
        gravar_encomenda,
        antes,
        &mut depois,
    )?;
    sincronizar(
        &tx,
        "encomenda_pagamentos",
        None,
        &d.pag_encomendas,
        |x| x.id,
        gravar_pag_encomenda,
        antes,
        &mut depois,
    )?;
    sincronizar(
        &tx,
        "caixa_movimentos",
        None,
        &d.movimentos,
        |x| x.id,
        gravar_movimento,
        antes,
        &mut depois,
    )?;
    sincronizar(&tx, "perdas", None, &d.perdas, |x| x.id, gravar_perda, antes, &mut depois)?;
    sincronizar(&tx, "usuarios", None, &d.usuarios, |x| x.id, gravar_usuario, antes, &mut depois)?;

    // Auditoria: só cresce; grava as linhas que ainda não estão no banco.
    let desde = if tudo { 0 } else { d.auditoria_gravada.min(d.auditoria.len()) };
    for r in &d.auditoria[desde..] {
        tx.execute(
            "INSERT OR REPLACE INTO auditoria VALUES (?1,?2,?3,?4,?5,?6)",
            params![r.id, dh(r.quando), r.usuario_id, r.usuario, r.acao, r.detalhe],
        )?;
    }

    // Fotos: só as que mudaram (são grandes; não vale comparar todas).
    let gravar_foto = |id: &u32, f: &Vec<u8>| {
        tx.execute(
            "INSERT OR REPLACE INTO produto_fotos (produto_id, imagem) VALUES (?1, ?2)",
            params![id, f],
        )
    };
    if tudo {
        for (id, f) in &d.fotos {
            gravar_foto(id, f)?;
        }
    } else {
        for id in &d.fotos_alteradas {
            match d.fotos.get(id) {
                Some(f) => {
                    gravar_foto(id, f)?;
                }
                None => {
                    tx.execute("DELETE FROM produto_fotos WHERE produto_id = ?1", [id])?;
                }
            }
        }
    }
    // Vendas: só as novas ou alteradas (são muitas; não vale comparar todas).
    if tudo {
        for v in &d.vendas {
            gravar_venda(&tx, v)?;
        }
    } else {
        for id in &d.vendas_alteradas {
            if let Some(v) = d.vendas.iter().rev().find(|v| v.id == *id) {
                gravar_venda(&tx, v)?;
            }
        }
    }
    tx.commit()?;
    Ok(depois)
}

/// Grava as alterações. Na primeira vez, cria o banco.
pub fn salvar(d: &mut Dados, pasta: &Path) -> Result<(), String> {
    std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    let arq = pasta.join(ARQUIVO);
    if !arq.exists() {
        return salvar_completo(d, pasta);
    }
    let mut con = abrir(&arq).map_err(|e| e.to_string())?;
    copia_diaria(&con, pasta);
    let depois = escrever(&mut con, d, false).map_err(|e| e.to_string())?;
    d.gravado = depois;
    d.vendas_alteradas.clear();
    d.fotos_alteradas.clear();
    d.auditoria_gravada = d.auditoria.len();
    Ok(())
}

/// Grava tudo num banco novo ao lado e só então o coloca no lugar: se algo der errado
/// no meio, o banco que já existia continua intacto.
pub fn salvar_completo(d: &mut Dados, pasta: &Path) -> Result<(), String> {
    std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    let novo = pasta.join(format!("{ARQUIVO}.novo"));
    let _ = std::fs::remove_file(&novo);
    let depois = {
        let mut con = abrir(&novo).map_err(|e| e.to_string())?;
        escrever(&mut con, d, true).map_err(|e| e.to_string())?
    };
    let mut ultimo = String::new();
    for _ in 0..10 {
        match std::fs::rename(&novo, pasta.join(ARQUIVO)) {
            Ok(()) => {
                d.gravado = depois;
                d.vendas_alteradas.clear();
                d.fotos_alteradas.clear();
    d.auditoria_gravada = d.auditoria.len();
                return Ok(());
            }
            Err(e) => {
                // Antivírus ou backup podem segurar o arquivo por um instante.
                ultimo = e.to_string();
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    Err(ultimo)
}

// ----------------------------------------------------------------------
// Cópias
// ----------------------------------------------------------------------

fn copiar_para(con: &Connection, destino: &Path) -> rusqlite::Result<()> {
    let caminho = destino.join(ARQUIVO);
    let _ = std::fs::remove_file(&caminho);
    con.execute("VACUUM INTO ?1", [caminho.to_string_lossy().to_string()])?;
    Ok(())
}

/// Antes da primeira alteração de cada dia, guarda uma cópia do banco.
/// Ficam só as cópias automáticas mais recentes (as manuais ficam todas).
fn copia_diaria(con: &Connection, pasta: &Path) {
    let destino = pasta
        .join("copias")
        .join(format!("auto-{}", hoje().format("%Y-%m-%d")));
    if destino.exists() || std::fs::create_dir_all(&destino).is_err() {
        return;
    }
    if copiar_para(con, &destino).is_err() {
        let _ = std::fs::remove_dir_all(&destino);
        return;
    }
    if let Ok(lista) = std::fs::read_dir(pasta.join("copias")) {
        let mut autos: Vec<PathBuf> = lista
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with("auto-"))
            })
            .collect();
        autos.sort();
        while autos.len() > COPIAS_AUTOMATICAS {
            let velha = autos.remove(0);
            let _ = std::fs::remove_dir_all(&velha);
        }
    }
}

/// Cópia completa numa pasta nova dentro de "copias". Devolve a pasta.
pub fn copia_manual(d: &mut Dados, pasta: &Path) -> Result<PathBuf, String> {
    salvar(d, pasta)?;
    let con = abrir(&pasta.join(ARQUIVO)).map_err(|e| e.to_string())?;
    let destino = pasta
        .join("copias")
        .join(format!("manual-{}", Local::now().format("%Y-%m-%d_%H-%M-%S")));
    std::fs::create_dir_all(&destino).map_err(|e| e.to_string())?;
    copiar_para(&con, &destino).map_err(|e| e.to_string())?;
    Ok(destino)
}

/// Uma cópia de segurança, para a lista de "Restaurar uma cópia".
#[derive(Clone)]
pub struct CopiaInfo {
    pub pasta: PathBuf,
    /// Data e hora em que a cópia foi feita: "07/11/2026 às 14:30".
    pub quando: String,
    /// Para ordenar: "2026-11-07_14-30-05".
    pub chave: String,
    pub automatica: bool,
    pub formato_antigo: bool,
    pub vendas: usize,
    pub produtos: usize,
    pub ultima_venda: Option<NaiveDateTime>,
    /// Não deu para ler (estragada).
    pub problema: bool,
}

/// Todas as cópias da pasta "copias", da mais nova para a mais antiga.
pub fn listar_copias(pasta: &Path) -> Vec<CopiaInfo> {
    let Ok(lista) = std::fs::read_dir(pasta.join("copias")) else {
        return vec![];
    };
    let mut v: Vec<CopiaInfo> = lista
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().to_string();
            let (automatica, chave) = if let Some(c) = nome.strip_prefix("auto-") {
                (true, c.to_string())
            } else {
                (false, nome.strip_prefix("manual-")?.to_string())
            };
            let dir = e.path();
            let mut info = CopiaInfo {
                pasta: dir.clone(),
                quando: data_legivel(&chave),
                chave,
                automatica,
                formato_antigo: false,
                vendas: 0,
                produtos: 0,
                ultima_venda: None,
                problema: false,
            };
            if dir.join(ARQUIVO).exists() {
                let resumo = (|| -> rusqlite::Result<(usize, usize, Option<String>)> {
                    let con = Connection::open_with_flags(
                        dir.join(ARQUIVO),
                        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                    )?;
                    let n: i64 =
                        con.query_row("SELECT COUNT(*) FROM vendas WHERE cancelada = 0", [], |r| r.get(0))?;
                    let p: i64 =
                        con.query_row("SELECT COUNT(*) FROM produtos WHERE ativo = 1", [], |r| r.get(0))?;
                    let u: Option<String> =
                        con.query_row("SELECT MAX(quando) FROM vendas", [], |r| r.get(0))?;
                    Ok((n as usize, p as usize, u))
                })();
                match resumo {
                    Ok((n, p, u)) => {
                        info.vendas = n;
                        info.produtos = p;
                        info.ultima_venda = u.and_then(|s| ler_dh(s).ok());
                    }
                    Err(_) => info.problema = true,
                }
            } else if dir.join("dados.json").exists() {
                info.formato_antigo = true;
                let mut lixo = vec![];
                let mut sl = false;
                match ler_json(&dir, &mut lixo, &mut sl) {
                    Ok(d) => {
                        info.vendas = d.vendas.iter().filter(|v| !v.cancelada).count();
                        info.produtos = d.produtos.iter().filter(|p| p.ativo).count();
                        info.ultima_venda = d.vendas.iter().map(|v| v.quando).max();
                    }
                    Err(_) => info.problema = true,
                }
            } else {
                return None;
            }
            Some(info)
        })
        .collect();
    v.sort_by(|a, b| b.chave.cmp(&a.chave));
    v
}

/// Lê uma cópia inteira (do banco ou do formato antigo).
pub fn ler_copia(dir: &Path) -> Result<Dados, String> {
    if dir.join(ARQUIVO).exists() {
        match ler(&dir.join(ARQUIVO)) {
            Ok(d) => Ok(d),
            Err(Falha::Danificado) => Err("a cópia está danificada".into()),
            Err(Falha::Outro(e)) => Err(e),
        }
    } else {
        let mut lixo = vec![];
        let mut sl = false;
        ler_json(dir, &mut lixo, &mut sl).map_err(|_| "não consegui ler a cópia".to_string())
    }
}

/// A cópia mais recente (automática ou manual, do banco ou do formato antigo) que pode ser lida.
pub fn recuperar_copia(pasta: &Path) -> Option<(Dados, String)> {
    let mut copias: Vec<(String, PathBuf)> = std::fs::read_dir(pasta.join("copias"))
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().to_string();
            let data = nome
                .strip_prefix("auto-")
                .or_else(|| nome.strip_prefix("manual-"))?
                .to_string();
            Some((data, e.path()))
        })
        .collect();
    copias.sort_by(|a, b| b.0.cmp(&a.0));
    for (data, dir) in copias {
        if dir.join(ARQUIVO).exists() {
            if let Ok(mut d) = ler(&dir.join(ARQUIVO)) {
                d.gravado.clear();
                return Some((d, data_legivel(&data)));
            }
        } else if dir.join("dados.json").exists() {
            let mut lixo = vec![];
            let mut sl = false;
            if let Ok(d) = ler_json(&dir, &mut lixo, &mut sl) {
                return Some((d, data_legivel(&data)));
            }
        }
    }
    None
}

// ----------------------------------------------------------------------
// Abrir os dados (com importação do formato antigo e recuperação)
// ----------------------------------------------------------------------

/// Guarda à parte o banco estragado (para não perder nada). Devolve o nome usado.
fn afastar_problema(caminho: &Path) -> String {
    let nome = format!(
        "{ARQUIVO}.problema-{}",
        Local::now().format("%Y-%m-%d_%H-%M-%S")
    );
    if std::fs::rename(caminho, caminho.with_file_name(&nome)).is_err() {
        let _ = std::fs::copy(caminho, caminho.with_file_name(&nome));
    }
    nome
}

/// Depois de importados, os arquivos antigos vão para uma pasta à parte (nada é apagado).
fn guardar_formato_antigo(pasta: &Path) {
    let destino = pasta.join(format!(
        "formato-antigo-{}",
        Local::now().format("%Y-%m-%d_%H-%M-%S")
    ));
    if std::fs::create_dir_all(&destino).is_err() {
        return;
    }
    for nome in ["dados.json", "vendas"] {
        let origem = pasta.join(nome);
        if origem.exists() {
            let _ = std::fs::rename(&origem, destino.join(nome));
        }
    }
}

pub fn carregar(pasta: &Path) -> Carga {
    let arq = pasta.join(ARQUIVO);
    let mut avisos: Vec<String> = vec![];
    let mut somente_leitura = false;
    let mut gravar_tudo = false;
    let mut importou = false;

    let mut dados = if arq.exists() {
        match ler(&arq) {
            Ok(d) => d,
            Err(Falha::Outro(e)) => {
                somente_leitura = true;
                avisos.push(format!(
                    "Não consegui abrir o banco de dados ({e}). Para não apagar nada, esta janela \
                     não vai gravar alterações. Feche o programa e abra de novo."
                ));
                Dados::exemplo_inicial()
            }
            Err(Falha::Danificado) => {
                let guardado = afastar_problema(&arq);
                gravar_tudo = true;
                match recuperar_copia(pasta) {
                    Some((d, quando)) => {
                        avisos.push(format!(
                            "O banco de dados estava danificado. Recuperei a cópia de {quando}; \
                             o que foi feito depois dela precisa ser lançado de novo. O arquivo \
                             com problema ficou guardado como \"{guardado}\"."
                        ));
                        d
                    }
                    None => {
                        avisos.push(format!(
                            "O banco de dados estava danificado e não havia cópia para recuperar; \
                             o programa começou com o catálogo de exemplo. O arquivo com problema \
                             ficou guardado como \"{guardado}\"."
                        ));
                        Dados::exemplo_inicial()
                    }
                }
            }
        }
    } else if pasta.join("dados.json").exists() {
        // Formato antigo: importa tudo para o banco.
        let c = carregar_json(pasta);
        if let Some(a) = c.aviso {
            avisos.push(a);
        }
        if c.somente_leitura {
            somente_leitura = true;
        } else {
            gravar_tudo = true;
            importou = true;
        }
        c.dados
    } else {
        // Primeira vez: o banco é criado na primeira gravação.
        Dados::exemplo_inicial()
    };

    dados.depois_de_carregar();

    if gravar_tudo && !somente_leitura {
        match salvar_completo(&mut dados, pasta) {
            Ok(()) => {
                if importou {
                    guardar_formato_antigo(pasta);
                }
            }
            Err(e) => avisos.push(format!(
                "Não consegui criar o banco de dados ({e}). Seus dados foram lidos normalmente; \
                 feche o programa e abra de novo."
            )),
        }
    }

    Carga {
        dados,
        aviso: if avisos.is_empty() {
            None
        } else {
            Some(avisos.join("\n"))
        },
        somente_leitura,
    }
}

/// Abre o formato antigo (dados.json + vendas), recuperando uma cópia se estiver estragado.
fn carregar_json(pasta: &Path) -> Carga {
    let mut avisos = vec![];
    let mut somente_leitura = false;
    let dados = match ler_json(pasta, &mut avisos, &mut somente_leitura) {
        Ok(d) => d,
        Err(ErroJson::NaoExiste) => Dados::exemplo_inicial(),
        Err(ErroJson::Erro(e)) => {
            somente_leitura = true;
            avisos.push(format!(
                "Não consegui abrir o arquivo de dados ({e}). Para não apagar nada, esta janela \
                 não vai gravar alterações. Feche o programa e abra de novo."
            ));
            Dados::exemplo_inicial()
        }
        Err(ErroJson::Danificado) => {
            let guardado = guardar_problema(&pasta.join("dados.json"));
            match recuperar_copia(pasta) {
                Some((mut d, quando)) => {
                    // As vendas ficavam em arquivos à parte: as da pasta atual valem.
                    juntar_vendas_json(pasta, &mut d, &mut avisos, &mut somente_leitura);
                    avisos.push(format!(
                        "O arquivo de dados estava danificado. Recuperei a cópia de {quando} \
                         (as vendas estão intactas). O arquivo com problema ficou guardado \
                         como \"{guardado}\"."
                    ));
                    d
                }
                None => {
                    avisos.push(format!(
                        "O arquivo de dados estava danificado e não havia cópia para recuperar; \
                         o programa começou com o catálogo de exemplo. O arquivo com problema \
                         ficou guardado como \"{guardado}\"."
                    ));
                    Dados::exemplo_inicial()
                }
            }
        }
    };
    Carga {
        dados,
        aviso: if avisos.is_empty() {
            None
        } else {
            Some(avisos.join("\n"))
        },
        somente_leitura,
    }
}
