//! Relatório de um período (um dia, uma semana, um mês ou datas livres):
//! os números calculados uma vez e usados pela tela, pelo PDF e pela planilha Excel.

use crate::modelo::*;
use crate::{data_br, dia_semana};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModoRel {
    Dia,
    Semana,
    Mes,
    Periodo,
}

impl ModoRel {
    pub const TODOS: [ModoRel; 4] = [ModoRel::Dia, ModoRel::Semana, ModoRel::Mes, ModoRel::Periodo];
    pub fn nome(&self) -> &'static str {
        match self {
            ModoRel::Dia => "Dia",
            ModoRel::Semana => "Semana",
            ModoRel::Mes => "Mês",
            ModoRel::Periodo => "Escolher datas",
        }
    }
}

pub const MESES: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro",
    "outubro", "novembro", "dezembro",
];

pub fn mes_ano(d: NaiveDate) -> String {
    format!("{} de {}", MESES[d.month0() as usize], d.year())
}

pub fn inicio_semana(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn inicio_mes(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn fim_mes(d: NaiveDate) -> NaiveDate {
    let (a, m) = if d.month() == 12 { (d.year() + 1, 1) } else { (d.year(), d.month() + 1) };
    NaiveDate::from_ymd_opt(a, m, 1).map(|x| x - Duration::days(1)).unwrap_or(d)
}

/// Soma (ou subtrai) meses mantendo o dia quando possível.
pub fn somar_meses(d: NaiveDate, n: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + n;
    let (a, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    let primeiro = NaiveDate::from_ymd_opt(a, m, 1).unwrap_or(d);
    let ultimo = fim_mes(primeiro).day();
    NaiveDate::from_ymd_opt(a, m, d.day().min(ultimo)).unwrap_or(primeiro)
}

/// Texto do período: "sábado, 07/11/2026", "02/11/2026 a 08/11/2026", "novembro de 2026".
/// Período para comparar: o mesmo dia da semana passada, a semana anterior, o mês
/// anterior ou, nas datas escolhidas, o mesmo número de dias logo antes.
/// Devolve (de, até, nome curto para a tela).
pub fn periodo_anterior(modo: ModoRel, de: NaiveDate, ate: NaiveDate) -> (NaiveDate, NaiveDate, String) {
    match modo {
        ModoRel::Dia => {
            let d = de - Duration::days(7);
            // Abreviado, para caber no indicador: "seg. passada", "sáb. passado".
            let curto = match d.weekday().num_days_from_monday() {
                0 => "seg. passada",
                1 => "ter. passada",
                2 => "qua. passada",
                3 => "qui. passada",
                4 => "sex. passada",
                5 => "sáb. passado",
                _ => "dom. passado",
            };
            (d, d, curto.to_string())
        }
        ModoRel::Semana => (de - Duration::days(7), ate - Duration::days(7), "semana passada".into()),
        ModoRel::Mes => {
            let i = somar_meses(inicio_mes(de), -1);
            (i, fim_mes(i), "mês passado".into())
        }
        ModoRel::Periodo => {
            let n = (ate - de).num_days() + 1;
            (
                de - Duration::days(n),
                de - Duration::days(1),
                format!("{n} dia{} anteriores", if n == 1 { "" } else { "s" }).replace("1 dia anteriores", "dia anterior"),
            )
        }
    }
}

pub fn texto_periodo(de: NaiveDate, ate: NaiveDate) -> String {
    if de == ate {
        format!("{}, {}", dia_semana(de), data_br(de))
    } else if de == inicio_mes(de) && ate == fim_mes(de) {
        let t = mes_ano(de);
        let mut c = t.chars();
        match c.next() {
            Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
            None => t,
        }
    } else {
        format!("{} a {}", data_br(de), data_br(ate))
    }
}

pub struct LinhaVenda {
    pub id: u32,
    pub quando: NaiveDateTime,
    pub itens: String,
    /// Forma de pagamento escrita ("Pix" ou "Dinheiro R$ 20,00 + Pix R$ 18,61").
    pub forma: String,
    pub cliente: String,
    pub desconto: f64,
    pub total: f64,
    pub cancelada: bool,
    /// Quem fez a venda ("" para vendas de antes do login).
    pub usuario: String,
}

/// Vendas de cada usuário no período.
pub struct PorUsuario {
    pub nome: String,
    pub vendas: usize,
    pub total: f64,
}

pub struct LinhaItem {
    pub venda: u32,
    pub quando: NaiveDateTime,
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    pub preco: f64,
    pub subtotal: f64,
}

pub struct ProdutoVendido {
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    pub total: f64,
    /// O que de fato entrou (já tirados os descontos da venda, em proporção).
    pub receita: f64,
    /// Custo do que foi vendido (das vendas em que o custo era conhecido).
    pub custo: f64,
    /// Alguma venda deste produto não tinha custo cadastrado.
    pub sem_custo: bool,
}

impl ProdutoVendido {
    /// Lucro (receita − custo); None se faltou o custo.
    pub fn lucro(&self) -> Option<f64> {
        (!self.sem_custo).then(|| arred(self.receita - self.custo))
    }
    pub fn margem(&self) -> Option<f64> {
        let l = self.lucro()?;
        (self.receita > 0.004).then(|| l / self.receita)
    }
}

/// Perdas de um produto no período, comparadas com o que foi vendido.
pub struct PerdaProduto {
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: f64,
    /// Valor pelo custo (None se algum lançamento estava sem custo).
    pub custo: Option<f64>,
    /// Valor pelo preço de venda.
    pub venda: f64,
    /// Quanto do mesmo produto foi vendido no período.
    pub vendido: f64,
}

impl PerdaProduto {
    /// Parte do que saiu (vendido + perdido) que foi perdida: 0,10 = 10%.
    pub fn parte_perdida(&self) -> f64 {
        let t = self.qtd + self.vendido;
        if t > 0.0 {
            self.qtd / t
        } else {
            0.0
        }
    }
}

pub struct LinhaReceb {
    pub quando: NaiveDateTime,
    pub descricao: String,
    pub forma: Pagamento,
    pub valor: f64,
}

pub struct LinhaDia {
    pub data: NaiveDate,
    pub vendas: usize,
    pub faturamento: f64,
    pub recebimentos: f64,
    pub entrou: f64,
}

pub struct FormaResumo {
    pub forma: Pagamento,
    pub vendido: f64,
    pub recebido: f64,
}

#[derive(Default)]
pub struct Gaveta {
    pub fundo: f64,
    pub vendas: f64,
    pub fiado: f64,
    pub encomendas: f64,
    pub suprimentos: f64,
    pub sangrias: f64,
}

impl Gaveta {
    pub fn esperado(&self) -> f64 {
        arred(self.fundo + self.suprimentos - self.sangrias + self.vendas + self.fiado + self.encomendas)
    }
    pub fn linhas(&self) -> [(&'static str, f64); 6] {
        [
            ("Fundo de troco", self.fundo),
            ("+ Vendas em dinheiro", self.vendas),
            ("+ Fiado pago em dinheiro", self.fiado),
            ("+ Encomendas pagas em dinheiro", self.encomendas),
            ("+ Suprimentos", self.suprimentos),
            ("− Sangrias", self.sangrias),
        ]
    }
}

pub struct Resumo {
    pub de: NaiveDate,
    pub ate: NaiveDate,
    pub nome_padaria: String,
    /// Todas as vendas do período, inclusive as canceladas, em ordem de horário.
    pub vendas: Vec<LinhaVenda>,
    pub itens: Vec<LinhaItem>,
    pub produtos: Vec<ProdutoVendido>,
    pub faturamento: f64,
    pub n_vendas: usize,
    pub descontos: f64,
    pub canceladas: usize,
    pub canceladas_total: f64,
    pub formas: Vec<FormaResumo>,
    pub total_receb: f64,
    pub recebimentos: Vec<LinhaReceb>,
    pub movimentos: Vec<MovCaixa>,
    pub gaveta: Gaveta,
    pub por_dia: Vec<LinhaDia>,
    /// Vendas de cada usuário (só quando há vendas com usuário registrado).
    pub por_usuario: Vec<PorUsuario>,
    /// Vendas de produtos com custo conhecido (o que entra na conta do lucro).
    pub receita_com_custo: f64,
    /// Vendas de produtos sem custo cadastrado (ficam fora da conta do lucro).
    pub receita_sem_custo: f64,
    pub custo_vendas: f64,
    /// Perdas e sobras do período, em ordem de horário.
    pub perdas: Vec<Perda>,
    pub perdas_produto: Vec<PerdaProduto>,
    /// Faturamento e número de vendas em cada hora do dia (0 a 23), somando o período.
    pub por_hora: [(f64, usize); 24],
}

fn nome_itens(itens: &[ItemVenda]) -> String {
    itens
        .iter()
        .map(|i| match i.unidade {
            Unidade::Kg => format!("{} kg {}", peso_txt(i.qtd), i.nome),
            Unidade::Un => format!("{} {}", qtd_txt(i.qtd, i.unidade), i.nome),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Resumo {
    pub fn calcular(dados: &Dados, de: NaiveDate, ate: NaiveDate) -> Resumo {
        let (de, ate) = if de <= ate { (de, ate) } else { (ate, de) };
        let dentro = |q: &NaiveDateTime| q.date() >= de && q.date() <= ate;
        let nome_cliente = |id: u32| {
            dados
                .cliente(id)
                .map(|c| c.nome.clone())
                .unwrap_or_else(|| "cliente removido".into())
        };

        let mut brutas: Vec<&Venda> = dados.vendas.iter().filter(|v| dentro(&v.quando)).collect();
        brutas.sort_by_key(|v| (v.quando, v.id));
        let validas: Vec<&Venda> = brutas.iter().copied().filter(|v| !v.cancelada).collect();

        let vendas: Vec<LinhaVenda> = brutas
            .iter()
            .map(|v| LinhaVenda {
                id: v.id,
                quando: v.quando,
                itens: nome_itens(&v.itens),
                forma: v.forma_txt(),
                cliente: v.cliente_id.map(nome_cliente).unwrap_or_default(),
                desconto: v.desconto,
                total: v.total,
                cancelada: v.cancelada,
                usuario: dados.nome_usuario(v.usuario_id),
            })
            .collect();

        let mut itens = vec![];
        let mut produtos: Vec<ProdutoVendido> = vec![];
        let mut receita_com_custo = 0.0;
        let mut receita_sem_custo = 0.0;
        let mut custo_vendas = 0.0;
        for v in &validas {
            // O desconto da venda é repartido entre os itens, em proporção.
            let soma: f64 = v.itens.iter().map(|i| i.subtotal()).sum();
            let fator = if soma > 0.004 { v.total / soma } else { 1.0 };
            for it in &v.itens {
                itens.push(LinhaItem {
                    venda: v.id,
                    quando: v.quando,
                    nome: it.nome.clone(),
                    unidade: it.unidade,
                    qtd: it.qtd,
                    preco: it.preco_unit,
                    subtotal: it.subtotal(),
                });
                let receita = it.subtotal() * fator;
                // Vendas antigas não guardaram o custo: usa-se o custo atual do produto.
                let custo = it
                    .custo_unit
                    .or_else(|| dados.produto(it.produto_id).and_then(|p| p.custo_conhecido()))
                    .map(|c| c * it.qtd);
                match custo {
                    Some(c) => {
                        receita_com_custo += receita;
                        custo_vendas += c;
                    }
                    None => receita_sem_custo += receita,
                }
                if let Some(p) = produtos.iter_mut().find(|p| p.nome == it.nome && p.unidade == it.unidade) {
                    p.qtd = arred3(p.qtd + it.qtd);
                    p.total = arred(p.total + it.subtotal());
                    p.receita += receita;
                    p.custo += custo.unwrap_or(0.0);
                    p.sem_custo |= custo.is_none();
                } else {
                    produtos.push(ProdutoVendido {
                        nome: it.nome.clone(),
                        unidade: it.unidade,
                        qtd: it.qtd,
                        total: it.subtotal(),
                        receita,
                        custo: custo.unwrap_or(0.0),
                        sem_custo: custo.is_none(),
                    });
                }
            }
        }
        for p in &mut produtos {
            p.receita = arred(p.receita);
            p.custo = arred(p.custo);
        }

        // Perdas e sobras
        let mut perdas: Vec<Perda> = dados.perdas.iter().filter(|p| dentro(&p.quando)).cloned().collect();
        perdas.sort_by_key(|p| (p.quando, p.id));
        let mut perdas_produto: Vec<PerdaProduto> = vec![];
        for x in &perdas {
            match perdas_produto.iter_mut().find(|p| p.nome == x.nome && p.unidade == x.unidade) {
                Some(p) => {
                    p.qtd = arred3(p.qtd + x.qtd);
                    p.custo = match (p.custo, x.valor_custo()) {
                        (Some(a), Some(b)) => Some(arred(a + b)),
                        _ => None,
                    };
                    p.venda = arred(p.venda + x.valor_venda());
                }
                None => perdas_produto.push(PerdaProduto {
                    nome: x.nome.clone(),
                    unidade: x.unidade,
                    qtd: x.qtd,
                    custo: x.valor_custo(),
                    venda: x.valor_venda(),
                    vendido: produtos
                        .iter()
                        .find(|p| p.nome == x.nome && p.unidade == x.unidade)
                        .map(|p| p.qtd)
                        .unwrap_or(0.0),
                }),
            }
        }
        perdas_produto.sort_by(|a, b| {
            b.custo
                .unwrap_or(b.venda)
                .partial_cmp(&a.custo.unwrap_or(a.venda))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        produtos.sort_by(|a, b| {
            b.total
                .partial_cmp(&a.total)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.nome.cmp(&b.nome))
        });

        let faturamento = arred(validas.iter().map(|v| v.total).sum());
        let descontos = arred(validas.iter().map(|v| v.desconto).sum());
        let canceladas: Vec<&&Venda> = brutas.iter().filter(|v| v.cancelada).collect();

        let fiado: Vec<&Recebimento> =
            dados.recebimentos.iter().filter(|r| dentro(&r.quando)).collect();
        let encs: Vec<&PagEncomenda> =
            dados.pag_encomendas.iter().filter(|p| dentro(&p.quando)).collect();

        let mut recebimentos: Vec<LinhaReceb> = vec![];
        for r in &fiado {
            recebimentos.push(LinhaReceb {
                quando: r.quando,
                descricao: format!("Fiado — {}", nome_cliente(r.cliente_id)),
                forma: r.forma,
                valor: r.valor,
            });
        }
        for p in &encs {
            let cliente = dados
                .encomendas
                .iter()
                .find(|e| e.id == p.encomenda_id)
                .map(|e| format!(" — {}", e.cliente))
                .unwrap_or_default();
            recebimentos.push(LinhaReceb {
                quando: p.quando,
                descricao: format!("{} da encomenda nº {}{}", p.tipo, p.encomenda_id, cliente),
                forma: p.forma,
                valor: p.valor,
            });
        }
        recebimentos.sort_by_key(|r| r.quando);
        let total_receb = arred(recebimentos.iter().map(|r| r.valor).sum());

        let formas = Pagamento::TODOS
            .iter()
            .map(|&f| FormaResumo {
                forma: f,
                vendido: arred(validas.iter().map(|v| v.valor_em(f)).sum()),
                recebido: if f == Pagamento::Fiado {
                    0.0
                } else {
                    arred(recebimentos.iter().filter(|r| r.forma == f).map(|r| r.valor).sum())
                },
            })
            .collect();

        let mut movimentos: Vec<MovCaixa> =
            dados.movimentos.iter().filter(|m| dentro(&m.quando)).cloned().collect();
        movimentos.sort_by_key(|m| m.quando);
        let soma_mov = |t: TipoMov| -> f64 {
            arred(movimentos.iter().filter(|m| m.tipo == t).map(|m| m.valor).sum())
        };
        let gaveta = Gaveta {
            fundo: soma_mov(TipoMov::Abertura),
            vendas: arred(
                validas.iter().map(|v| v.valor_em(Pagamento::Dinheiro)).sum(),
            ),
            fiado: arred(
                fiado
                    .iter()
                    .filter(|r| r.forma == Pagamento::Dinheiro)
                    .map(|r| r.valor)
                    .sum(),
            ),
            encomendas: arred(
                encs.iter()
                    .filter(|p| p.forma == Pagamento::Dinheiro)
                    .map(|p| p.valor)
                    .sum(),
            ),
            suprimentos: soma_mov(TipoMov::Suprimento),
            sangrias: soma_mov(TipoMov::Sangria),
        };

        let mut por_dia = vec![];
        let mut d = de;
        while d <= ate {
            let vs: Vec<&&Venda> = validas.iter().filter(|v| v.quando.date() == d).collect();
            let fat: f64 = vs.iter().map(|v| v.total).sum();
            let fiado_vendido: f64 = vs.iter().map(|v| v.valor_em(Pagamento::Fiado)).sum();
            let rec: f64 = recebimentos
                .iter()
                .filter(|r| r.quando.date() == d)
                .map(|r| r.valor)
                .sum();
            por_dia.push(LinhaDia {
                data: d,
                vendas: vs.len(),
                faturamento: arred(fat),
                recebimentos: arred(rec),
                entrou: arred(fat - fiado_vendido + rec),
            });
            d += Duration::days(1);
        }

        let mut por_hora = [(0.0, 0usize); 24];
        for v in &validas {
            let h = &mut por_hora[v.quando.hour() as usize];
            h.0 = arred(h.0 + v.total);
            h.1 += 1;
        }

        Resumo {
            por_hora,
            de,
            ate,
            nome_padaria: dados.nome_padaria.clone(),
            n_vendas: validas.len(),
            vendas,
            itens,
            produtos,
            faturamento,
            descontos,
            canceladas: canceladas.len(),
            canceladas_total: arred(canceladas.iter().map(|v| v.total).sum()),
            formas,
            total_receb,
            recebimentos,
            movimentos,
            gaveta,
            por_dia,
            por_usuario: {
                let mut pu: Vec<PorUsuario> = vec![];
                if validas.iter().any(|v| v.usuario_id.is_some()) {
                    for v in &validas {
                        let nome = match dados.nome_usuario(v.usuario_id) {
                            n if n.is_empty() => "(sem registro)".to_string(),
                            n => n,
                        };
                        match pu.iter_mut().find(|x| x.nome == nome) {
                            Some(x) => {
                                x.vendas += 1;
                                x.total = arred(x.total + v.total);
                            }
                            None => pu.push(PorUsuario { nome, vendas: 1, total: v.total }),
                        }
                    }
                    pu.sort_by(|a, b| b.total.partial_cmp(&a.total).unwrap_or(std::cmp::Ordering::Equal));
                }
                pu
            },
            receita_com_custo: arred(receita_com_custo),
            receita_sem_custo: arred(receita_sem_custo),
            custo_vendas: arred(custo_vendas),
            perdas,
            perdas_produto,
        }
    }

    /// Há vendas com custo conhecido (dá para mostrar o lucro).
    pub fn tem_custo(&self) -> bool {
        self.receita_com_custo > 0.004
    }

    /// Lucro bruto: vendas com custo conhecido − custo desses produtos.
    pub fn lucro_bruto(&self) -> f64 {
        arred(self.receita_com_custo - self.custo_vendas)
    }

    pub fn margem(&self) -> Option<f64> {
        self.tem_custo().then(|| self.lucro_bruto() / self.receita_com_custo)
    }

    /// Perdas pelo custo (só as que têm custo cadastrado).
    pub fn perdas_custo(&self) -> f64 {
        arred(self.perdas.iter().filter_map(|p| p.valor_custo()).sum())
    }

    /// Perdas pelo preço de venda (quanto deixou de vender).
    pub fn perdas_venda(&self) -> f64 {
        arred(self.perdas.iter().map(|p| p.valor_venda()).sum())
    }

    /// Lucro bruto menos o custo das perdas.
    pub fn lucro_final(&self) -> f64 {
        arred(self.lucro_bruto() - self.perdas_custo())
    }

    /// Produtos com lucro conhecido, do que mais deu lucro para o que menos deu.
    pub fn mais_lucrativos(&self) -> Vec<&ProdutoVendido> {
        let mut v: Vec<&ProdutoVendido> = self.produtos.iter().filter(|p| p.lucro().is_some()).collect();
        v.sort_by(|a, b| {
            b.lucro()
                .partial_cmp(&a.lucro())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.nome.cmp(&b.nome))
        });
        v
    }

    pub fn um_dia(&self) -> bool {
        self.de == self.ate
    }

    pub fn ticket(&self) -> f64 {
        if self.n_vendas > 0 {
            self.faturamento / self.n_vendas as f64
        } else {
            0.0
        }
    }

    pub fn fiado_vendido(&self) -> f64 {
        self.formas
            .iter()
            .find(|f| f.forma == Pagamento::Fiado)
            .map(|f| f.vendido)
            .unwrap_or(0.0)
    }

    /// O que de fato entrou: vendas que não foram fiado + recebimentos.
    pub fn entrou(&self) -> f64 {
        arred(self.faturamento - self.fiado_vendido() + self.total_receb)
    }

    pub fn texto_periodo(&self) -> String {
        texto_periodo(self.de, self.ate)
    }

    /// Nome sugerido para o arquivo, sem caracteres que o Windows não aceita.
    pub fn nome_arquivo(&self, extensao: &str) -> String {
        let padaria: String = self
            .nome_padaria
            .chars()
            .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
            .collect();
        let padaria = padaria.trim();
        let per = if self.um_dia() {
            self.de.format("%d-%m-%Y").to_string()
        } else {
            format!("{} a {}", self.de.format("%d-%m-%Y"), self.ate.format("%d-%m-%Y"))
        };
        if padaria.is_empty() {
            format!("Relatório {per}.{extensao}")
        } else {
            format!("Relatório {padaria} {per}.{extensao}")
        }
    }
}

fn qtd_com_unidade(q: f64, u: Unidade) -> String {
    match u {
        Unidade::Kg => format!("{} kg", peso_txt(q)),
        Unidade::Un => format!("{} un", qtd_txt(q, u)),
    }
}

fn data_hora(q: NaiveDateTime) -> String {
    q.format("%d/%m/%Y %H:%M").to_string()
}

// ======================================================================
// PDF (escrito à mão: fontes padrão Helvetica, folha A4)
// ======================================================================

const LARG: f64 = 595.28;
const ALT: f64 = 841.89;
const MARGEM: f64 = 40.0;
const RODAPE: f64 = 50.0;

type Cor = (u8, u8, u8);
const C_MARROM: Cor = (105, 62, 30);
const C_TEXTO: Cor = (55, 40, 30);
const C_CINZA: Cor = (130, 118, 108);
const C_VERDE: Cor = (46, 140, 87);
const C_VERMELHO: Cor = (190, 58, 45);
const C_AZUL: Cor = (52, 110, 170);
const C_CREME: Cor = (250, 245, 236);
const C_LISTRA: Cor = (248, 242, 233);
const C_BORDA: Cor = (230, 218, 200);
const C_DOURADO: Cor = (252, 230, 190);

const LARG_NORMAL: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const LARG_NEGRITO: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Letra sem acento, só para medir a largura.
fn base(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        outro => outro,
    }
}

fn largura_txt(s: &str, tam: f64, negrito: bool) -> f64 {
    let tabela = if negrito { &LARG_NEGRITO } else { &LARG_NORMAL };
    let mil: f64 = s
        .chars()
        .map(|c| {
            let b = base(c);
            match b {
                ' '..='~' => tabela[(b as u32 - 32) as usize] as f64,
                '—' | '…' => 1000.0,
                '–' => 556.0,
                '•' => 350.0,
                'º' | 'ª' => 370.0,
                '−' => 584.0,
                _ => 556.0,
            }
        })
        .sum();
    mil * tam / 1000.0
}

/// Corta o texto com "…" para caber na largura.
fn caber(s: &str, larg: f64, tam: f64, negrito: bool) -> String {
    if largura_txt(s, tam, negrito) <= larg {
        return s.to_string();
    }
    let mut t: Vec<char> = s.chars().collect();
    while !t.is_empty() {
        t.pop();
        let c: String = t.iter().collect::<String>().trim_end().to_string() + "…";
        if largura_txt(&c, tam, negrito) <= larg {
            return c;
        }
    }
    String::new()
}

/// Texto como string literal do PDF, em WinAnsi (o alfabeto do Windows).
fn literal(s: &str) -> String {
    let mut o = String::from("(");
    for c in s.chars() {
        let b: u8 = match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
                continue;
            }
            ' '..='~' => {
                o.push(c);
                continue;
            }
            '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '€' => 0x80,
            '…' => 0x85,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '−' => b'-',
            _ => b'?',
        };
        o.push_str(&format!("\\{:03o}", b));
    }
    o.push(')');
    o
}

#[derive(Clone, Copy)]
pub enum Alinha {
    Esq,
    Dir,
}

struct Coluna {
    titulo: &'static str,
    larg: f64,
    alinha: Alinha,
}

fn col(titulo: &'static str, larg: f64, alinha: Alinha) -> Coluna {
    Coluna { titulo, larg, alinha }
}

struct Pdf {
    paginas: Vec<String>,
    atual: String,
    y: f64,
}

impl Pdf {
    fn novo() -> Pdf {
        Pdf { paginas: vec![], atual: String::new(), y: ALT - MARGEM }
    }

    fn nova_pagina(&mut self) {
        let p = std::mem::take(&mut self.atual);
        self.paginas.push(p);
        self.y = ALT - MARGEM;
    }

    /// Garante espaço; se não houver, passa para a próxima folha. Devolve true se mudou.
    fn espaco(&mut self, h: f64) -> bool {
        if self.y - h < RODAPE {
            self.nova_pagina();
            true
        } else {
            false
        }
    }

    fn cor_preench(&mut self, c: Cor) {
        self.atual.push_str(&format!(
            "{:.3} {:.3} {:.3} rg\n",
            c.0 as f64 / 255.0,
            c.1 as f64 / 255.0,
            c.2 as f64 / 255.0
        ));
    }

    fn cor_traco(&mut self, c: Cor) {
        self.atual.push_str(&format!(
            "{:.3} {:.3} {:.3} RG\n",
            c.0 as f64 / 255.0,
            c.1 as f64 / 255.0,
            c.2 as f64 / 255.0
        ));
    }

    /// Retângulo com o canto de cima à esquerda em (x, topo).
    fn retangulo(&mut self, x: f64, topo: f64, w: f64, h: f64, fundo: Cor) {
        self.cor_preench(fundo);
        self.atual
            .push_str(&format!("{:.2} {:.2} {:.2} {:.2} re f\n", x, topo - h, w, h));
    }

    fn moldura(&mut self, x: f64, topo: f64, w: f64, h: f64, cor: Cor) {
        self.cor_traco(cor);
        self.atual.push_str(&format!(
            "0.8 w {:.2} {:.2} {:.2} {:.2} re S\n",
            x,
            topo - h,
            w,
            h
        ));
    }

    fn linha(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, cor: Cor, esp: f64) {
        self.cor_traco(cor);
        self.atual
            .push_str(&format!("{esp:.2} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n"));
    }

    /// Texto com a linha de base em y.
    fn texto(&mut self, x: f64, y: f64, tam: f64, negrito: bool, cor: Cor, s: &str) {
        self.cor_preench(cor);
        self.atual.push_str(&format!(
            "BT /{} {:.1} Tf {:.2} {:.2} Td {} Tj ET\n",
            if negrito { "F2" } else { "F1" },
            tam,
            x,
            y,
            literal(s)
        ));
    }

    fn texto_dir(&mut self, x_dir: f64, y: f64, tam: f64, negrito: bool, cor: Cor, s: &str) {
        let w = largura_txt(s, tam, negrito);
        self.texto(x_dir - w, y, tam, negrito, cor, s);
    }

    fn secao(&mut self, titulo: &str) {
        self.espaco(96.0);
        self.y -= 14.0;
        self.texto(MARGEM, self.y - 12.0, 13.0, true, C_MARROM, titulo);
        self.y -= 18.0;
        self.linha(MARGEM, self.y, LARG - MARGEM, self.y, C_BORDA, 1.0);
        self.y -= 4.0;
    }

    fn cabecalho_tabela(&mut self, cols: &[Coluna]) {
        let h = 18.0;
        self.retangulo(MARGEM, self.y, LARG - 2.0 * MARGEM, h, C_DOURADO);
        let mut x = MARGEM + 4.0;
        for c in cols {
            match c.alinha {
                Alinha::Esq => self.texto(x, self.y - 12.5, 8.5, true, C_MARROM, c.titulo),
                Alinha::Dir => {
                    self.texto_dir(x + c.larg - 8.0, self.y - 12.5, 8.5, true, C_MARROM, c.titulo)
                }
            }
            x += c.larg;
        }
        self.y -= h;
    }

    /// Tabela com cabeçalho repetido em cada folha. Cada célula: (texto, negrito, cor).
    fn tabela(&mut self, cols: &[Coluna], linhas: &[Vec<(String, bool, Cor)>]) {
        let h = 15.0;
        self.espaco(18.0 + h * 2.0);
        self.cabecalho_tabela(cols);
        for (i, l) in linhas.iter().enumerate() {
            if self.espaco(h) {
                self.cabecalho_tabela(cols);
            }
            if i % 2 == 1 {
                self.retangulo(MARGEM, self.y, LARG - 2.0 * MARGEM, h, C_LISTRA);
            }
            let mut x = MARGEM + 4.0;
            for (c, (t, neg, cor)) in cols.iter().zip(l) {
                let t = caber(t, c.larg - 8.0, 8.5, *neg);
                match c.alinha {
                    Alinha::Esq => self.texto(x, self.y - 10.5, 8.5, *neg, *cor, &t),
                    Alinha::Dir => self.texto_dir(x + c.larg - 8.0, self.y - 10.5, 8.5, *neg, *cor, &t),
                }
                x += c.larg;
            }
            self.y -= h;
        }
    }

    fn vazio(&mut self, msg: &str) {
        self.espaco(16.0);
        self.texto(MARGEM + 4.0, self.y - 11.0, 9.0, false, C_CINZA, msg);
        self.y -= 16.0;
    }

    fn terminar(mut self, rodape_esq: &str) -> Vec<u8> {
        if !self.atual.is_empty() || self.paginas.is_empty() {
            self.nova_pagina();
        }
        let total = self.paginas.len();
        let mut conteudos = vec![];
        for (i, mut p) in std::mem::take(&mut self.paginas).into_iter().enumerate() {
            let mut r = Pdf::novo();
            r.linha(MARGEM, 34.0, LARG - MARGEM, 34.0, C_BORDA, 0.8);
            r.texto(MARGEM, 22.0, 8.0, false, C_CINZA, rodape_esq);
            r.texto_dir(LARG - MARGEM, 22.0, 8.0, false, C_CINZA, &format!("Página {} de {}", i + 1, total));
            p.push_str(&r.atual);
            conteudos.push(p);
        }

        // Objetos: 1 catálogo, 2 páginas, 3 Helvetica, 4 Helvetica-Bold, depois página+conteúdo.
        let mut objs: Vec<Vec<u8>> = vec![];
        objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        let kids: Vec<String> = (0..total).map(|i| format!("{} 0 R", 5 + i * 2)).collect();
        objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), total).into_bytes());
        objs.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        );
        objs.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );
        for (i, c) in conteudos.iter().enumerate() {
            objs.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LARG:.2} {ALT:.2}] \
                     /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                    6 + i * 2
                )
                .into_bytes(),
            );
            let mut s = format!("<< /Length {} >>\nstream\n", c.len()).into_bytes();
            s.extend_from_slice(c.as_bytes());
            s.extend_from_slice(b"\nendstream");
            objs.push(s);
        }

        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut posicoes = vec![];
        for (i, o) in objs.iter().enumerate() {
            posicoes.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for p in posicoes {
            out.extend_from_slice(format!("{:010} 00000 n \n", p).as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objs.len() + 1,
                xref
            )
            .as_bytes(),
        );
        out
    }
}

