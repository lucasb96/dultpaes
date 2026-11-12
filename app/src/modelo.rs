//! Dados da padaria: produtos, vendas, clientes (fiado), encomendas e caixa,
//! e como tudo isso é gravado no computador.
//!
//! Os dados ficam no banco SQLite `padaria.db`, em %APPDATA%\PadariaFacil (veja `banco.rs`).
//! O formato antigo (dados.json + vendas\vendas-AAAA-MM.json) ainda é lido, para importar.

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Categorias que vêm prontas num programa novo (depois, o administrador muda em Ajustes).
pub const CATEGORIAS: [&str; 6] = [
    "Pães",
    "Doces e bolos",
    "Salgados",
    "Bebidas",
    "Frios e laticínios",
    "Outros",
];

/// Cores claras para os cartões do caixa (o texto escuro continua legível em todas).
/// As seis primeiras são as das categorias que vêm prontas.
pub const PALETA_CATEGORIAS: [[u8; 3]; 12] = [
    [246, 224, 186],
    [249, 212, 220],
    [252, 234, 170],
    [205, 228, 244],
    [222, 238, 208],
    [232, 228, 222],
    [226, 214, 240],
    [250, 214, 190],
    [206, 238, 228],
    [246, 200, 190],
    [214, 220, 246],
    [236, 226, 200],
];

/// Desconto máximo do caixa (para quem não é administrador) num programa novo.
pub const DESCONTO_MAX_PADRAO: f64 = 10.0;

/// Depois de quantos dias uma conta de fiado aparece como atrasada.
pub const DIAS_FIADO_ATRASADO: i64 = 30;

/// Cor de um produto cuja categoria não está na lista.
pub const COR_SEM_CATEGORIA: [u8; 3] = [232, 228, 222];

/// Tamanho máximo do nome de uma categoria (cabe no botão de filtro).
pub const MAX_NOME_CATEGORIA: usize = 30;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Categoria {
    pub nome: String,
    /// Cor do cartão no caixa (R, G, B).
    pub cor: [u8; 3],
}