fn cel(t: impl Into<String>) -> (String, bool, Cor) {
    (t.into(), false, C_TEXTO)
}
fn cel_n(t: impl Into<String>) -> (String, bool, Cor) {
    (t.into(), true, C_TEXTO)
}
fn cel_c(t: impl Into<String>, cor: Cor) -> (String, bool, Cor) {
    (t.into(), false, cor)
}

pub fn gerar_pdf(r: &Resumo, gerado: NaiveDateTime) -> Vec<u8> {
    let mut p = Pdf::novo();
    let w = LARG - 2.0 * MARGEM;

    // Faixa do título
    p.retangulo(0.0, ALT, LARG, 92.0, C_MARROM);
    p.texto(MARGEM, ALT - 38.0, 20.0, true, (255, 255, 255), &r.nome_padaria);
    p.texto(MARGEM, ALT - 58.0, 11.0, false, (252, 230, 190), "Relatório de vendas e caixa");
    p.texto_dir(LARG - MARGEM, ALT - 38.0, 12.0, true, (255, 255, 255), &r.texto_periodo());
    if !r.um_dia() {
        let dias = (r.ate - r.de).num_days() + 1;
        p.texto_dir(LARG - MARGEM, ALT - 58.0, 10.0, false, (252, 230, 190), &format!("{dias} dias"));
    }
    p.texto_dir(
        LARG - MARGEM,
        ALT - 76.0,
        8.5,
        false,
        (252, 230, 190),
        &format!("Gerado em {}", data_hora(gerado)),
    );
    p.y = ALT - 92.0 - 18.0;

    // Indicadores
    let ind = [
        ("Faturamento (vendas)", brl(r.faturamento), C_VERDE),
        ("Vendas", r.n_vendas.to_string(), C_MARROM),
        ("Ticket médio", brl(r.ticket()), C_MARROM),
        ("Recebido de fiado/encomendas", brl(r.total_receb), C_AZUL),
    ];
    let gap = 10.0;
    let bw = (w - gap * 3.0) / 4.0;
    let bh = 50.0;
    for (i, (rot, val, cor)) in ind.iter().enumerate() {
        let x = MARGEM + i as f64 * (bw + gap);
        p.retangulo(x, p.y, bw, bh, C_CREME);
        p.moldura(x, p.y, bw, bh, C_BORDA);
        p.texto(x + 8.0, p.y - 16.0, 7.5, false, C_CINZA, &caber(rot, bw - 14.0, 7.5, false));
        p.texto(x + 8.0, p.y - 38.0, 15.0, true, *cor, &caber(val, bw - 16.0, 15.0, true));
    }
    p.y -= bh + 6.0;
    let mut extra = vec![format!("Entrou no período: {}", brl(r.entrou()))];
    if let Some(m) = r.margem() {
        extra.push(format!("Lucro bruto: {} ({:.0}%)", brl(r.lucro_bruto()), m * 100.0));
    }
    if r.descontos > 0.004 {
        extra.push(format!("Descontos dados: {}", brl(r.descontos)));
    }
    if r.canceladas > 0 {
        extra.push(format!("Vendas canceladas: {} ({})", r.canceladas, brl(r.canceladas_total)));
    }
    p.texto(MARGEM, p.y - 12.0, 9.0, false, C_TEXTO, &extra.join("     •     "));
    p.y -= 18.0;

    // Por forma de pagamento
    p.secao("Por forma de pagamento");
    let cols = [
        col("Forma", w * 0.34, Alinha::Esq),
        col("Vendas", w * 0.22, Alinha::Dir),
        col("Recebimentos", w * 0.22, Alinha::Dir),
        col("Entrou", w * 0.22, Alinha::Dir),
    ];
    let mut linhas: Vec<Vec<(String, bool, Cor)>> = r
        .formas
        .iter()
        .map(|f| {
            if f.forma == Pagamento::Fiado {
                vec![
                    cel(f.forma.nome()),
                    cel(brl(f.vendido)),
                    cel_c("—", C_CINZA),
                    cel_c("a receber", C_CINZA),
                ]
            } else {
                vec![
                    cel(f.forma.nome()),
                    cel(brl(f.vendido)),
                    cel(brl(f.recebido)),
                    cel_n(brl(f.vendido + f.recebido)),
                ]
            }
        })
        .collect();
    linhas.push(vec![
        cel_n("Total"),
        cel_n(brl(r.faturamento)),
        cel_n(brl(r.total_receb)),
        (brl(r.entrou()), true, C_VERDE),
    ]);
    p.tabela(&cols, &linhas);

    // Gaveta
    p.secao(if r.um_dia() { "Dinheiro na gaveta" } else { "Dinheiro na gaveta (soma do período)" });
    let cols = [col("", w * 0.7, Alinha::Esq), col("Valor", w * 0.3, Alinha::Dir)];
    let mut linhas: Vec<Vec<(String, bool, Cor)>> =
        r.gaveta.linhas().iter().map(|(t, v)| vec![cel(*t), cel(brl(*v))]).collect();
    linhas.push(vec![cel_n("= Esperado na gaveta"), (brl(r.gaveta.esperado()), true, C_MARROM)]);
    p.tabela(&cols, &linhas);

    // Por usuário
    if !r.por_usuario.is_empty() {
        p.secao("Vendas por usuário");
        let cols = [
            col("Usuário", w * 0.5, Alinha::Esq),
            col("Vendas", w * 0.2, Alinha::Dir),
            col("Total", w * 0.3, Alinha::Dir),
        ];
        let linhas: Vec<Vec<(String, bool, Cor)>> = r
            .por_usuario
            .iter()
            .map(|x| vec![cel(&x.nome), cel(x.vendas.to_string()), cel_n(brl(x.total))])
            .collect();
        p.tabela(&cols, &linhas);
    }

    // Custo e lucro
    if r.tem_custo() || !r.perdas.is_empty() {
        p.secao("Custo e lucro");
        let cols = [col("", w * 0.7, Alinha::Esq), col("Valor", w * 0.3, Alinha::Dir)];
        let margem = r.margem().map(|m| format!(" (margem de {:.0}%)", m * 100.0)).unwrap_or_default();
        let cor_lucro = |v: f64| if v < 0.0 { C_VERMELHO } else { C_VERDE };
        let mut linhas: Vec<Vec<(String, bool, Cor)>> = vec![
            vec![cel("Vendas de produtos com custo cadastrado"), cel(brl(r.receita_com_custo))],
            vec![cel("− Custo desses produtos"), cel(brl(r.custo_vendas))],
            vec![cel_n(format!("= Lucro bruto{margem}")), (brl(r.lucro_bruto()), true, cor_lucro(r.lucro_bruto()))],
            vec![cel("− Perdas e sobras (pelo custo)"), cel_c(brl(r.perdas_custo()), C_VERMELHO)],
            vec![cel_n("= Lucro depois das perdas"), (brl(r.lucro_final()), true, cor_lucro(r.lucro_final()))],
        ];
        if r.receita_sem_custo > 0.004 {
            linhas.push(vec![
                cel_c("Vendas de produtos sem custo cadastrado (fora da conta)", C_CINZA),
                cel_c(brl(r.receita_sem_custo), C_CINZA),
            ]);
        }
        p.tabela(&cols, &linhas);
        p.vazio("Lucro bruto: ainda não desconta despesas fixas, como aluguel, luz, gás e salários.");
    }

    // Por dia
    if !r.um_dia() {
        p.secao("Resumo por dia");
        let cols = [
            col("Data", w * 0.16, Alinha::Esq),
            col("Dia", w * 0.20, Alinha::Esq),
            col("Vendas", w * 0.12, Alinha::Dir),
            col("Faturamento", w * 0.18, Alinha::Dir),
            col("Recebimentos", w * 0.17, Alinha::Dir),
            col("Entrou", w * 0.17, Alinha::Dir),
        ];
        let mut linhas: Vec<Vec<(String, bool, Cor)>> = r
            .por_dia
            .iter()
            .map(|d| {
                let cor = if d.vendas == 0 { C_CINZA } else { C_TEXTO };
                vec![
                    cel_c(data_br(d.data), cor),
                    cel_c(dia_semana(d.data), cor),
                    cel_c(d.vendas.to_string(), cor),
                    cel_c(brl(d.faturamento), cor),
                    cel_c(brl(d.recebimentos), cor),
                    (brl(d.entrou), true, cor),
                ]
            })
            .collect();
        linhas.push(vec![
            cel_n("Total"),
            cel(""),
            cel_n(r.n_vendas.to_string()),
            cel_n(brl(r.faturamento)),
            cel_n(brl(r.total_receb)),
            (brl(r.entrou()), true, C_VERDE),
        ]);
        p.tabela(&cols, &linhas);
    }

    // Produtos vendidos
    p.secao("Produtos vendidos");
    if r.produtos.is_empty() {
        p.vazio("Nenhuma venda no período.");
    } else {
        let cols = [
            col("Produto", w * 0.35, Alinha::Esq),
            col("Quantidade", w * 0.14, Alinha::Dir),
            col("Total", w * 0.14, Alinha::Dir),
            col("Custo", w * 0.13, Alinha::Dir),
            col("Lucro", w * 0.13, Alinha::Dir),
            col("Margem", w * 0.11, Alinha::Dir),
        ];
        let linhas: Vec<Vec<(String, bool, Cor)>> = r
            .produtos
            .iter()
            .map(|x| {
                let (custo, lucro, margem) = match (x.lucro(), x.margem()) {
                    (Some(l), m) => (
                        cel(brl(x.custo)),
                        (brl(l), true, if l < 0.0 { C_VERMELHO } else { C_VERDE }),
                        cel(m.map(|m| format!("{:.0}%", m * 100.0)).unwrap_or_default()),
                    ),
                    (None, _) => (cel_c("sem custo", C_CINZA), cel_c("—", C_CINZA), cel_c("—", C_CINZA)),
                };
                vec![
                    cel(&x.nome),
                    cel(qtd_com_unidade(x.qtd, x.unidade)),
                    cel_n(brl(x.total)),
                    custo,
                    lucro,
                    margem,
                ]
            })
            .collect();
        p.tabela(&cols, &linhas);
    }

    // Perdas e sobras
    if !r.perdas.is_empty() {
        p.secao("Perdas e sobras");
        let cols = [
            col("Produto", w * 0.32, Alinha::Esq),
            col("Perdido", w * 0.14, Alinha::Dir),
            col("Vendido", w * 0.14, Alinha::Dir),
            col("% perdido", w * 0.12, Alinha::Dir),
            col("Pelo custo", w * 0.14, Alinha::Dir),
            col("Pelo preço", w * 0.14, Alinha::Dir),
        ];
        let mut linhas: Vec<Vec<(String, bool, Cor)>> = r
            .perdas_produto
            .iter()
            .map(|x| {
                let pct = x.parte_perdida() * 100.0;
                vec![
                    cel(&x.nome),
                    cel(qtd_com_unidade(x.qtd, x.unidade)),
                    cel(qtd_com_unidade(x.vendido, x.unidade)),
                    (format!("{pct:.0}%"), pct >= 15.0, if pct >= 15.0 { C_VERMELHO } else { C_TEXTO }),
                    match x.custo {
                        Some(c) => cel_n(brl(c)),
                        None => cel_c("sem custo", C_CINZA),
                    },
                    cel(brl(x.venda)),
                ]
            })
            .collect();
        linhas.push(vec![
            cel_n("Total"),
            cel(""),
            cel(""),
            cel(""),
            (brl(r.perdas_custo()), true, C_VERMELHO),
            cel_n(brl(r.perdas_venda())),
        ]);
        p.tabela(&cols, &linhas);
        p.vazio("% perdido: do que saiu do estoque (vendido + perdido), quanto foi perdido.");
    }

    // Recebimentos
    if !r.recebimentos.is_empty() {
        p.secao("Recebimentos de fiado e encomendas");
        let cols = [
            col("Data e hora", w * 0.20, Alinha::Esq),
            col("Descrição", w * 0.48, Alinha::Esq),
            col("Forma", w * 0.14, Alinha::Esq),
            col("Valor", w * 0.18, Alinha::Dir),
        ];
        let linhas: Vec<Vec<(String, bool, Cor)>> = r
            .recebimentos
            .iter()
            .map(|x| {
                vec![cel(data_hora(x.quando)), cel(&x.descricao), cel(x.forma.nome()), cel_n(brl(x.valor))]
            })
            .collect();
        p.tabela(&cols, &linhas);
    }

    // Movimentos
    if !r.movimentos.is_empty() {
        p.secao("Movimentos de caixa");
        let cols = [
            col("Data e hora", w * 0.20, Alinha::Esq),
            col("Tipo", w * 0.22, Alinha::Esq),
            col("Observação", w * 0.40, Alinha::Esq),
            col("Valor", w * 0.18, Alinha::Dir),
        ];
        let linhas: Vec<Vec<(String, bool, Cor)>> = r
            .movimentos
            .iter()
            .map(|m| {
                let cor = if m.tipo == TipoMov::Sangria { C_VERMELHO } else { C_TEXTO };
                vec![cel(data_hora(m.quando)), cel(m.tipo.nome()), cel(&m.obs), (brl(m.valor), true, cor)]
            })
            .collect();
        p.tabela(&cols, &linhas);
    }

    // Vendas
    p.secao("Vendas");
    if r.vendas.is_empty() {
        p.vazio("Nenhuma venda registrada.");
    } else {
        let cols = [
            col("Nº", w * 0.07, Alinha::Esq),
            col(if r.um_dia() { "Hora" } else { "Data e hora" }, w * if r.um_dia() { 0.08 } else { 0.17 }, Alinha::Esq),
            col("Itens", w * if r.um_dia() { 0.38 } else { 0.29 }, Alinha::Esq),
            col("Pagamento", w * 0.19, Alinha::Esq),
            col("Usuário", w * 0.13, Alinha::Esq),
            col("Total", w * 0.15, Alinha::Dir),
        ];
        let linhas: Vec<Vec<(String, bool, Cor)>> = r
            .vendas
            .iter()
            .map(|v| {
                let quando = if r.um_dia() {
                    v.quando.format("%H:%M").to_string()
                } else {
                    data_hora(v.quando)
                };
                let pg = if v.cliente.is_empty() {
                    v.forma.clone()
                } else {
                    format!("{} ({})", v.forma, v.cliente)
                };
                if v.cancelada {
                    vec![
                        cel_c(v.id.to_string(), C_CINZA),
                        cel_c(quando, C_CINZA),
                        cel_c(&v.itens, C_CINZA),
                        cel_c("CANCELADA", C_VERMELHO),
                        cel_c(&v.usuario, C_CINZA),
                        cel_c(brl(v.total), C_CINZA),
                    ]
                } else {
                    vec![
                        cel(v.id.to_string()),
                        cel(quando),
                        cel(&v.itens),
                        cel(pg),
                        cel(&v.usuario),
                        cel_n(brl(v.total)),
                    ]
                }
            })
            .collect();
        p.tabela(&cols, &linhas);
    }

    let rodape = format!("{} — Relatório {}", r.nome_padaria, r.texto_periodo());
    p.terminar(&rodape)
}

// ======================================================================
// PDF da encomenda (para mandar ao cliente)
// ======================================================================

/// Quebra o texto em linhas que cabem na largura (respeitando as quebras de linha digitadas).
fn quebrar(s: &str, larg: f64, tam: f64, negrito: bool) -> Vec<String> {
    let mut linhas = vec![];
    for par in s.lines() {
        let mut atual = String::new();
        for palavra in par.split_whitespace() {
            let teste = if atual.is_empty() {
                palavra.to_string()
            } else {
                format!("{atual} {palavra}")
            };
            if atual.is_empty() || largura_txt(&teste, tam, negrito) <= larg {
                atual = teste;
            } else {
                linhas.push(atual);
                atual = palavra.to_string();
            }
        }
        linhas.push(atual);
    }
    while linhas.last().is_some_and(|l| l.is_empty()) {
        linhas.pop();
    }
    linhas.into_iter().map(|l| caber(&l, larg, tam, negrito)).collect()
}

/// Nome sugerido para o PDF de uma encomenda: "Encomenda nº 12 - Juliana.pdf".
pub fn nome_arquivo_encomenda(e: &Encomenda) -> String {
    let cliente: String = e
        .cliente
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control())
        .collect();
    let cliente = cliente.trim();
    if cliente.is_empty() {
        format!("Encomenda nº {}.pdf", e.id)
    } else {
        format!("Encomenda nº {} - {}.pdf", e.id, cliente)
    }
}