pub fn categorias_padrao() -> Vec<Categoria> {
    CATEGORIAS
        .iter()
        .zip(PALETA_CATEGORIAS)
        .map(|(n, cor)| Categoria { nome: n.to_string(), cor })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Unidade {
    #[default]
    Un,
    Kg,
}

impl Unidade {
    pub fn sigla(&self) -> &'static str {
        match self {
            Unidade::Un => "un",
            Unidade::Kg => "kg",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Produto {
    pub id: u32,
    pub nome: String,
    pub categoria: String,
    pub unidade: Unidade,
    pub preco: f64,
    pub estoque: f64,
    pub estoque_min: f64,
    pub ativo: bool,
    /// Falso para itens feitos na hora (café, pão na chapa): sem contagem de estoque.
    pub controla_estoque: bool,
    /// Quanto custa produzir ou comprar uma unidade (ou um quilo). 0 = não informado.
    pub custo: f64,
    /// Código de barras (ou um código curto da casa, como "10"). Vazio = sem código.
    pub codigo: String,
}

impl Default for Produto {
    fn default() -> Self {
        Produto {
            id: 0,
            nome: String::new(),
            categoria: CATEGORIAS[0].to_string(),
            unidade: Unidade::Un,
            preco: 0.0,
            estoque: 0.0,
            estoque_min: 0.0,
            ativo: true,
            controla_estoque: true,
            custo: 0.0,
            codigo: String::new(),
        }
    }
}

/// Código lido ou digitado, sem espaços. Só números e letras contam.
pub fn limpar_codigo(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Parece um código (só números), e não o nome de um produto.
pub fn parece_codigo(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
}

impl Produto {
    /// O custo, se foi cadastrado.
    pub fn custo_conhecido(&self) -> Option<f64> {
        (self.custo > 0.004).then_some(self.custo)
    }

    /// Margem sobre o preço de venda (0,40 = 40%), se o custo foi cadastrado.
    pub fn margem(&self) -> Option<f64> {
        let c = self.custo_conhecido()?;
        (self.preco > 0.004).then(|| (self.preco - c) / self.preco)
    }

    pub fn estoque_baixo(&self) -> bool {
        self.ativo && self.controla_estoque && self.estoque <= self.estoque_min + 1e-9
    }

    /// Tira do estoque o que foi vendido (itens sem controle de estoque não mudam).
    pub fn baixar_estoque(&mut self, q: f64) {
        if self.controla_estoque {
            self.estoque = arred3((self.estoque - q).max(0.0));
        }
    }

    /// Devolve ao estoque (venda cancelada) ou soma a produção do dia.
    pub fn repor_estoque(&mut self, q: f64) {
        if self.controla_estoque {
            self.estoque = arred3(self.estoque + q);
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pagamento {
    #[default]
    Dinheiro,
    Pix,
    Debito,
    Credito,
    Fiado,
}

impl Pagamento {
    pub const TODOS: [Pagamento; 5] = [
        Pagamento::Dinheiro,
        Pagamento::Pix,
        Pagamento::Debito,
        Pagamento::Credito,
        Pagamento::Fiado,
    ];
    /// Formas que de fato trazem dinheiro (para receber fiado e encomendas).
    pub const RECEBER: [Pagamento; 4] = [
        Pagamento::Dinheiro,
        Pagamento::Pix,
        Pagamento::Debito,
        Pagamento::Credito,
    ];
    pub fn nome(&self) -> &'static str {
        match self {
            Pagamento::Dinheiro => "Dinheiro",
            Pagamento::Pix => "Pix",
            Pagamento::Debito => "Débito",
            Pagamento::Credito => "Crédito",
            Pagamento::Fiado => "Fiado",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ItemVenda {
    pub produto_id: u32,
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    pub preco_unit: f64,
    /// Custo do produto no momento da venda (vendas antigas não têm: usa-se o custo atual).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custo_unit: Option<f64>,
}

impl ItemVenda {
    pub fn subtotal(&self) -> f64 {
        arred(self.qtd * self.preco_unit)
    }
}

/// Parte de um pagamento dividido (ex.: R$ 20,00 em dinheiro + o resto no Pix).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ParteVenda {
    pub forma: Pagamento,
    pub valor: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Venda {
    pub id: u32,
    pub quando: NaiveDateTime,
    pub itens: Vec<ItemVenda>,
    pub desconto: f64,
    pub total: f64,
    pub pagamento: Pagamento,
    pub recebido: f64,
    pub cliente_id: Option<u32>,
    pub cancelada: bool,
    /// Quem fez a venda (vendas de antes do login não têm).
    #[serde(default)]
    pub usuario_id: Option<u32>,
    /// Pagamento dividido em mais de uma forma. Vazio: tudo em `pagamento`.
    #[serde(default)]
    pub partes: Vec<ParteVenda>,
}

impl Venda {
    /// Quanto foi pago em cada forma (uma linha só quando não foi dividido).
    pub fn por_forma(&self) -> Vec<ParteVenda> {
        if self.partes.is_empty() {
            vec![ParteVenda { forma: self.pagamento, valor: self.total }]
        } else {
            self.partes.clone()
        }
    }

    /// Valor pago numa forma (0 se ela não foi usada).
    pub fn valor_em(&self, f: Pagamento) -> f64 {
        arred(self.por_forma().iter().filter(|p| p.forma == f).map(|p| p.valor).sum())
    }

    /// "Pix" ou "Dinheiro R$ 20,00 + Pix R$ 18,61".
    pub fn forma_txt(&self) -> String {
        if self.partes.is_empty() {
            self.pagamento.nome().to_string()
        } else {
            self.partes
                .iter()
                .map(|p| format!("{} {}", p.forma.nome(), brl(p.valor)))
                .collect::<Vec<_>>()
                .join(" + ")
        }
    }
}

/// Uma linha da auditoria: quem fez o quê, e quando. Nunca é apagada
/// (nem ao zerar os dados, nem ao restaurar uma cópia).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Registro {
    pub id: u32,
    pub quando: NaiveDateTime,
    pub usuario_id: Option<u32>,
    /// Nome da pessoa naquele momento (fica mesmo se o usuário for removido).
    pub usuario: String,
    /// Assunto: "Venda", "Produto", "Encomenda", "Entrada"...
    pub acao: String,
    pub detalhe: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Cliente {
    pub id: u32,
    pub nome: String,
    pub telefone: String,
    pub saldo: f64,
    /// Limite de crédito no fiado (0 = sem limite).
    #[serde(default)]
    pub limite: f64,
}

impl Cliente {
    /// Quanto ainda pode comprar fiado (None = sem limite).
    pub fn disponivel(&self) -> Option<f64> {
        (self.limite > 0.004).then(|| arred((self.limite - self.saldo).max(0.0)))
    }
}

/// Pagamento de uma conta de fiado.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Recebimento {
    pub id: u32,
    pub cliente_id: u32,
    pub quando: NaiveDateTime,
    pub valor: f64,
    #[serde(default)]
    pub forma: Pagamento,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusEncomenda {
    Pendente,
    EmProducao,
    Pronta,
    Entregue,
    Cancelada,
}

impl StatusEncomenda {
    pub const TODOS: [StatusEncomenda; 5] = [
        StatusEncomenda::Pendente,
        StatusEncomenda::EmProducao,
        StatusEncomenda::Pronta,
        StatusEncomenda::Entregue,
        StatusEncomenda::Cancelada,
    ];
    pub fn nome(&self) -> &'static str {
        match self {
            StatusEncomenda::Pendente => "Pendente",
            StatusEncomenda::EmProducao => "Em produção",
            StatusEncomenda::Pronta => "Pronta",
            StatusEncomenda::Entregue => "Entregue",
            StatusEncomenda::Cancelada => "Cancelada",
        }
    }
    pub fn aberta(&self) -> bool {
        !matches!(self, StatusEncomenda::Entregue | StatusEncomenda::Cancelada)
    }
}

/// Um item de encomenda: um produto do cadastro ou algo digitado à mão.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ItemEncomenda {
    /// `None` quando o item foi digitado à mão (não está no cadastro).
    pub produto_id: Option<u32>,
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    pub preco_unit: f64,
}

impl ItemEncomenda {
    pub fn subtotal(&self) -> f64 {
        arred(self.qtd * self.preco_unit)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Encomenda {
    pub id: u32,
    pub cliente: String,
    pub telefone: String,
    /// Observações (o que escrever no bolo, vela...). Encomendas antigas guardavam aqui o pedido inteiro.
    pub descricao: String,
    pub entrega: NaiveDate,
    pub hora: String,
    /// Total da encomenda (itens + taxa de entrega).
    pub valor: f64,
    /// Quanto já foi pago (o sinal e, depois, o restante).
    pub sinal: f64,
    pub status: StatusEncomenda,
    pub criada: NaiveDateTime,
    #[serde(default)]
    pub itens: Vec<ItemEncomenda>,
    /// Endereço de entrega; vazio quando o cliente retira na padaria.
    #[serde(default)]
    pub endereco: String,
    #[serde(default)]
    pub taxa_entrega: f64,
}

impl Encomenda {
    pub fn soma_itens(&self) -> f64 {
        arred(self.itens.iter().map(|i| i.subtotal()).sum())
    }

    /// O pedido numa linha: "2 Bolo de chocolate, 1 kg Pão de queijo".
    pub fn resumo(&self) -> String {
        if self.itens.is_empty() {
            return self.descricao.clone();
        }
        self.itens
            .iter()
            .map(|i| match i.unidade {
                Unidade::Kg => format!("{} kg {}", qtd_txt(i.qtd, i.unidade), i.nome),
                Unidade::Un => format!("{} {}", qtd_txt(i.qtd, i.unidade), i.nome),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Mensagem com o resumo da encomenda para mandar ao cliente pelo WhatsApp
    /// (*texto* sai em negrito no WhatsApp).
    pub fn texto_whatsapp(&self, padaria: &str) -> String {
        let primeiro = self.cliente.split_whitespace().next().unwrap_or("").to_string();
        let mut t = String::new();
        if primeiro.is_empty() {
            t.push_str("Olá!");
        } else {
            t.push_str(&format!("Olá, {primeiro}!"));
        }
        if !padaria.trim().is_empty() {
            t.push_str(&format!(" Aqui é da *{}*.", padaria.trim()));
        }
        t.push_str(&format!("\nSegue o resumo da sua encomenda nº {}:\n\n", self.id));
        if self.itens.is_empty() {
            t.push_str(&format!("• {}\n", self.descricao.trim().replace('\n', " ")));
        } else {
            for i in &self.itens {
                let q = match i.unidade {
                    Unidade::Kg => format!("{} kg", qtd_txt(i.qtd, i.unidade)),
                    Unidade::Un => qtd_txt(i.qtd, i.unidade),
                };
                if i.preco_unit > 0.004 {
                    t.push_str(&format!("• {q} {} — {}\n", i.nome, brl(i.subtotal())));
                } else {
                    t.push_str(&format!("• {q} {}\n", i.nome));
                }
            }
        }
        if self.taxa_entrega > 0.004 {
            t.push_str(&format!("Taxa de entrega: {}\n", brl(self.taxa_entrega)));
        }
        if self.valor > 0.004 {
            t.push_str(&format!("*Total: {}*\n", brl(self.valor)));
            let falta = arred(self.valor - self.sinal);
            if falta > 0.004 {
                if self.sinal > 0.004 {
                    t.push_str(&format!("Já pago: {}\n", brl(self.sinal)));
                }
                t.push_str(&format!("*Falta pagar: {}*\n", brl(falta)));
            } else {
                t.push_str("Pagamento: tudo pago. Obrigado!\n");
            }
        } else {
            t.push_str("Valor: a combinar\n");
            if self.sinal > 0.004 {
                t.push_str(&format!("Já pago: {}\n", brl(self.sinal)));
            }
        }
        let quando = {
            let d = self.entrega;
            let dia = [
                "segunda-feira",
                "terça-feira",
                "quarta-feira",
                "quinta-feira",
                "sexta-feira",
                "sábado",
                "domingo",
            ][d.weekday().num_days_from_monday() as usize];
            let hora = if self.hora.trim().is_empty() {
                String::new()
            } else {
                format!(" às {}", self.hora.trim())
            };
            format!("{dia}, {}{hora}", d.format("%d/%m/%Y"))
        };
        t.push('\n');
        if self.endereco.trim().is_empty() {
            t.push_str(&format!("*Retirada na padaria:* {quando}\n"));
        } else {
            t.push_str(&format!("*Entrega:* {quando}\n"));
            t.push_str(&format!(
                "Endereço: {}\n",
                self.endereco.trim().replace('\n', ", ")
            ));
        }
        if !self.itens.is_empty() && !self.descricao.trim().is_empty() {
            t.push_str(&format!("Observações: {}\n", self.descricao.trim().replace('\n', " ")));
        }
        t.push_str("\nQualquer dúvida, é só responder esta mensagem.");
        t
    }
}

/// Número no formato do WhatsApp (55 + DDD + número). None se não tiver DDD.
pub fn telefone_whatsapp(tel: &str) -> Option<String> {
    let dig: String = tel.chars().filter(|c| c.is_ascii_digit()).collect();
    let dig = dig.trim_start_matches('0');
    match dig.len() {
        10 | 11 => Some(format!("55{dig}")),
        12 | 13 if dig.starts_with("55") => Some(dig.to_string()),
        _ => None,
    }
}

/// Link que abre a conversa no WhatsApp já com a mensagem escrita.
pub fn link_whatsapp(tel: &str, texto: &str) -> Option<String> {
    let numero = telefone_whatsapp(tel)?;
    let mut cod = String::new();
    for b in texto.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                cod.push(*b as char)
            }
            outro => cod.push_str(&format!("%{outro:02X}")),
        }
    }
    Some(format!("https://wa.me/{numero}?text={cod}"))
}

/// Um item a produzir num dia: a soma de todas as encomendas.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemProducao {
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    /// Em quantas encomendas aparece.
    pub encomendas: usize,
}

/// O que precisa ser produzido para as encomendas de um dia (sem as entregues e canceladas).
pub fn producao_do_dia(encomendas: &[Encomenda], dia: NaiveDate) -> Vec<ItemProducao> {
    let mut lista: Vec<(String, ItemProducao)> = vec![];
    for e in encomendas.iter().filter(|e| e.entrega == dia && e.status.aberta()) {
        let itens: Vec<ItemEncomenda> = if e.itens.is_empty() {
            vec![ItemEncomenda {
                produto_id: None,
                nome: e.descricao.trim().replace('\n', " "),
                unidade: Unidade::Un,
                qtd: 1.0,
                preco_unit: 0.0,
            }]
        } else {
            e.itens.clone()
        };
        for i in itens {
            if i.nome.trim().is_empty() {
                continue;
            }
            let chave = match i.produto_id {
                Some(id) => format!("#{id}-{:?}", i.unidade),
                None => format!("{}-{:?}", sem_acento(i.nome.trim()), i.unidade),
            };
            match lista.iter_mut().find(|(k, _)| *k == chave) {
                Some((_, x)) => {
                    x.qtd = arred3(x.qtd + i.qtd);
                    x.encomendas += 1;
                }
                None => lista.push((
                    chave,
                    ItemProducao {
                        nome: i.nome.trim().to_string(),
                        unidade: i.unidade,
                        qtd: i.qtd,
                        encomendas: 1,
                    },
                )),
            }
        }
    }
    let mut v: Vec<ItemProducao> = lista.into_iter().map(|(_, x)| x).collect();
    v.sort_by(|a, b| sem_acento(&a.nome).cmp(&sem_acento(&b.nome)));
    v
}

/// Dinheiro recebido por uma encomenda (o sinal ou o restante).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PagEncomenda {
    pub id: u32,
    pub encomenda_id: u32,
    pub quando: NaiveDateTime,
    pub valor: f64,
    pub forma: Pagamento,
    /// "Sinal" ou "Restante".
    pub tipo: String,
}

/// Pessoa que usa o programa. O administrador também mexe em Ajustes
/// (usuários, cópias de segurança, zerar dados).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Usuario {
    pub id: u32,
    pub nome: String,
    /// Nome para entrar (sem acento e em minúsculas).
    pub login: String,
    /// Resumo da senha (Argon2). A senha em si nunca é guardada.
    pub senha: String,
    pub admin: bool,
    pub ativo: bool,
}

/// Senha com pelo menos 4 caracteres.
pub fn senha_valida(senha: &str) -> Result<(), String> {
    if senha.chars().count() < 4 {
        Err("A senha precisa ter pelo menos 4 caracteres.".into())
    } else {
        Ok(())
    }
}

/// "Ana Paula " para "anapaula": o nome de usuário, sem acento, espaço ou maiúscula.
pub fn normalizar_login(s: &str) -> String {
    sem_acento(s).chars().filter(|c| !c.is_whitespace()).collect()
}

/// Resumo seguro da senha (Argon2id, com sal aleatório).
pub fn resumo_senha(senha: &str) -> String {
    use argon2::password_hash::PasswordHasher;
    argon2::Argon2::default()
        .hash_password(senha.as_bytes())
        .map(|h| h.to_string())
        .unwrap_or_default()
}

/// A senha digitada confere com o resumo guardado?
pub fn senha_confere(senha: &str, resumo: &str) -> bool {
    use argon2::password_hash::{phc::PasswordHash, PasswordVerifier};
    match PasswordHash::new(resumo) {
        Ok(h) => argon2::Argon2::default()
            .verify_password(senha.as_bytes(), &h)
            .is_ok(),
        Err(_) => false,
    }
}

/// Código de recuperação, como "K7QM-2XPA-9WDF" (sem letras que se confundem: 0/O, 1/I/L).
pub fn gerar_codigo_recuperacao() -> String {
    const LETRAS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 12];
    if getrandom::fill(&mut bytes).is_err() {
        // Sem gerador do sistema (muito improvável): usa o relógio.
        let n = Local::now().timestamp_nanos_opt().unwrap_or(0) as u64;
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = (n >> ((i % 8) * 8)) as u8 ^ (i as u8).wrapping_mul(97);
        }
    }
    let mut s = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            s.push('-');
        }
        s.push(LETRAS[*b as usize % LETRAS.len()] as char);
    }
    s
}

/// Código digitado sem traços, espaços ou minúsculas: "k7qm 2xpa-9wdf" para "K7QM2XPA9WDF".
pub fn normalizar_codigo(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Por que um produto foi perdido.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MotivoPerda {
    #[default]
    Sobra,
    Estragou,
    Queimou,
    Consumo,
}

impl MotivoPerda {
    pub const TODOS: [MotivoPerda; 4] = [
        MotivoPerda::Sobra,
        MotivoPerda::Estragou,
        MotivoPerda::Queimou,
        MotivoPerda::Consumo,
    ];
    pub fn nome(&self) -> &'static str {
        match self {
            MotivoPerda::Sobra => "Sobrou",
            MotivoPerda::Estragou => "Estragou ou venceu",
            MotivoPerda::Queimou => "Queimou ou caiu",
            MotivoPerda::Consumo => "Consumo da equipe",
        }
    }
    pub fn explicacao(&self) -> &'static str {
        match self {
            MotivoPerda::Sobra => "Não foi vendido no dia e foi descartado ou doado",
            MotivoPerda::Estragou => "Passou do ponto, mofou ou venceu a validade",
            MotivoPerda::Queimou => "Queimou no forno, caiu ou estragou na produção",
            MotivoPerda::Consumo => "Consumido pelos funcionários",
        }
    }
}

/// Produto que saiu do estoque sem ser vendido (sobra, estragou...).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Perda {
    pub id: u32,
    pub quando: NaiveDateTime,
    pub produto_id: u32,
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    /// Custo do produto no dia (None se não estava cadastrado).
    pub custo_unit: Option<f64>,
    /// Preço de venda no dia (quanto deixou de vender).
    pub preco_unit: f64,
    pub motivo: MotivoPerda,
    /// Se tirou do estoque (para devolver se a perda for desfeita).
    pub baixou_estoque: bool,
}