pub fn gerar_pdf_encomenda(
    e: &Encomenda,
    nome_padaria: &str,
    telefone_padaria: &str,
    endereco_padaria: &str,
    gerado: NaiveDateTime,
) -> Vec<u8> {
    let mut p = Pdf::novo();
    let w = LARG - 2.0 * MARGEM;
    let claro: Cor = (252, 230, 190);

    // Faixa do título
    p.retangulo(0.0, ALT, LARG, 96.0, C_MARROM);
    p.texto(MARGEM, ALT - 40.0, 22.0, true, (255, 255, 255), &caber(nome_padaria, w * 0.62, 22.0, true));
    let contato: Vec<&str> = [telefone_padaria.trim(), endereco_padaria.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    if !contato.is_empty() {
        let c = contato.join("  •  ").replace('\n', ", ");
        p.texto(MARGEM, ALT - 60.0, 9.5, false, claro, &caber(&c, w * 0.66, 9.5, false));
    }
    p.texto(MARGEM, ALT - 80.0, 9.0, false, claro, "Pedido de encomenda");
    p.texto_dir(LARG - MARGEM, ALT - 30.0, 9.0, false, claro, "ENCOMENDA");
    p.texto_dir(LARG - MARGEM, ALT - 54.0, 22.0, true, (255, 255, 255), &format!("Nº {}", e.id));
    p.texto_dir(
        LARG - MARGEM,
        ALT - 74.0,
        8.5,
        false,
        claro,
        &format!("Feita em {}", data_br(e.criada.date())),
    );
    p.y = ALT - 96.0 - 20.0;

    // Cliente e entrega, lado a lado
    let gap = 12.0;
    let bw = (w - gap) / 2.0;
    let bh = 64.0;
    let caixas: [(&str, String, String); 2] = [
        (
            "CLIENTE",
            e.cliente.clone(),
            if e.telefone.trim().is_empty() { "Telefone não informado".into() } else { e.telefone.clone() },
        ),
        (
            if e.endereco.trim().is_empty() { "RETIRADA" } else { "ENTREGA" },
            format!("{}, {}", dia_semana(e.entrega), data_br(e.entrega)),
            if e.hora.is_empty() { "Horário a combinar".into() } else { format!("às {}", e.hora) },
        ),
    ];
    for (i, (rot, l1, l2)) in caixas.iter().enumerate() {
        let x = MARGEM + i as f64 * (bw + gap);
        p.retangulo(x, p.y, bw, bh, C_CREME);
        p.moldura(x, p.y, bw, bh, C_BORDA);
        p.texto(x + 12.0, p.y - 17.0, 7.5, true, C_CINZA, rot);
        p.texto(x + 12.0, p.y - 36.0, 13.0, true, C_MARROM, &caber(l1, bw - 24.0, 13.0, true));
        p.texto(x + 12.0, p.y - 53.0, 10.0, false, C_TEXTO, &caber(l2, bw - 24.0, 10.0, false));
    }
    p.y -= bh + 10.0;

    // Endereço de entrega
    let (rot, linhas_end) = if e.endereco.trim().is_empty() {
        ("LOCAL", vec!["Retirada na padaria".to_string()])
    } else {
        ("ENDEREÇO DE ENTREGA", quebrar(e.endereco.trim(), w - 24.0, 10.5, true))
    };
    let ah = 28.0 + 14.0 * linhas_end.len() as f64;
    p.retangulo(MARGEM, p.y, w, ah, C_CREME);
    p.moldura(MARGEM, p.y, w, ah, C_BORDA);
    p.texto(MARGEM + 12.0, p.y - 17.0, 7.5, true, C_CINZA, rot);
    for (i, l) in linhas_end.iter().enumerate() {
        p.texto(MARGEM + 12.0, p.y - 33.0 - 14.0 * i as f64, 10.5, true, C_TEXTO, l);
    }
    p.y -= ah + 4.0;

    // Itens
    p.secao("Itens do pedido");
    let cols = [
        col("Qtd", w * 0.13, Alinha::Esq),
        col("Item", w * 0.51, Alinha::Esq),
        col("Preço unit.", w * 0.18, Alinha::Dir),
        col("Subtotal", w * 0.18, Alinha::Dir),
    ];
    let linhas: Vec<Vec<(String, bool, Cor)>> = if e.itens.is_empty() {
        vec![vec![
            cel("1"),
            cel(e.descricao.replace('\n', " ")),
            cel(""),
            cel_n(if e.valor > 0.004 { brl(e.valor) } else { "a combinar".into() }),
        ]]
    } else {
        e.itens
            .iter()
            .map(|i| {
                let q = match i.unidade {
                    Unidade::Kg => format!("{} kg", qtd_txt(i.qtd, i.unidade)),
                    Unidade::Un => qtd_txt(i.qtd, i.unidade),
                };
                let (pu, st) = if i.preco_unit > 0.004 {
                    let pu = match i.unidade {
                        Unidade::Kg => format!("{}/kg", brl(i.preco_unit)),
                        Unidade::Un => brl(i.preco_unit),
                    };
                    (cel(pu), cel_n(brl(i.subtotal())))
                } else {
                    (cel_c("—", C_CINZA), cel_c("a combinar", C_CINZA))
                };
                vec![cel(q), cel(&i.nome), pu, st]
            })
            .collect()
    };
    p.tabela(&cols, &linhas);

    // Totais
    p.espaco(110.0);
    p.y -= 8.0;
    let xr = LARG - MARGEM - 4.0;
    let xl = LARG - MARGEM - 240.0;
    let linha_total = |p: &mut Pdf, rot: &str, val: &str, tam: f64, neg: bool, cor: Cor| {
        p.texto(xl, p.y - tam - 2.0, tam, neg, cor, rot);
        p.texto_dir(xr, p.y - tam - 2.0, tam, neg, cor, val);
        p.y -= tam + 7.0;
    };
    if !e.itens.is_empty() && e.taxa_entrega > 0.004 {
        linha_total(&mut p, "Produtos", &brl(e.soma_itens()), 10.0, false, C_TEXTO);
        linha_total(&mut p, "Taxa de entrega", &brl(e.taxa_entrega), 10.0, false, C_TEXTO);
    }
    p.linha(xl, p.y - 1.0, xr, p.y - 1.0, C_BORDA, 1.0);
    p.y -= 4.0;
    if e.valor > 0.004 {
        linha_total(&mut p, "Total", &brl(e.valor), 14.0, true, C_MARROM);
        if e.sinal > 0.004 {
            linha_total(&mut p, "Já pago (sinal)", &brl(e.sinal), 10.0, false, C_VERDE);
        }
        let falta = arred(e.valor - e.sinal);
        if falta > 0.004 {
            linha_total(&mut p, "Falta pagar", &brl(falta), 11.5, true, C_VERMELHO);
        } else {
            linha_total(&mut p, "Situação", "Pago", 11.5, true, C_VERDE);
        }
    } else {
        linha_total(&mut p, "Total", "a combinar", 14.0, true, C_MARROM);
        if e.sinal > 0.004 {
            linha_total(&mut p, "Já pago (sinal)", &brl(e.sinal), 10.0, false, C_VERDE);
        }
    }

    // Observações
    if !e.itens.is_empty() && !e.descricao.trim().is_empty() {
        p.secao("Observações");
        for l in quebrar(e.descricao.trim(), w - 8.0, 10.0, false) {
            p.espaco(15.0);
            p.texto(MARGEM + 4.0, p.y - 11.0, 10.0, false, C_TEXTO, &l);
            p.y -= 15.0;
        }
    }

    // Agradecimento
    p.espaco(50.0);
    p.y -= 26.0;
    p.linha(MARGEM, p.y, LARG - MARGEM, p.y, C_BORDA, 1.0);
    p.y -= 20.0;
    p.texto(MARGEM, p.y, 11.0, true, C_MARROM, "Obrigado pela preferência!");
    p.texto_dir(
        LARG - MARGEM,
        p.y,
        8.5,
        false,
        C_CINZA,
        &format!("Documento sem valor fiscal • gerado em {}", data_hora(gerado)),
    );

    let rodape = format!("{} — Encomenda nº {}", nome_padaria, e.id);
    p.terminar(&rodape)
}

// ======================================================================
// Excel (.xlsx)
// ======================================================================

use rust_xlsxwriter::{ExcelDateTime, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

fn dt_excel(q: NaiveDateTime) -> Result<ExcelDateTime, XlsxError> {
    ExcelDateTime::from_ymd(q.year() as u16, q.month() as u8, q.day() as u8)?.and_hms(
        q.hour() as u16,
        q.minute() as u8,
        q.second() as f64,
    )
}

fn d_excel(d: NaiveDate) -> Result<ExcelDateTime, XlsxError> {
    ExcelDateTime::from_ymd(d.year() as u16, d.month() as u8, d.day() as u8)
}

struct Formatos {
    titulo: Format,
    sub: Format,
    cab: Format,
    negrito: Format,
    moeda: Format,
    moeda_n: Format,
    data: Format,
    data_hora: Format,
    qtd: Format,
    cinza: Format,
    pct: Format,
}

impl Formatos {
    fn novos() -> Formatos {
        let moeda = "\"R$\" #,##0.00";
        Formatos {
            titulo: Format::new().set_bold().set_font_size(16).set_font_color(0x693E1E),
            sub: Format::new().set_font_color(0x82766C),
            cab: Format::new()
                .set_bold()
                .set_font_color(0x693E1E)
                .set_background_color(0xFCE6BE)
                .set_border_bottom(FormatBorder::Thin)
                .set_align(FormatAlign::Center),
            negrito: Format::new().set_bold(),
            moeda: Format::new().set_num_format(moeda),
            moeda_n: Format::new().set_num_format(moeda).set_bold(),
            data: Format::new().set_num_format("dd/mm/yyyy").set_align(FormatAlign::Left),
            data_hora: Format::new().set_num_format("dd/mm/yyyy hh:mm").set_align(FormatAlign::Left),
            qtd: Format::new().set_num_format("#,##0.###"),
            cinza: Format::new().set_font_color(0x82766C),
            pct: Format::new().set_num_format("0%"),
        }
    }
}

fn cabecalho(ws: &mut Worksheet, f: &Formatos, linha: u32, titulos: &[&str]) -> Result<(), XlsxError> {
    for (i, t) in titulos.iter().enumerate() {
        ws.write_string_with_format(linha, i as u16, *t, &f.cab)?;
    }
    Ok(())
}

fn larguras(ws: &mut Worksheet, l: &[f64]) -> Result<(), XlsxError> {
    for (i, w) in l.iter().enumerate() {
        ws.set_column_width(i as u16, *w)?;
    }
    Ok(())
}

pub fn gerar_excel(r: &Resumo, gerado: NaiveDateTime) -> Result<Vec<u8>, XlsxError> {
    let f = Formatos::novos();
    let mut wb = Workbook::new();

    // ---- Resumo ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Resumo")?;
        larguras(ws, &[34.0, 16.0, 16.0, 16.0])?;
        ws.write_string_with_format(0, 0, &r.nome_padaria, &f.titulo)?;
        ws.write_string(1, 0, format!("Relatório de vendas e caixa — {}", r.texto_periodo()))?;
        ws.write_string_with_format(2, 0, format!("Gerado em {}", data_hora(gerado)), &f.sub)?;

        let mut l = 4;
        for (rot, v, moeda) in [
            ("Faturamento (vendas)", r.faturamento, true),
            ("Número de vendas", r.n_vendas as f64, false),
            ("Ticket médio", arred(r.ticket()), true),
            ("Fiado e encomendas recebidos", r.total_receb, true),
            ("Entrou no período", r.entrou(), true),
            ("Descontos dados", r.descontos, true),
            ("Vendas canceladas", r.canceladas as f64, false),
            ("Valor das vendas canceladas", r.canceladas_total, true),
        ] {
            ws.write_string_with_format(l, 0, rot, &f.negrito)?;
            if moeda {
                ws.write_number_with_format(l, 1, v, &f.moeda)?;
            } else {
                ws.write_number(l, 1, v)?;
            }
            l += 1;
        }

        l += 1;
        ws.write_string_with_format(l, 0, "Por forma de pagamento", &f.titulo)?;
        l += 1;
        cabecalho(ws, &f, l, &["Forma", "Vendas", "Recebimentos", "Entrou"])?;
        l += 1;
        for x in &r.formas {
            ws.write_string(l, 0, x.forma.nome())?;
            ws.write_number_with_format(l, 1, x.vendido, &f.moeda)?;
            if x.forma == Pagamento::Fiado {
                ws.write_string_with_format(l, 3, "a receber", &f.cinza)?;
            } else {
                ws.write_number_with_format(l, 2, x.recebido, &f.moeda)?;
                ws.write_number_with_format(l, 3, arred(x.vendido + x.recebido), &f.moeda)?;
            }
            l += 1;
        }
        ws.write_string_with_format(l, 0, "Total", &f.negrito)?;
        ws.write_number_with_format(l, 1, r.faturamento, &f.moeda_n)?;
        ws.write_number_with_format(l, 2, r.total_receb, &f.moeda_n)?;
        ws.write_number_with_format(l, 3, r.entrou(), &f.moeda_n)?;
        l += 2;

        ws.write_string_with_format(l, 0, "Dinheiro na gaveta", &f.titulo)?;
        l += 1;
        for (t, v) in r.gaveta.linhas() {
            ws.write_string(l, 0, t)?;
            ws.write_number_with_format(l, 1, v, &f.moeda)?;
            l += 1;
        }
        ws.write_string_with_format(l, 0, "= Esperado na gaveta", &f.negrito)?;
        ws.write_number_with_format(l, 1, r.gaveta.esperado(), &f.moeda_n)?;
        l += 2;

        if !r.por_usuario.is_empty() {
            ws.write_string_with_format(l, 0, "Vendas por usuário", &f.titulo)?;
            l += 1;
            cabecalho(ws, &f, l, &["Usuário", "Vendas", "Total"])?;
            l += 1;
            for x in &r.por_usuario {
                ws.write_string(l, 0, &x.nome)?;
                ws.write_number(l, 1, x.vendas as f64)?;
                ws.write_number_with_format(l, 2, x.total, &f.moeda)?;
                l += 1;
            }
            l += 1;
        }

        ws.write_string_with_format(l, 0, "Custo e lucro", &f.titulo)?;
        l += 1;
        for (t, v) in [
            ("Vendas de produtos com custo cadastrado", r.receita_com_custo),
            ("− Custo desses produtos", r.custo_vendas),
            ("= Lucro bruto", r.lucro_bruto()),
            ("− Perdas e sobras (pelo custo)", r.perdas_custo()),
            ("= Lucro depois das perdas", r.lucro_final()),
            ("Vendas sem custo cadastrado (fora da conta)", r.receita_sem_custo),
            ("Perdas e sobras (pelo preço de venda)", r.perdas_venda()),
        ] {
            if t.starts_with('=') {
                ws.write_string_with_format(l, 0, t, &f.negrito)?;
                ws.write_number_with_format(l, 1, v, &f.moeda_n)?;
            } else {
                ws.write_string(l, 0, t)?;
                ws.write_number_with_format(l, 1, v, &f.moeda)?;
            }
            l += 1;
        }
        ws.write_string(l, 0, "Margem de lucro bruto")?;
        match r.margem() {
            Some(m) => ws.write_number_with_format(l, 1, m, &f.pct)?,
            None => ws.write_string_with_format(l, 1, "sem custos cadastrados", &f.cinza)?,
        };
    }

    // ---- Vendas ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Vendas")?;
        larguras(ws, &[8.0, 17.0, 60.0, 12.0, 22.0, 12.0, 13.0, 12.0, 18.0])?;
        cabecalho(
            ws,
            &f,
            0,
            &["Nº", "Data e hora", "Itens", "Pagamento", "Cliente", "Desconto", "Total", "Situação", "Usuário"],
        )?;
        for (i, v) in r.vendas.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_number(l, 0, v.id as f64)?;
            ws.write_datetime_with_format(l, 1, dt_excel(v.quando)?, &f.data_hora)?;
            ws.write_string(l, 2, &v.itens)?;
            ws.write_string(l, 3, &v.forma)?;
            ws.write_string(l, 4, &v.cliente)?;
            ws.write_number_with_format(l, 5, v.desconto, &f.moeda)?;
            ws.write_number_with_format(l, 6, v.total, &f.moeda)?;
            ws.write_string(l, 7, if v.cancelada { "Cancelada" } else { "OK" })?;
            ws.write_string(l, 8, &v.usuario)?;
        }
        let n = r.vendas.len() as u32;
        if n > 0 {
            ws.autofilter(0, 0, n, 8)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Itens vendidos ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Itens vendidos")?;
        larguras(ws, &[9.0, 17.0, 30.0, 12.0, 9.0, 14.0, 13.0])?;
        cabecalho(ws, &f, 0, &["Venda nº", "Data e hora", "Produto", "Quantidade", "Unidade", "Preço unitário", "Subtotal"])?;
        for (i, it) in r.itens.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_number(l, 0, it.venda as f64)?;
            ws.write_datetime_with_format(l, 1, dt_excel(it.quando)?, &f.data_hora)?;
            ws.write_string(l, 2, &it.nome)?;
            ws.write_number_with_format(l, 3, it.qtd, &f.qtd)?;
            ws.write_string(l, 4, it.unidade.sigla())?;
            ws.write_number_with_format(l, 5, it.preco, &f.moeda)?;
            ws.write_number_with_format(l, 6, it.subtotal, &f.moeda)?;
        }
        let n = r.itens.len() as u32;
        if n > 0 {
            ws.autofilter(0, 0, n, 6)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Produtos ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Produtos")?;
        larguras(ws, &[32.0, 12.0, 9.0, 14.0, 16.0, 13.0, 13.0, 10.0])?;
        cabecalho(
            ws,
            &f,
            0,
            &["Produto", "Quantidade", "Unidade", "Total", "Após descontos", "Custo", "Lucro", "Margem"],
        )?;
        for (i, x) in r.produtos.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_string(l, 0, &x.nome)?;
            ws.write_number_with_format(l, 1, x.qtd, &f.qtd)?;
            ws.write_string(l, 2, x.unidade.sigla())?;
            ws.write_number_with_format(l, 3, x.total, &f.moeda)?;
            ws.write_number_with_format(l, 4, x.receita, &f.moeda)?;
            match x.lucro() {
                Some(lucro) => {
                    ws.write_number_with_format(l, 5, x.custo, &f.moeda)?;
                    ws.write_number_with_format(l, 6, lucro, &f.moeda)?;
                    if let Some(m) = x.margem() {
                        ws.write_number_with_format(l, 7, m, &f.pct)?;
                    }
                }
                None => {
                    ws.write_string_with_format(l, 5, "sem custo", &f.cinza)?;
                }
            }
        }
        let l = r.produtos.len() as u32 + 1;
        ws.write_string_with_format(l, 0, "Total", &f.negrito)?;
        ws.write_number_with_format(l, 3, r.produtos.iter().map(|p| p.total).sum::<f64>(), &f.moeda_n)?;
        ws.write_number_with_format(l, 4, r.faturamento, &f.moeda_n)?;
        ws.write_number_with_format(l, 5, r.custo_vendas, &f.moeda_n)?;
        ws.write_number_with_format(l, 6, r.lucro_bruto(), &f.moeda_n)?;
        let n = r.produtos.len() as u32;
        if n > 0 {
            ws.autofilter(0, 0, n, 7)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Perdas e sobras ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Perdas e sobras")?;
        larguras(ws, &[17.0, 30.0, 12.0, 9.0, 20.0, 13.0, 15.0])?;
        cabecalho(
            ws,
            &f,
            0,
            &["Data e hora", "Produto", "Quantidade", "Unidade", "Motivo", "Pelo custo", "Pelo preço de venda"],
        )?;
        for (i, x) in r.perdas.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_datetime_with_format(l, 0, dt_excel(x.quando)?, &f.data_hora)?;
            ws.write_string(l, 1, &x.nome)?;
            ws.write_number_with_format(l, 2, x.qtd, &f.qtd)?;
            ws.write_string(l, 3, x.unidade.sigla())?;
            ws.write_string(l, 4, x.motivo.nome())?;
            match x.valor_custo() {
                Some(v) => ws.write_number_with_format(l, 5, v, &f.moeda)?,
                None => ws.write_string_with_format(l, 5, "sem custo", &f.cinza)?,
            };
            ws.write_number_with_format(l, 6, x.valor_venda(), &f.moeda)?;
        }
        let n = r.perdas.len() as u32;
        ws.write_string_with_format(n + 1, 0, "Total", &f.negrito)?;
        ws.write_number_with_format(n + 1, 5, r.perdas_custo(), &f.moeda_n)?;
        ws.write_number_with_format(n + 1, 6, r.perdas_venda(), &f.moeda_n)?;
        if n > 0 {
            ws.autofilter(0, 0, n, 6)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Por dia ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Por dia")?;
        larguras(ws, &[12.0, 16.0, 9.0, 15.0, 15.0, 15.0])?;
        cabecalho(ws, &f, 0, &["Data", "Dia da semana", "Vendas", "Faturamento", "Recebimentos", "Entrou"])?;
        for (i, d) in r.por_dia.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_datetime_with_format(l, 0, d_excel(d.data)?, &f.data)?;
            ws.write_string(l, 1, dia_semana(d.data))?;
            ws.write_number(l, 2, d.vendas as f64)?;
            ws.write_number_with_format(l, 3, d.faturamento, &f.moeda)?;
            ws.write_number_with_format(l, 4, d.recebimentos, &f.moeda)?;
            ws.write_number_with_format(l, 5, d.entrou, &f.moeda)?;
        }
        let l = r.por_dia.len() as u32 + 1;
        ws.write_string_with_format(l, 0, "Total", &f.negrito)?;
        ws.write_number_with_format(l, 2, r.n_vendas as f64, &f.negrito)?;
        ws.write_number_with_format(l, 3, r.faturamento, &f.moeda_n)?;
        ws.write_number_with_format(l, 4, r.total_receb, &f.moeda_n)?;
        ws.write_number_with_format(l, 5, r.entrou(), &f.moeda_n)?;
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Recebimentos ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Recebimentos")?;
        larguras(ws, &[17.0, 46.0, 12.0, 13.0])?;
        cabecalho(ws, &f, 0, &["Data e hora", "Descrição", "Forma", "Valor"])?;
        for (i, x) in r.recebimentos.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_datetime_with_format(l, 0, dt_excel(x.quando)?, &f.data_hora)?;
            ws.write_string(l, 1, &x.descricao)?;
            ws.write_string(l, 2, x.forma.nome())?;
            ws.write_number_with_format(l, 3, x.valor, &f.moeda)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    // ---- Caixa ----
    {
        let ws = wb.add_worksheet();
        ws.set_name("Movimentos de caixa")?;
        larguras(ws, &[17.0, 20.0, 13.0, 40.0])?;
        cabecalho(ws, &f, 0, &["Data e hora", "Tipo", "Valor", "Observação"])?;
        for (i, m) in r.movimentos.iter().enumerate() {
            let l = i as u32 + 1;
            ws.write_datetime_with_format(l, 0, dt_excel(m.quando)?, &f.data_hora)?;
            ws.write_string(l, 1, m.tipo.nome())?;
            ws.write_number_with_format(l, 2, m.valor, &f.moeda)?;
            ws.write_string(l, 3, &m.obs)?;
        }
        ws.set_freeze_panes(1, 0)?;
    }

    wb.save_to_buffer()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn periodos() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        assert_eq!(inicio_semana(d), NaiveDate::from_ymd_opt(2026, 11, 2).unwrap());
        assert_eq!(fim_mes(d), NaiveDate::from_ymd_opt(2026, 11, 30).unwrap());
        assert_eq!(
            somar_meses(NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(), 1),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        assert_eq!(
            somar_meses(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(), -2),
            NaiveDate::from_ymd_opt(2025, 11, 15).unwrap()
        );
        assert_eq!(texto_periodo(inicio_mes(d), fim_mes(d)), "Novembro de 2026");
    }

    #[test]
    fn texto_pdf_com_acentos() {
        assert_eq!(literal("Pão (1)"), "(P\\343o \\(1\\))");
    }

    #[test]
    fn exporta_pdf_e_excel() {
        let dados = crate::telas::dados_demo();
        let h = hoje();
        let r = Resumo::calcular(&dados, inicio_mes(h), fim_mes(h));
        assert!(r.n_vendas > 0);
        let pdf = gerar_pdf(&r, agora());
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let x = gerar_excel(&r, agora()).expect("excel");
        assert!(x.starts_with(b"PK"));
        let um = Resumo::calcular(&dados, h, h);
        assert!(um.um_dia());
        assert_eq!(um.por_dia.len(), 1);
    }

    #[test]
    fn pdf_da_encomenda() {
        let dados = crate::telas::dados_demo();
        for e in &dados.encomendas {
            let pdf = gerar_pdf_encomenda(e, &dados.nome_padaria, "(11) 3333-4444", "Rua das Flores, 100", agora());
            assert!(pdf.starts_with(b"%PDF-1.4"));
            assert!(pdf.ends_with(b"%%EOF\n"));
            assert!(nome_arquivo_encomenda(e).ends_with(".pdf"));
        }
        let l = quebrar("Rua muito comprida número 1234, apartamento 56, bloco B, bairro Centro", 120.0, 10.0, false);
        assert!(l.len() > 1);
        assert!(l.iter().all(|x| largura_txt(x, 10.0, false) <= 120.0));
    }
}