impl Perda {
    pub fn valor_custo(&self) -> Option<f64> {
        self.custo_unit.map(|c| arred(c * self.qtd))
    }
    pub fn valor_venda(&self) -> f64 {
        arred(self.preco_unit * self.qtd)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TipoMov {
    Abertura,
    Suprimento,
    Sangria,
}

impl TipoMov {
    pub fn nome(&self) -> &'static str {
        match self {
            TipoMov::Abertura => "Fundo de troco",
            TipoMov::Suprimento => "Suprimento",
            TipoMov::Sangria => "Sangria (retirada)",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MovCaixa {
    pub id: u32,
    pub quando: NaiveDateTime,
    pub tipo: TipoMov,
    pub valor: f64,
    pub obs: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Dados {
    pub versao: u32,
    pub proximo_id: u32,
    pub nome_padaria: String,
    /// Telefone e endereço da padaria, impressos no PDF da encomenda.
    pub telefone_padaria: String,
    pub endereco_padaria: String,
    /// Categorias de produtos, na ordem dos botões de filtro.
    pub categorias: Vec<Categoria>,
    /// Desconto máximo (em % da venda) que quem não é administrador pode dar. 0 = sem limite.
    pub desconto_max_pct: f64,
    pub produtos: Vec<Produto>,
    pub clientes: Vec<Cliente>,
    pub recebimentos: Vec<Recebimento>,
    pub encomendas: Vec<Encomenda>,
    pub pag_encomendas: Vec<PagEncomenda>,
    pub movimentos: Vec<MovCaixa>,
    /// Perdas e sobras registradas.
    pub perdas: Vec<Perda>,
    /// Quem pode entrar no programa.
    pub usuarios: Vec<Usuario>,
    /// Resumo do código de recuperação da senha do administrador.
    pub recuperacao: String,
    /// Auditoria: tudo o que foi feito, por quem (só cresce).
    pub auditoria: Vec<Registro>,
    /// Quantas linhas da auditoria já estão gravadas no banco.
    #[serde(skip)]
    pub auditoria_gravada: usize,
    /// Todas as vendas. (No formato antigo ficavam em arquivos por mês; uma versão
    /// mais antiga ainda as guardava dentro do dados.json.)
    #[serde(skip_serializing)]
    pub vendas: Vec<Venda>,
    /// Vendas novas ou alteradas que ainda não foram gravadas no banco.
    #[serde(skip)]
    pub vendas_alteradas: BTreeSet<u32>,
    /// Foto de cada produto que tem foto (JPEG já reduzido; veja `fotos.rs`).
    #[serde(skip)]
    pub fotos: HashMap<u32, Arc<Vec<u8>>>,
    /// Produtos cuja foto mudou (posta, trocada ou tirada) e ainda não foi gravada.
    #[serde(skip)]
    pub fotos_alteradas: BTreeSet<u32>,
    /// O que já está gravado no banco (para gravar só o que mudou).
    #[serde(skip)]
    pub gravado: crate::banco::Gravado,
}

/// Nome da padaria mostrado no topo da janela e nos comprovantes.
pub const NOME_PADRAO: &str = "DultPães";

impl Default for Dados {
    fn default() -> Self {
        Dados {
            versao: 2,
            proximo_id: 1,
            nome_padaria: NOME_PADRAO.to_string(),
            telefone_padaria: String::new(),
            endereco_padaria: String::new(),
            categorias: categorias_padrao(),
            desconto_max_pct: DESCONTO_MAX_PADRAO,
            produtos: vec![],
            clientes: vec![],
            recebimentos: vec![],
            encomendas: vec![],
            pag_encomendas: vec![],
            movimentos: vec![],
            perdas: vec![],
            usuarios: vec![],
            recuperacao: String::new(),
            auditoria: vec![],
            auditoria_gravada: 0,
            vendas: vec![],
            vendas_alteradas: BTreeSet::new(),
            fotos: HashMap::new(),
            fotos_alteradas: BTreeSet::new(),
            gravado: Default::default(),
        }
    }
}

// ---------- Categorias ----------
impl Dados {
    pub fn nomes_categorias(&self) -> Vec<String> {
        self.categorias.iter().map(|c| c.nome.clone()).collect()
    }

    /// Primeira categoria da lista (para um produto novo).
    pub fn primeira_categoria(&self) -> String {
        self.categorias
            .first()
            .map(|c| c.nome.clone())
            .unwrap_or_else(|| CATEGORIAS[0].to_string())
    }

    pub fn cor_categoria(&self, nome: &str) -> [u8; 3] {
        self.categorias
            .iter()
            .find(|c| c.nome == nome)
            .map_or(COR_SEM_CATEGORIA, |c| c.cor)
    }

    /// Posição na lista (as que não estão na lista vão para o fim).
    pub fn ordem_categoria(&self, nome: &str) -> usize {
        self.categorias
            .iter()
            .position(|c| c.nome == nome)
            .unwrap_or(usize::MAX)
    }

    /// Produtos (não excluídos) de uma categoria.
    pub fn produtos_na_categoria(&self, nome: &str) -> usize {
        self.produtos
            .iter()
            .filter(|p| p.ativo && p.categoria == nome)
            .count()
    }

    /// Confere um nome novo; `ignorar` é o nome atual (ao renomear).
    fn nome_categoria_valido(&self, nome: &str, ignorar: Option<&str>) -> Result<String, String> {
        let nome = nome.split_whitespace().collect::<Vec<_>>().join(" ");
        if nome.is_empty() {
            return Err("Escreva o nome da categoria.".into());
        }
        if nome.chars().count() > MAX_NOME_CATEGORIA {
            return Err(format!("Nome muito comprido (até {MAX_NOME_CATEGORIA} letras)."));
        }
        let chave = sem_acento(&nome);
        if self
            .categorias
            .iter()
            .any(|c| Some(c.nome.as_str()) != ignorar && sem_acento(&c.nome) == chave)
        {
            return Err(format!("Já existe a categoria \"{nome}\"."));
        }
        Ok(nome)
    }

    /// Cria no fim da lista. Devolve o nome como ficou gravado.
    pub fn criar_categoria(&mut self, nome: &str, cor: [u8; 3]) -> Result<String, String> {
        let nome = self.nome_categoria_valido(nome, None)?;
        self.categorias.push(Categoria { nome: nome.clone(), cor });
        Ok(nome)
    }

    /// Troca o nome e leva junto todos os produtos. Devolve (nome novo, produtos alterados).
    pub fn renomear_categoria(
        &mut self,
        antigo: &str,
        novo: &str,
    ) -> Result<(String, usize), String> {
        let novo = self.nome_categoria_valido(novo, Some(antigo))?;
        let Some(c) = self.categorias.iter_mut().find(|c| c.nome == antigo) else {
            return Err("Categoria não encontrada.".into());
        };
        c.nome = novo.clone();
        let mut n = 0;
        for p in self.produtos.iter_mut().filter(|p| p.categoria == antigo) {
            p.categoria = novo.clone();
            n += 1;
        }
        Ok((novo, n))
    }

    /// Só apaga se nenhum produto usa a categoria (e se não for a última).
    pub fn excluir_categoria(&mut self, nome: &str) -> Result<(), String> {
        let n = self.produtos_na_categoria(nome);
        if n > 0 {
            return Err(format!(
                "\"{nome}\" tem {n} produto{}. Mude {} de categoria antes de excluir.",
                if n == 1 { "" } else { "s" },
                if n == 1 { "ele" } else { "eles" }
            ));
        }
        if self.categorias.len() <= 1 {
            return Err("É preciso ter pelo menos uma categoria.".into());
        }
        self.categorias.retain(|c| c.nome != nome);
        // Produtos já excluídos que ainda guardavam o nome vão para a primeira.
        let primeira = self.primeira_categoria();
        for p in self.produtos.iter_mut().filter(|p| p.categoria == nome) {
            p.categoria = primeira.clone();
        }
        Ok(())
    }

    /// Sobe (-1) ou desce (+1) uma posição. Devolve se mudou.
    pub fn mover_categoria(&mut self, nome: &str, passo: isize) -> bool {
        let Some(i) = self.categorias.iter().position(|c| c.nome == nome) else {
            return false;
        };
        let j = i as isize + passo;
        if j < 0 || j as usize >= self.categorias.len() {
            return false;
        }
        self.categorias.swap(i, j as usize);
        true
    }
}

/// O que a abertura dos dados encontrou.
pub struct Carga {
    pub dados: Dados,
    /// Recado para mostrar na tela (arquivo danificado, cópia recuperada...).
    pub aviso: Option<String>,
    /// Verdadeiro quando não foi possível ler os dados: nada deve ser gravado por cima.
    pub somente_leitura: bool,
}

pub fn agora() -> NaiveDateTime {
    let t = Local::now().naive_local();
    t.with_nanosecond(0).unwrap_or(t)
}

pub fn hoje() -> NaiveDate {
    Local::now().date_naive()
}

pub fn arred(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Arredonda para gramas (3 casas), para pesos e estoques em quilo.
pub fn arred3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl Dados {
    pub fn novo_id(&mut self) -> u32 {
        let id = self.proximo_id;
        self.proximo_id += 1;
        id
    }

    pub fn produto(&self, id: u32) -> Option<&Produto> {
        self.produtos.iter().find(|p| p.id == id)
    }

    pub fn produto_mut(&mut self, id: u32) -> Option<&mut Produto> {
        self.produtos.iter_mut().find(|p| p.id == id)
    }

    pub fn cliente(&self, id: u32) -> Option<&Cliente> {
        self.clientes.iter().find(|c| c.id == id)
    }

    pub fn cliente_mut(&mut self, id: u32) -> Option<&mut Cliente> {
        self.clientes.iter_mut().find(|c| c.id == id)
    }

    /// Guarda uma venda nova (ela vai para o banco no próximo `salvar`).
    /// Data da compra fiado mais antiga que ainda não foi paga (os pagamentos quitam
    /// primeiro as compras mais velhas). None quando não deve nada ou não há histórico.
    pub fn devendo_desde(&self, cid: u32) -> Option<NaiveDate> {
        if self.cliente(cid).is_none_or(|c| c.saldo <= 0.004) {
            return None;
        }
        let mut compras: Vec<(NaiveDateTime, f64)> = self
            .vendas
            .iter()
            .filter(|v| v.cliente_id == Some(cid) && !v.cancelada)
            .map(|v| (v.quando, v.valor_em(Pagamento::Fiado)))
            .filter(|(_, x)| *x > 0.004)
            .collect();
        compras.sort_by_key(|c| c.0);
        let mut pago: f64 = self
            .recebimentos
            .iter()
            .filter(|r| r.cliente_id == cid)
            .map(|r| r.valor)
            .sum();
        for (quando, valor) in compras {
            if pago + 0.004 >= valor {
                pago -= valor;
            } else {
                return Some(quando.date());
            }
        }
        None
    }

    /// Foto do produto, se ele tiver.
    pub fn foto(&self, produto_id: u32) -> Option<&Arc<Vec<u8>>> {
        self.fotos.get(&produto_id)
    }

    /// Põe, troca (Some) ou tira (None) a foto de um produto.
    pub fn definir_foto(&mut self, produto_id: u32, foto: Option<Arc<Vec<u8>>>) {
        match foto {
            Some(f) => {
                self.fotos.insert(produto_id, f);
            }
            None => {
                if self.fotos.remove(&produto_id).is_none() {
                    return;
                }
            }
        }
        self.fotos_alteradas.insert(produto_id);
    }

    pub fn registrar_venda(&mut self, v: Venda) {
        self.vendas_alteradas.insert(v.id);
        self.vendas.push(v);
    }

    /// Avisa que uma venda já existente mudou (por exemplo, foi cancelada).
    pub fn venda_alterada(&mut self, id: u32) {
        self.vendas_alteradas.insert(id);
    }

    /// Pasta dos dados: %APPDATA%\PadariaFacil (ou a pasta em PADARIA_PASTA, se definida).
    pub fn pasta() -> PathBuf {
        if let Some(p) = std::env::var_os("PADARIA_PASTA") {
            return PathBuf::from(p);
        }
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("PadariaFacil")
    }

    pub fn carregar() -> Carga {
        Self::carregar_de(&Self::pasta())
    }

    pub fn carregar_de(pasta: &Path) -> Carga {
        crate::banco::carregar(pasta)
    }

    /// Acertos depois de abrir os dados (do banco, do formato antigo ou de uma cópia).
    pub(crate) fn depois_de_carregar(&mut self) {
        // O nome antigo de fábrica passa a ser o nome da padaria.
        if self.nome_padaria.trim().is_empty()
            || self.nome_padaria.trim().eq_ignore_ascii_case("Minha Padaria")
        {
            self.nome_padaria = NOME_PADRAO.to_string();
        }
        // Pagamentos de encomendas que foram excluídas (versões antigas os deixavam para trás).
        let existentes: BTreeSet<u32> = self.encomendas.iter().map(|e| e.id).collect();
        self.pag_encomendas
            .retain(|p| existentes.contains(&p.encomenda_id));
        // Números novos nunca repetem os antigos (mesmo depois de recuperar uma cópia).
        let maior = self.maior_id();
        if self.proximo_id <= maior {
            self.proximo_id = maior + 1;
        }
        self.versao = 3;
    }
    fn maior_id(&self) -> u32 {
        let ids = self
            .produtos
            .iter()
            .map(|x| x.id)
            .chain(self.clientes.iter().map(|x| x.id))
            .chain(self.recebimentos.iter().map(|x| x.id))
            .chain(self.encomendas.iter().map(|x| x.id))
            .chain(self.pag_encomendas.iter().map(|x| x.id))
            .chain(self.movimentos.iter().map(|x| x.id))
            .chain(self.perdas.iter().map(|x| x.id))
            .chain(self.usuarios.iter().map(|x| x.id))
            .chain(self.vendas.iter().map(|x| x.id));
        ids.max().unwrap_or(0)
    }

    pub fn salvar(&mut self) -> Result<(), String> {
        self.salvar_em(&Self::pasta())
    }

    /// Grava no banco de dados só o que mudou.
    pub fn salvar_em(&mut self, pasta: &Path) -> Result<(), String> {
        crate::banco::salvar(self, pasta)
    }

    /// Cópia completa do banco numa pasta nova dentro de "copias".
    pub fn copia_seguranca(&mut self) -> Result<PathBuf, String> {
        self.copia_seguranca_em(&Self::pasta())
    }

    pub fn copia_seguranca_em(&mut self, pasta: &Path) -> Result<PathBuf, String> {
        crate::banco::copia_manual(self, pasta)
    }
    /// `estoque`: None para itens sem contagem de estoque; Some((atual, mínimo)) para os demais.
    fn add_produto(
        &mut self,
        nome: &str,
        cat: usize,
        un: Unidade,
        preco: f64,
        estoque: Option<(f64, f64)>,
    ) {
        let id = self.novo_id();
        let (est, min) = estoque.unwrap_or((0.0, 0.0));
        self.produtos.push(Produto {
            id,
            nome: nome.to_string(),
            categoria: CATEGORIAS[cat].to_string(),
            unidade: un,
            preco,
            estoque: est,
            estoque_min: min,
            ativo: true,
            controla_estoque: estoque.is_some(),
            custo: 0.0,
            codigo: String::new(),
        });
    }

    /// Produto ativo com este código de barras.
    pub fn produto_por_codigo(&self, codigo: &str) -> Option<&Produto> {
        let c = limpar_codigo(codigo);
        if c.is_empty() {
            return None;
        }
        self.produtos.iter().find(|p| p.ativo && p.codigo == c)
    }

    /// Anota na auditoria. `usuario` = quem fez (None para o próprio programa).
    pub fn auditar(&mut self, usuario: Option<u32>, acao: &str, detalhe: impl Into<String>) {
        let id = self.auditoria.last().map(|r| r.id + 1).unwrap_or(1);
        let nome = usuario
            .and_then(|u| self.usuario(u))
            .map(|u| u.nome.clone())
            .unwrap_or_default();
        self.auditoria.push(Registro {
            id,
            quando: agora(),
            usuario_id: usuario,
            usuario: nome,
            acao: acao.to_string(),
            detalhe: detalhe.into(),
        });
    }

    /// Nome de quem fez uma venda ("" se não se sabe).
    pub fn nome_usuario(&self, id: Option<u32>) -> String {
        id.and_then(|u| self.usuario(u))
            .map(|u| u.nome.clone())
            .unwrap_or_default()
    }

    pub fn usuario(&self, id: u32) -> Option<&Usuario> {
        self.usuarios.iter().find(|u| u.id == id)
    }

    /// Já existe algum administrador ativo?
    pub fn tem_admin(&self) -> bool {
        self.usuarios.iter().any(|u| u.ativo && u.admin)
    }

    /// Confere usuário e senha. Devolve o número do usuário.
    pub fn autenticar(&self, login: &str, senha: &str) -> Option<u32> {
        let login = normalizar_login(login);
        self.usuarios
            .iter()
            .find(|u| u.ativo && u.login == login)
            .filter(|u| senha_confere(senha, &u.senha))
            .map(|u| u.id)
    }

    /// Cria um usuário. Erro com a explicação se algo não estiver certo.
    pub fn criar_usuario(
        &mut self,
        nome: &str,
        login: &str,
        senha: &str,
        admin: bool,
    ) -> Result<u32, String> {
        let nome = nome.trim().to_string();
        let login = normalizar_login(login);
        if nome.is_empty() {
            return Err("Informe o nome da pessoa.".into());
        }
        if login.is_empty() {
            return Err("Informe o nome de usuário (para entrar).".into());
        }
        if self.usuarios.iter().any(|u| u.ativo && u.login == login) {
            return Err(format!("Já existe um usuário \"{login}\"."));
        }
        senha_valida(senha)?;
        let id = self.novo_id();
        self.usuarios.push(Usuario {
            id,
            nome,
            login,
            senha: resumo_senha(senha),
            admin,
            ativo: true,
        });
        Ok(id)
    }

    /// Cria um código de recuperação novo (o anterior deixa de valer). Devolve o código.
    pub fn novo_codigo_recuperacao(&mut self) -> String {
        let c = gerar_codigo_recuperacao();
        self.recuperacao = resumo_senha(&normalizar_codigo(&c));
        c
    }

    pub fn codigo_confere(&self, codigo: &str) -> bool {
        !self.recuperacao.is_empty() && senha_confere(&normalizar_codigo(codigo), &self.recuperacao)
    }

    /// Apaga o movimento: vendas, encomendas, fiado, caixa e perdas.
    /// Produtos (com o estoque), clientes, usuários e o nome da padaria ficam.
    /// As dívidas de fiado voltam a zero, já que as vendas somem.
    pub fn zerar_movimento(&mut self) {
        self.vendas.clear();
        self.vendas_alteradas.clear();
        self.recebimentos.clear();
        self.encomendas.clear();
        self.pag_encomendas.clear();
        self.movimentos.clear();
        self.perdas.clear();
        for c in &mut self.clientes {
            c.saldo = 0.0;
        }
    }

    /// Apaga tudo, menos os usuários e os dados da padaria (nome, telefone, endereço).
    pub fn zerar_tudo(&mut self) {
        self.zerar_movimento();
        self.produtos.clear();
        self.fotos.clear();
        self.fotos_alteradas.clear();
        self.clientes.clear();
    }

    /// Troca os dados pelos de uma cópia. Ficam os usuários, o código de recuperação e a
    /// auditoria de agora (para ninguém ficar sem acesso e nada sumir do histórico).
    pub fn restaurar_de(&mut self, mut copia: Dados) {
        copia.usuarios = std::mem::take(&mut self.usuarios);
        copia.recuperacao = std::mem::take(&mut self.recuperacao);
        copia.auditoria = std::mem::take(&mut self.auditoria);
        copia.proximo_id = copia.proximo_id.max(self.proximo_id);
        copia.depois_de_carregar();
        *self = copia;
    }

    /// Grava tudo de novo (num banco novo, trocado de uma vez só). Usado depois de zerar.
    pub fn salvar_tudo_em(&mut self, pasta: &Path) -> Result<(), String> {
        crate::banco::salvar_completo(self, pasta)
    }

    /// Apaga uma encomenda e os pagamentos dela (o sinal some dos relatórios).
    pub fn excluir_encomenda(&mut self, id: u32) {
        self.encomendas.retain(|e| e.id != id);
        self.pag_encomendas.retain(|p| p.encomenda_id != id);
    }

    /// Registra uma perda (tira do estoque). Devolve o número dela.
    pub fn registrar_perda(
        &mut self,
        produto_id: u32,
        qtd: f64,
        motivo: MotivoPerda,
        quando: NaiveDateTime,
    ) -> Option<u32> {
        if qtd <= 0.0 {
            return None;
        }
        let id = self.novo_id();
        let p = self.produto_mut(produto_id)?;
        let baixou = p.controla_estoque;
        p.baixar_estoque(qtd);
        let perda = Perda {
            id,
            quando,
            produto_id,
            nome: p.nome.clone(),
            unidade: p.unidade,
            qtd: if p.unidade == Unidade::Kg { arred3(qtd) } else { qtd },
            custo_unit: p.custo_conhecido(),
            preco_unit: p.preco,
            motivo,
            baixou_estoque: baixou,
        };
        self.perdas.push(perda);
        Some(id)
    }

    /// Apaga uma perda lançada por engano e devolve a quantidade ao estoque.
    pub fn desfazer_perda(&mut self, id: u32) -> bool {
        let Some(pos) = self.perdas.iter().position(|x| x.id == id) else {
            return false;
        };
        let perda = self.perdas.remove(pos);
        if perda.baixou_estoque {
            if let Some(p) = self.produto_mut(perda.produto_id) {
                p.repor_estoque(perda.qtd);
            }
        }
        true
    }

    /// Catálogo inicial para a padaria começar a usar (pode ser editado).
    pub fn exemplo_inicial() -> Dados {
        let mut d = Dados::default();
        use Unidade::*;
        d.add_produto("Pão francês", 0, Kg, 16.90, Some((12.0, 3.0)));
        d.add_produto("Pão de queijo", 0, Un, 1.50, Some((80.0, 20.0)));
        d.add_produto("Pão de forma caseiro", 0, Un, 12.00, Some((10.0, 3.0)));
        d.add_produto("Pão doce", 0, Un, 2.50, Some((30.0, 10.0)));
        d.add_produto("Baguete", 0, Un, 7.50, Some((8.0, 3.0)));
        d.add_produto("Sonho de creme", 1, Un, 6.00, Some((18.0, 6.0)));
        d.add_produto("Bolo de cenoura (fatia)", 1, Un, 7.00, Some((12.0, 4.0)));
        d.add_produto("Bolo de fubá inteiro", 1, Un, 28.00, Some((3.0, 1.0)));
        d.add_produto("Brigadeiro", 1, Un, 3.00, Some((40.0, 10.0)));
        d.add_produto("Coxinha", 2, Un, 7.00, Some((25.0, 8.0)));
        d.add_produto("Esfiha de carne", 2, Un, 6.50, Some((20.0, 8.0)));
        d.add_produto("Pão na chapa", 2, Un, 5.00, None);
        d.add_produto("Café coado", 3, Un, 4.00, None);
        d.add_produto("Café com leite", 3, Un, 6.00, None);
        d.add_produto("Suco de laranja", 3, Un, 8.00, Some((15.0, 5.0)));
        d.add_produto("Refrigerante lata", 3, Un, 6.00, Some((24.0, 12.0)));
        d.add_produto("Leite integral 1L", 4, Un, 5.90, Some((20.0, 6.0)));
        d.add_produto("Queijo muçarela", 4, Kg, 54.90, Some((2.5, 1.0)));
        d.add_produto("Presunto", 4, Kg, 39.90, Some((1.8, 1.0)));
        d.add_produto("Manteiga 200g", 4, Un, 11.50, Some((8.0, 3.0)));
        let id = d.novo_id();
        d.clientes.push(Cliente {
            id,
            nome: "Cliente exemplo".into(),
            telefone: "(11) 90000-0000".into(),
            saldo: 0.0,
            limite: 0.0,
        });
        d
    }
}

// ----------------------------------------------------------------------
// Arquivos
// ----------------------------------------------------------------------

enum Leitura {
    Ok(String),
    NaoExiste,
    Erro(String),
}

/// Lê um arquivo de texto, tentando de novo se ele estiver ocupado por outro programa.
fn ler_texto(caminho: &Path) -> Leitura {
    let mut ultimo = String::new();
    for tentativa in 0..3 {
        match std::fs::read(caminho) {
            Ok(bytes) => {
                return Leitura::Ok(match String::from_utf8(bytes) {
                    Ok(t) => t,
                    Err(e) => String::from_utf8_lossy(&e.into_bytes()).into_owned(),
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Leitura::NaoExiste,
            Err(e) => {
                ultimo = e.to_string();
                if tentativa < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
            }
        }
    }
    Leitura::Erro(ultimo)
}

/// Guarda à parte um arquivo que não pôde ser lido, para não perder nada. Devolve o nome usado.
pub(crate) fn guardar_problema(caminho: &Path) -> String {
    let nome = format!(
        "{}.problema-{}",
        caminho
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        Local::now().format("%Y-%m-%d_%H-%M-%S")
    );
    let _ = std::fs::copy(caminho, caminho.with_file_name(&nome));
    nome
}

/// "2026-11-07" para "07/11/2026"; "2026-11-07_14-30-05" para "07/11/2026 às 14:30".
pub(crate) fn data_legivel(s: &str) -> String {
    match s
        .get(0..10)
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
    {
        Some(d) => {
            let hora = s
                .get(11..16)
                .map(|h| format!(" às {}", h.replace('-', ":")))
                .unwrap_or_default();
            format!("{}{}", d.format("%d/%m/%Y"), hora)
        }
        None => s.to_string(),
    }
}

/// Por que o formato antigo (dados.json) não pôde ser lido.
pub(crate) enum ErroJson {
    NaoExiste,
    Danificado,
    Erro(String),
}

/// Lê o formato antigo: dados.json e as vendas em vendas\vendas-AAAA-MM.json.
pub(crate) fn ler_json(
    pasta: &Path,
    avisos: &mut Vec<String>,
    somente_leitura: &mut bool,
) -> Result<Dados, ErroJson> {
    let mut dados = match ler_texto(&pasta.join("dados.json")) {
        Leitura::NaoExiste => return Err(ErroJson::NaoExiste),
        Leitura::Erro(e) => return Err(ErroJson::Erro(e)),
        Leitura::Ok(txt) => {
            serde_json::from_str::<Dados>(&txt).map_err(|_| ErroJson::Danificado)?
        }
    };
    juntar_vendas_json(pasta, &mut dados, avisos, somente_leitura);
    Ok(dados)
}

/// Junta às vendas as dos arquivos por mês do formato antigo.
pub(crate) fn juntar_vendas_json(
    pasta: &Path,
    dados: &mut Dados,
    avisos: &mut Vec<String>,
    somente_leitura: &mut bool,
) {
    let mut todas: BTreeMap<u32, Venda> = std::mem::take(&mut dados.vendas)
        .into_iter()
        .map(|v| (v.id, v))
        .collect();
    if let Ok(lista) = std::fs::read_dir(pasta.join("vendas")) {
        let mut arquivos: Vec<PathBuf> = lista
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let nome = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                nome.starts_with("vendas-") && nome.ends_with(".json")
            })
            .collect();
        arquivos.sort();
        for arq in arquivos {
            let nome = arq
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            match ler_texto(&arq) {
                Leitura::Ok(txt) => match serde_json::from_str::<Vec<Venda>>(&txt) {
                    Ok(vs) => {
                        for v in vs {
                            todas.insert(v.id, v);
                        }
                    }
                    Err(_) => {
                        let guardado = guardar_problema(&arq);
                        avisos.push(format!(
                            "O arquivo de vendas \"{nome}\" estava danificado e ficou guardado \
                             como \"{guardado}\"; as vendas dele não aparecem nos relatórios."
                        ));
                    }
                },
                Leitura::Erro(e) => {
                    *somente_leitura = true;
                    avisos.push(format!(
                        "Não consegui abrir \"{nome}\" ({e}). Para não apagar nada, esta janela \
                         não vai gravar alterações. Feche o programa e abra de novo."
                    ));
                }
                Leitura::NaoExiste => {}
            }
        }
    }
    dados.vendas = todas.into_values().collect();
}
/// Resultado de tentar reservar os dados para esta janela.
pub enum Trava {
    /// Esta janela é a única aberta (o arquivo fica reservado enquanto ela existir).
    Ok(Option<std::fs::File>),
    /// O programa já está aberto em outra janela.
    JaAberto,
}

/// Impede que o programa seja aberto duas vezes ao mesmo tempo: uma janela apagaria
/// o que a outra gravou.
pub fn travar_uso() -> Trava {
    let pasta = Dados::pasta();
    if std::fs::create_dir_all(&pasta).is_err() {
        return Trava::Ok(None);
    }
    let caminho = pasta.join("em-uso.trava");
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(&caminho)
        {
            Ok(f) => Trava::Ok(Some(f)),
            // 32 = arquivo em uso por outro processo; 33 = trecho travado.
            Err(e) if matches!(e.raw_os_error(), Some(32) | Some(33)) => Trava::JaAberto,
            Err(_) => Trava::Ok(None),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = caminho;
        Trava::Ok(None)
    }
}

// ----------------------------------------------------------------------
// Números e textos
// ----------------------------------------------------------------------

/// Formata como moeda brasileira: R$ 1.234,56
pub fn brl(v: f64) -> String {
    let neg = v < -0.004;
    let centavos = (v.abs() * 100.0).round() as i64;
    let inteiro = centavos / 100;
    let frac = centavos % 100;
    let s = inteiro.to_string();
    let mut com_pontos = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            com_pontos.push('.');
        }
        com_pontos.push(ch);
    }
    format!("{}R$ {},{:02}", if neg { "-" } else { "" }, com_pontos, frac)
}

/// Quantidade: "3" para unidades, "0,35" para quilos.
pub fn qtd_txt(q: f64, u: Unidade) -> String {
    match u {
        Unidade::Un => {
            if (q - q.round()).abs() < 1e-9 {
                format!("{}", q.round() as i64)
            } else {
                format!("{:.2}", q).replace('.', ",")
            }
        }
        Unidade::Kg => {
            let s = format!("{:.3}", q);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            s.replace('.', ",")
        }
    }
}

/// Peso para mostrar com as três casas da balança: "0,350".
pub fn peso_txt(kg: f64) -> String {
    format!("{:.3}", kg).replace('.', ",")
}

/// Lê número digitado com vírgula ou ponto ("12,50", "R$ 3", "1.234,5").
pub fn ler_num(s: &str) -> Option<f64> {
    let mut t: String = s
        .trim()
        .trim_start_matches("R$")
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if t.is_empty() {
        return None;
    }
    if t.contains(',') {
        t = t.replace('.', "").replace(',', ".");
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Peso digitado: "0,350" ou "1,2" são quilos; números a partir de 30 ("350") são gramas.
/// "350 g" e "0,35 kg" também valem.
pub fn ler_peso(s: &str) -> Option<f64> {
    let t = s.trim().to_lowercase();
    let (num, gramas) = if let Some(n) = t.strip_suffix("kg") {
        (n, Some(false))
    } else if let Some(n) = t.strip_suffix('g') {
        (n, Some(true))
    } else {
        (t.as_str(), None)
    };
    let v = ler_num(num)?;
    if v <= 0.0 {
        return None;
    }
    let em_gramas = gramas.unwrap_or(v >= 30.0);
    let kg = arred3(if em_gramas { v / 1000.0 } else { v });
    (kg > 0.0).then_some(kg)
}

/// Porcentagem sem casas desnecessárias: 10 → "10", 7,5 → "7,5".
pub fn num_pct(v: f64) -> String {
    let t = format!("{:.1}", v);
    t.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

pub fn num_campo(v: f64) -> String {
    format!("{:.2}", v).replace('.', ",")
}

/// Texto em minúsculas e sem acentos, para buscas ("pao" acha "Pão").
pub fn sem_acento(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            outro => outro,
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn venda_teste(id: u32, quando: NaiveDateTime, total: f64, partes: Vec<ParteVenda>, cli: Option<u32>) -> Venda {
        Venda {
            id,
            quando,
            itens: vec![],
            desconto: 0.0,
            total,
            pagamento: partes.first().map_or(Pagamento::Dinheiro, |p| p.forma),
            recebido: total,
            cliente_id: cli,
            cancelada: false,
            usuario_id: None,
            partes,
        }
    }

    #[test]
    fn pagamento_dividido_limite_e_devendo_desde() {
        let pasta = pasta_teste("dividido");
        let mut d = Dados::default();
        d.desconto_max_pct = 7.5;
        d.clientes.push(Cliente {
            id: 50,
            nome: "Ana".into(),
            telefone: String::new(),
            saldo: 30.0,
            limite: 40.0,
        });
        let dia = |n: i64| NaiveDate::from_ymd_opt(2026, 11, 1).unwrap().and_hms_opt(8, 0, 0).unwrap()
            + chrono::Duration::days(n);
        let p = |f, v| ParteVenda { forma: f, valor: v };
        // Duas compras fiado (uma dividida) e um pagamento que quita só a primeira.
        d.registrar_venda(venda_teste(60, dia(0), 10.0, vec![], Some(50)));
        d.vendas.last_mut().unwrap().pagamento = Pagamento::Fiado;
        d.registrar_venda(venda_teste(
            61,
            dia(3),
            50.0,
            vec![p(Pagamento::Dinheiro, 30.0), p(Pagamento::Fiado, 20.0)],
            Some(50),
        ));
        d.recebimentos.push(Recebimento {
            id: 70,
            cliente_id: 50,
            quando: dia(4),
            valor: 10.0,
            forma: Pagamento::Pix,
        });
        let v = d.vendas.last().unwrap().clone();
        assert_eq!(v.valor_em(Pagamento::Fiado), 20.0);
        assert_eq!(v.valor_em(Pagamento::Pix), 0.0);
        assert_eq!(v.forma_txt(), "Dinheiro R$ 30,00 + Fiado R$ 20,00");
        assert_eq!(d.devendo_desde(50), Some(dia(3).date()));
        assert_eq!(d.cliente(50).unwrap().disponivel(), Some(10.0));

        d.salvar_em(&pasta).unwrap();
        let lido = Dados::carregar_de(&pasta).dados;
        assert_eq!(lido.vendas.iter().find(|v| v.id == 61).unwrap().partes, v.partes);
        assert!(lido.vendas.iter().find(|v| v.id == 60).unwrap().partes.is_empty());
        assert_eq!(lido.cliente(50).unwrap().limite, 40.0);
        assert_eq!(lido.desconto_max_pct, 7.5);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn fotos_gravam_trocam_e_somem_do_banco() {
        let pasta = pasta_teste("fotos");
        let mut d = Dados::exemplo_inicial();
        let (a, b) = (d.produtos[0].id, d.produtos[1].id);
        d.definir_foto(a, Some(Arc::new(vec![1, 2, 3])));
        d.definir_foto(b, Some(Arc::new(vec![9; 5000])));
        d.salvar_em(&pasta).unwrap();
        assert!(d.fotos_alteradas.is_empty());

        // Lê de novo: as duas fotos voltam iguais.
        let mut lido = Dados::carregar_de(&pasta).dados;
        assert_eq!(lido.foto(a).map(|f| f.to_vec()), Some(vec![1, 2, 3]));
        assert_eq!(lido.foto(b).map(|f| f.len()), Some(5000));

        // Troca uma e tira a outra (gravação só do que mudou).
        lido.definir_foto(a, Some(Arc::new(vec![7, 7])));
        lido.definir_foto(b, None);
        lido.definir_foto(b, None); // tirar de novo não faz nada
        assert_eq!(lido.fotos_alteradas.len(), 2);
        lido.salvar_em(&pasta).unwrap();
        let mut lido = Dados::carregar_de(&pasta).dados;
        assert_eq!(lido.foto(a).map(|f| f.to_vec()), Some(vec![7, 7]));
        assert!(lido.foto(b).is_none());

        // A cópia de segurança leva as fotos; zerar tudo apaga; restaurar traz de volta.
        let copia = lido.copia_seguranca_em(&pasta).unwrap();
        lido.zerar_tudo();
        lido.salvar_tudo_em(&pasta).unwrap();
        assert!(Dados::carregar_de(&pasta).dados.fotos.is_empty());
        let da_copia = crate::banco::ler_copia(&copia).unwrap();
        lido.restaurar_de(da_copia);
        lido.salvar_tudo_em(&pasta).unwrap();
        let fim = Dados::carregar_de(&pasta).dados;
        assert_eq!(fim.foto(a).map(|f| f.to_vec()), Some(vec![7, 7]));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn banco_antigo_ganha_as_colunas_novas() {
        let pasta = pasta_teste("migracao");
        std::fs::create_dir_all(&pasta).unwrap();
        {
            // Como as tabelas eram antes do pagamento dividido e do limite de crédito.
            let con = rusqlite::Connection::open(pasta.join(crate::banco::ARQUIVO)).unwrap();
            con.execute_batch(
                "CREATE TABLE clientes (id INTEGER PRIMARY KEY, nome TEXT NOT NULL,
                    telefone TEXT NOT NULL, saldo_devedor REAL NOT NULL);
                 INSERT INTO clientes VALUES (1, 'Zé', '', 12.5);
                 CREATE TABLE vendas (id INTEGER PRIMARY KEY, quando TEXT NOT NULL,
                    desconto REAL NOT NULL, total REAL NOT NULL, pagamento TEXT NOT NULL,
                    recebido REAL NOT NULL, cliente_id INTEGER, cancelada INTEGER NOT NULL,
                    usuario_id INTEGER);",
            )
            .unwrap();
        }
        let carga = Dados::carregar_de(&pasta);
        assert!(!carga.somente_leitura, "{:?}", carga.aviso);
        let mut d = carga.dados;
        let c = d.clientes.iter().find(|c| c.id == 1).unwrap();
        assert_eq!((c.saldo, c.limite), (12.5, 0.0));
        d.clientes[0].limite = 50.0;
        d.salvar_em(&pasta).unwrap();
        assert_eq!(Dados::carregar_de(&pasta).dados.clientes[0].limite, 50.0);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn categorias_gravam_no_banco() {
        let pasta = pasta_teste("categorias");
        let mut d = Dados::default();
        d.criar_categoria("Sorvetes", [10, 20, 30]).unwrap();
        d.mover_categoria("Sorvetes", -1);
        d.salvar_em(&pasta).unwrap();
        let lido = Dados::carregar_de(&pasta).dados;
        assert_eq!(lido.categorias, d.categorias);
        assert_eq!(lido.ordem_categoria("Sorvetes"), 5);
        assert_eq!(lido.cor_categoria("Sorvetes"), [10, 20, 30]);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn categorias_criar_renomear_excluir() {
        let mut d = Dados::default();
        assert_eq!(d.categorias.len(), 6);
        assert!(d.criar_categoria("  pAes ", [1, 2, 3]).is_err(), "repetida (sem acento)");
        assert!(d.criar_categoria("", [1, 2, 3]).is_err());
        assert_eq!(
            d.criar_categoria(" Sorvetes   e  açaí ", [1, 2, 3]).unwrap(),
            "Sorvetes e açaí"
        );
        let mut p = Produto::default();
        p.id = 900;
        p.nome = "Picolé".into();
        p.categoria = "Sorvetes e açaí".into();
        d.produtos.push(p);
        assert!(d.excluir_categoria("Sorvetes e açaí").is_err(), "tem produto");
        let (novo, n) = d.renomear_categoria("Sorvetes e açaí", "Gelados").unwrap();
        assert_eq!((novo.as_str(), n), ("Gelados", 1));
        assert_eq!(d.produtos.last().unwrap().categoria, "Gelados");
        assert!(d.renomear_categoria("Gelados", "Bebidas").is_err());
        assert!(d.renomear_categoria("Gelados", "gelados").is_ok(), "mudar só maiúsculas");
        assert!(d.mover_categoria("gelados", -1));
        assert_eq!(d.ordem_categoria("gelados"), 5);
        assert!(!d.mover_categoria("Pães", -1));
        d.produtos.last_mut().unwrap().ativo = false;
        assert!(d.excluir_categoria("gelados").is_ok());
        assert_eq!(d.produtos.last().unwrap().categoria, "Pães");
        assert_eq!(d.cor_categoria("gelados"), COR_SEM_CATEGORIA);
    }

    fn pasta_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "padaria-teste-{}-{}",
            nome,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    fn data(a: i32, m: u32, d: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(a, m, d)
            .unwrap()
            .and_hms_opt(h, 0, 0)
            .unwrap()
    }

    fn vender(d: &mut Dados, quando: NaiveDateTime, total: f64) -> u32 {
        let id = d.novo_id();
        let p = d.produtos[1].clone();
        d.registrar_venda(Venda {
            id,
            quando,
            itens: vec![ItemVenda {
                produto_id: p.id,
                nome: p.nome.clone(),
                unidade: p.unidade,
                qtd: 1.0,
                preco_unit: total,
                custo_unit: None,
            }],
            desconto: 0.0,
            total,
            pagamento: Pagamento::Dinheiro,
            recebido: total,
            cliente_id: None,
            cancelada: false,
            usuario_id: None,
            partes: vec![],
        });
        id
    }

    #[test]
    fn tudo_fica_no_banco_e_so_o_que_muda_e_gravado() {
        let pasta = pasta_teste("banco");
        let mut d = Dados::exemplo_inicial();
        d.nome_padaria = "Padaria Teste".into();
        d.produtos[0].custo = 6.8;
        d.produtos[0].codigo = "789100".into();
        vender(&mut d, data(2026, 10, 31, 18), 10.0);
        let v2 = vender(&mut d, data(2026, 11, 7, 8), 20.0);
        d.vendas[1].itens[0].custo_unit = Some(0.6);
        let pid = d.produtos[2].id;
        d.registrar_perda(pid, 2.0, MotivoPerda::Estragou, data(2026, 11, 7, 19));
        let id = d.novo_id();
        d.encomendas.push(Encomenda {
            itens: vec![
                ItemEncomenda { produto_id: Some(pid), nome: "Pão".into(), unidade: Unidade::Kg, qtd: 1.5, preco_unit: 16.9 },
                ItemEncomenda { produto_id: None, nome: "Bolo".into(), unidade: Unidade::Un, qtd: 1.0, preco_unit: 80.0 },
            ],
            endereco: "Rua A, 1".into(),
            status: StatusEncomenda::EmProducao,
            ..Encomenda {
                id,
                cliente: "Ana".into(),
                telefone: String::new(),
                descricao: "Obs".into(),
                entrega: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                hora: "10:00".into(),
                valor: 105.35,
                sinal: 20.0,
                status: StatusEncomenda::Pendente,
                criada: data(2026, 11, 7, 9),
                itens: vec![],
                endereco: String::new(),
                taxa_entrega: 0.0,
            }
        });
        d.salvar_em(&pasta).unwrap();
        assert!(pasta.join(crate::banco::ARQUIVO).exists());
        assert!(!pasta.join("dados.json").exists());
        assert!(d.vendas_alteradas.is_empty());

        let c = Dados::carregar_de(&pasta);
        assert!(c.aviso.is_none(), "{:?}", c.aviso);
        assert!(!c.somente_leitura);
        let mut l = c.dados;
        assert_eq!(l.nome_padaria, "Padaria Teste");
        assert_eq!(l.produtos.len(), d.produtos.len());
        assert_eq!(l.produtos[0].custo, 6.8);
        assert_eq!(l.produtos[0].codigo, "789100");
        assert_eq!(l.vendas.len(), 2);
        assert_eq!(l.vendas[1].itens[0].custo_unit, Some(0.6));
        assert_eq!(l.perdas.len(), 1);
        assert_eq!(l.perdas[0].motivo, MotivoPerda::Estragou);
        let e = &l.encomendas[0];
        assert_eq!(e.itens, d.encomendas[0].itens);
        assert_eq!(e.status, StatusEncomenda::EmProducao);
        assert_eq!(e.entrega, d.encomendas[0].entrega);
        assert_eq!(e.criada, d.encomendas[0].criada);
        assert_eq!(l.proximo_id, d.proximo_id);

        // Alterações: venda nova, venda cancelada, cliente apagado, item de encomenda tirado.
        let v3 = vender(&mut l, data(2026, 11, 7, 9), 5.0);
        l.vendas.iter_mut().find(|v| v.id == v2).unwrap().cancelada = true;
        l.venda_alterada(v2);
        l.clientes.clear();
        l.encomendas[0].itens.pop();
        l.salvar_em(&pasta).unwrap();
        let l2 = Dados::carregar_de(&pasta).dados;
        assert_eq!(l2.vendas.len(), 3);
        assert!(l2.vendas.iter().find(|v| v.id == v2).unwrap().cancelada);
        assert!(l2.vendas.iter().any(|v| v.id == v3));
        assert!(l2.clientes.is_empty());
        assert_eq!(l2.encomendas[0].itens.len(), 1);
        assert!(l2.proximo_id > v3);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn banco_danificado_recupera_a_copia_do_dia() {
        let pasta = pasta_teste("danificado");
        let mut d = Dados::exemplo_inicial();
        d.nome_padaria = "Padaria Teste".into();
        d.salvar_em(&pasta).unwrap();
        // Com o banco já existindo, a próxima gravação faz a cópia do dia.
        vender(&mut d, data(2026, 11, 7, 8), 3.0);
        d.salvar_em(&pasta).unwrap();
        let copia = pasta
            .join("copias")
            .join(format!("auto-{}", hoje().format("%Y-%m-%d")))
            .join(crate::banco::ARQUIVO);
        assert!(copia.exists());
        // Uma cópia manual também funciona.
        let manual = d.clone().copia_seguranca_em(&pasta).unwrap();
        assert!(manual.join(crate::banco::ARQUIVO).exists());

        std::fs::write(pasta.join(crate::banco::ARQUIVO), "{ quebrado").unwrap();
        let c = Dados::carregar_de(&pasta);
        assert_eq!(c.dados.nome_padaria, "Padaria Teste");
        assert!(c.aviso.is_some());
        assert!(!c.somente_leitura);
        // O banco recuperado foi gravado no lugar e abre normalmente.
        let c2 = Dados::carregar_de(&pasta);
        assert!(c2.aviso.is_none());
        assert_eq!(c2.dados.nome_padaria, "Padaria Teste");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn importa_o_formato_antigo() {
        let pasta = pasta_teste("antigo");
        std::fs::create_dir_all(pasta.join("vendas")).unwrap();
        let mut d = Dados::exemplo_inicial();
        d.nome_padaria = "Padaria Antiga".into();
        // Uma venda dentro do dados.json (versão bem antiga) e outra no arquivo do mês.
        vender(&mut d, data(2026, 10, 6, 9), 5.0);
        let mut v = serde_json::to_value(&d).unwrap();
        v["vendas"] = serde_json::to_value(&d.vendas).unwrap();
        std::fs::write(pasta.join("dados.json"), v.to_string()).unwrap();
        let mut d2 = d.clone();
        d2.vendas.clear();
        vender(&mut d2, data(2026, 11, 6, 9), 7.0);
        std::fs::write(
            pasta.join("vendas").join("vendas-2026-11.json"),
            serde_json::to_string(&d2.vendas).unwrap(),
        )
        .unwrap();

        let c = Dados::carregar_de(&pasta);
        assert!(c.aviso.is_none(), "{:?}", c.aviso);
        assert_eq!(c.dados.vendas.len(), 2);
        assert!(pasta.join(crate::banco::ARQUIVO).exists());
        // Os arquivos antigos foram guardados à parte, sem apagar nada.
        assert!(!pasta.join("dados.json").exists());
        let antiga = std::fs::read_dir(&pasta)
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("formato-antigo-"))
            .unwrap()
            .path();
        assert!(antiga.join("dados.json").exists());
        assert!(antiga.join("vendas").join("vendas-2026-11.json").exists());

        let c2 = Dados::carregar_de(&pasta);
        assert_eq!(c2.dados.vendas.len(), 2);
        assert_eq!(c2.dados.nome_padaria, "Padaria Antiga");
        let _ = std::fs::remove_dir_all(&pasta);
    }
    #[test]
    fn estoque_sem_controle_nao_muda() {
        let mut d = Dados::exemplo_inicial();
        let cafe = d.produtos.iter_mut().find(|p| p.nome == "Café coado").unwrap();
        cafe.baixar_estoque(5.0);
        assert_eq!(cafe.estoque, 0.0);
        assert!(!cafe.estoque_baixo());
        let pao = d.produtos.iter_mut().find(|p| p.nome == "Pão francês").unwrap();
        pao.baixar_estoque(0.35);
        assert_eq!(pao.estoque, 11.65);
    }

    #[test]
    fn numeros_pesos_e_busca() {
        assert_eq!(ler_peso("0,350"), Some(0.35));
        assert_eq!(ler_peso("350"), Some(0.35));
        assert_eq!(ler_peso("350g"), Some(0.35));
        assert_eq!(ler_peso("25 g"), Some(0.025));
        assert_eq!(ler_peso("0,4 kg"), Some(0.4));
        assert_eq!(ler_peso("1,5"), Some(1.5));
        assert_eq!(ler_peso("0"), None);
        assert_eq!(ler_peso("abc"), None);
        assert_eq!(sem_acento("Pão Francês"), "pao frances");
        assert_eq!(brl(1234.5), "R$ 1.234,50");
        assert_eq!(brl(-3.0), "-R$ 3,00");
        assert_eq!(ler_num("R$ 1.234,50"), Some(1234.5));
        assert_eq!(peso_txt(0.35), "0,350");
        assert_eq!(data_legivel("2026-11-07_14-30-05"), "07/11/2026 às 14:30");
    }

    #[test]
    fn telefone_e_link_do_whatsapp() {
        assert_eq!(telefone_whatsapp("(11) 95555-4321").as_deref(), Some("5511955554321"));
        assert_eq!(telefone_whatsapp("011 3333-4444").as_deref(), Some("551133334444"));
        assert_eq!(telefone_whatsapp("+55 21 98888-7777").as_deref(), Some("5521988887777"));
        assert_eq!(telefone_whatsapp("95555-4321"), None);
        assert_eq!(telefone_whatsapp(""), None);
        let l = link_whatsapp("(11) 95555-4321", "Olá, Ana! Total: R$ 10,00 & *ok*").unwrap();
        assert!(l.starts_with("https://wa.me/5511955554321?text=Ol%C3%A1%2C%20Ana"));
        assert!(!l[8..].contains(' ') && !l.contains('&') && !l.contains('*'));
    }

    fn encomenda(id: u32, dia: NaiveDate, itens: Vec<ItemEncomenda>) -> Encomenda {
        Encomenda {
            id,
            cliente: "Ana Paula".into(),
            telefone: "(11) 95555-4321".into(),
            descricao: String::new(),
            entrega: dia,
            hora: "10:00".into(),
            valor: arred(itens.iter().map(|i| i.subtotal()).sum()),
            sinal: 0.0,
            status: StatusEncomenda::Pendente,
            criada: data(2026, 11, 1, 9),
            itens,
            endereco: String::new(),
            taxa_entrega: 0.0,
        }
    }

    fn item(pid: Option<u32>, nome: &str, qtd: f64, preco: f64) -> ItemEncomenda {
        ItemEncomenda {
            produto_id: pid,
            nome: nome.into(),
            unidade: Unidade::Un,
            qtd,
            preco_unit: preco,
        }
    }

    #[test]
    fn producao_soma_as_encomendas_do_dia() {
        let dia = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let mut encs = vec![
            encomenda(1, dia, vec![item(Some(7), "Coxinha", 30.0, 7.0), item(None, "Bolo de pote", 2.0, 12.0)]),
            encomenda(2, dia, vec![item(Some(7), "Coxinha", 50.0, 7.0), item(None, "bolo de POTE", 1.0, 12.0)]),
            encomenda(3, dia, vec![item(Some(7), "Coxinha", 99.0, 7.0)]),
            encomenda(4, dia + chrono::Duration::days(1), vec![item(Some(7), "Coxinha", 5.0, 7.0)]),
        ];
        encs[2].status = StatusEncomenda::Cancelada;
        let p = producao_do_dia(&encs, dia);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].nome, "Bolo de pote");
        assert_eq!(p[0].qtd, 3.0);
        assert_eq!(p[1].nome, "Coxinha");
        assert_eq!(p[1].qtd, 80.0);
        assert_eq!(p[1].encomendas, 2);

        let t = encs[0].texto_whatsapp("DultPães");
        assert!(t.starts_with("Olá, Ana! Aqui é da *DultPães*."));
        assert!(t.contains("• 30 Coxinha — R$ 210,00"));
        assert!(t.contains("*Total: R$ 234,00*"));
        assert!(t.contains("*Falta pagar: R$ 234,00*"));
        assert!(t.contains("Retirada na padaria:* sábado, 14/11/2026 às 10:00"));
    }

    #[test]
    fn codigo_de_barras_e_encomenda_excluida() {
        let mut d = Dados::exemplo_inicial();
        let pid = d.produtos[3].id;
        d.produtos[3].codigo = "7891234567895".into();
        assert_eq!(d.produto_por_codigo(" 7891234567895 ").map(|p| p.id), Some(pid));
        assert!(d.produto_por_codigo("").is_none());
        assert!(d.produto_por_codigo("123").is_none());
        d.produtos[3].ativo = false;
        assert!(d.produto_por_codigo("7891234567895").is_none());
        assert!(parece_codigo(" 10 ") && !parece_codigo("Pão 10") && !parece_codigo(""));

        // Excluir a encomenda tira o sinal dela; ao abrir, sinais soltos são limpos.
        let dia = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        d.encomendas.push(encomenda(900, dia, vec![item(None, "Bolo", 1.0, 50.0)]));
        d.encomendas.push(encomenda(901, dia, vec![item(None, "Bolo", 1.0, 50.0)]));
        for (id, enc) in [(902, 900), (903, 901), (904, 999)] {
            d.pag_encomendas.push(PagEncomenda {
                id,
                encomenda_id: enc,
                quando: data(2026, 11, 7, 10),
                valor: 10.0,
                forma: Pagamento::Pix,
                tipo: "Sinal".into(),
            });
        }
        d.excluir_encomenda(900);
        assert!(d.pag_encomendas.iter().all(|p| p.encomenda_id != 900));
        let pasta = pasta_teste("orfaos");
        d.salvar_em(&pasta).unwrap();
        let c = Dados::carregar_de(&pasta);
        let ids: Vec<u32> = c.dados.pag_encomendas.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![903]);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn usuarios_senhas_e_zerar() {
        let mut d = Dados::exemplo_inicial();
        assert!(!d.tem_admin());
        let admin = d.criar_usuario("Lucas", " Admin ", "segredo1", true).unwrap();
        assert!(d.tem_admin());
        // A senha nunca é guardada como foi digitada.
        assert!(!d.usuario(admin).unwrap().senha.contains("segredo1"));
        assert_eq!(d.autenticar("ADMIN", "segredo1"), Some(admin));
        assert_eq!(d.autenticar("admin", "errada"), None);
        assert_eq!(d.autenticar("ninguem", "segredo1"), None);
        assert!(d.criar_usuario("Outro", "admin", "1234", false).is_err());
        assert!(d.criar_usuario("Maria", "maria", "123", false).is_err());
        let maria = d.criar_usuario("Maria Souza", "Maria", "1234", false).unwrap();
        assert_eq!(d.usuario(maria).unwrap().login, "maria");
        d.usuarios.iter_mut().find(|u| u.id == maria).unwrap().ativo = false;
        assert_eq!(d.autenticar("maria", "1234"), None);

        let c = d.novo_codigo_recuperacao();
        assert_eq!(c.len(), 14);
        assert!(d.codigo_confere(&c.to_lowercase().replace('-', " ")));
        assert!(!d.codigo_confere("AAAA-AAAA-AAAA"));
        let c2 = d.novo_codigo_recuperacao();
        assert!(!d.codigo_confere(&c) || c == c2);

        // Gravar e reler mantém usuários e código.
        let pasta = pasta_teste("usuarios");
        vender(&mut d, data(2026, 11, 7, 8), 10.0);
        let cid = d.clientes[0].id;
        d.cliente_mut(cid).unwrap().saldo = 30.0;
        d.registrar_perda(d.produtos[0].id, 1.0, MotivoPerda::Sobra, data(2026, 11, 7, 19));
        d.salvar_em(&pasta).unwrap();
        let mut l = Dados::carregar_de(&pasta).dados;
        assert_eq!(l.autenticar("admin", "segredo1"), Some(admin));
        assert!(l.codigo_confere(&c2));

        // Zerar movimento: vendas e perdas somem; produtos, clientes e usuários ficam.
        let n_prod = l.produtos.len();
        let prox = l.proximo_id;
        l.zerar_movimento();
        l.salvar_tudo_em(&pasta).unwrap();
        let z = Dados::carregar_de(&pasta).dados;
        assert!(z.vendas.is_empty() && z.perdas.is_empty());
        assert_eq!(z.produtos.len(), n_prod);
        assert_eq!(z.clientes[0].saldo, 0.0);
        assert_eq!(z.autenticar("admin", "segredo1"), Some(admin));
        assert_eq!(z.proximo_id, prox);

        // Zerar tudo: só os usuários e o nome da padaria ficam.
        let mut z = z;
        z.zerar_tudo();
        z.salvar_tudo_em(&pasta).unwrap();
        let z2 = Dados::carregar_de(&pasta).dados;
        assert!(z2.produtos.is_empty() && z2.clientes.is_empty());
        assert_eq!(z2.usuarios.len(), 2);
        assert_eq!(z2.nome_padaria, d.nome_padaria);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn auditoria_vendedor_e_restaurar() {
        let pasta = pasta_teste("auditoria");
        let mut d = Dados::exemplo_inicial();
        let maria = d.criar_usuario("Maria", "maria", "1234", false).unwrap();
        let admin = d.criar_usuario("Lucas", "admin", "abcd", true).unwrap();
        let v1 = vender(&mut d, data(2026, 11, 7, 8), 10.0);
        d.vendas.last_mut().unwrap().usuario_id = Some(maria);
        d.auditar(Some(maria), "Venda", "Venda nº 1");
        d.auditar(None, "Entrada", "Tentativa de entrar com senha errada");
        d.salvar_em(&pasta).unwrap();
        // Faz a cópia que depois será restaurada.
        let copia = d.copia_seguranca_em(&pasta).unwrap();

        // Depois da cópia: mais uma venda, um usuário novo e mais auditoria (com várias gravações).
        vender(&mut d, data(2026, 11, 7, 9), 20.0);
        d.salvar_em(&pasta).unwrap();
        let joao = d.criar_usuario("João", "joao", "9999", false).unwrap();
        d.auditar(Some(admin), "Usuários", "Criou o usuário João");
        d.salvar_em(&pasta).unwrap();

        let l = Dados::carregar_de(&pasta).dados;
        assert_eq!(l.vendas.len(), 2);
        assert_eq!(l.vendas.iter().find(|v| v.id == v1).unwrap().usuario_id, Some(maria));
        assert_eq!(l.auditoria.len(), 3);
        assert_eq!(l.auditoria[0].usuario, "Maria");
        assert_eq!(l.auditoria[1].usuario_id, None);
        assert_eq!(l.auditoria[2].acao, "Usuários");
        assert_eq!(l.nome_usuario(Some(maria)), "Maria");

        // A lista de cópias mostra o resumo dela.
        let lista = crate::banco::listar_copias(&pasta);
        let info = lista.iter().find(|c| c.pasta == copia).unwrap();
        assert_eq!(info.vendas, 1);
        assert!(!info.automatica && !info.problema);

        // Restaurar: as vendas voltam a ser as da cópia; usuários e auditoria de agora ficam.
        let mut l = l;
        let prox = l.proximo_id;
        l.restaurar_de(crate::banco::ler_copia(&copia).unwrap());
        l.auditar(Some(admin), "Dados", "Restaurou");
        l.salvar_tudo_em(&pasta).unwrap();
        let r = Dados::carregar_de(&pasta).dados;
        assert_eq!(r.vendas.len(), 1);
        assert!(r.usuario(joao).is_some());
        assert_eq!(r.autenticar("joao", "9999"), Some(joao));
        assert_eq!(r.auditoria.len(), 4);
        assert!(r.proximo_id >= prox);

        // Banco da versão anterior (sem a coluna do usuário na venda) é atualizado sozinho.
        {
            let con = rusqlite::Connection::open(pasta.join(crate::banco::ARQUIVO)).unwrap();
            con.execute_batch("ALTER TABLE vendas DROP COLUMN usuario_id").unwrap();
        }
        let c = Dados::carregar_de(&pasta);
        assert!(c.aviso.is_none(), "{:?}", c.aviso);
        assert_eq!(c.dados.vendas.len(), 1);
        assert_eq!(c.dados.vendas[0].usuario_id, None);
        let mut c = c.dados;
        let v = vender(&mut c, data(2026, 11, 8, 9), 3.0);
        c.vendas.last_mut().unwrap().usuario_id = Some(admin);
        c.salvar_em(&pasta).unwrap();
        let c2 = Dados::carregar_de(&pasta).dados;
        assert_eq!(c2.vendas.iter().find(|x| x.id == v).unwrap().usuario_id, Some(admin));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn perda_baixa_e_devolve_o_estoque() {
        let mut d = Dados::exemplo_inicial();
        let pid = d.produtos.iter().find(|p| p.nome == "Coxinha").unwrap().id;
        d.produto_mut(pid).unwrap().custo = 2.5;
        let antes = d.produto(pid).unwrap().estoque;
        let id = d
            .registrar_perda(pid, 4.0, MotivoPerda::Sobra, data(2026, 11, 7, 19))
            .unwrap();
        assert_eq!(d.produto(pid).unwrap().estoque, antes - 4.0);
        let p = d.perdas.iter().find(|x| x.id == id).unwrap();
        assert_eq!(p.valor_custo(), Some(10.0));
        assert_eq!(p.valor_venda(), 28.0);
        assert!(d.registrar_perda(pid, 0.0, MotivoPerda::Sobra, data(2026, 11, 7, 19)).is_none());
        assert!(d.desfazer_perda(id));
        assert_eq!(d.produto(pid).unwrap().estoque, antes);
        assert!(d.perdas.is_empty());
        // Itens sem controle de estoque ficam registrados, mas o estoque não muda.
        let cafe = d.produtos.iter().find(|p| p.nome == "Café coado").unwrap().id;
        let id = d.registrar_perda(cafe, 2.0, MotivoPerda::Consumo, data(2026, 11, 7, 19)).unwrap();
        assert!(!d.perdas.iter().find(|x| x.id == id).unwrap().baixou_estoque);
    }
}
