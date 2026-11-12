//! Importar produtos da nota fiscal do fornecedor (XML da NF-e) e buscar o nome de um
//! código de barras novo no Open Food Facts.

use crate::modelo::*;
use crate::*;
use eframe::egui::{self, Align2, RichText, Vec2};
use std::sync::mpsc;

// ======================================================================
// Leitura do XML
// ======================================================================

/// Um item (linha `<det>`) da nota.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemNota {
    /// Descrição como veio na nota ("REFRIG COCA COLA 2L PET").
    pub descricao: String,
    /// Código de barras válido (o da unidade, se houver). Vazio = "SEM GTIN".
    pub codigo: String,
    /// Código interno do fornecedor.
    pub cod_fornecedor: String,
    pub ncm: String,
    /// Unidade como veio na nota ("UN", "CX", "KG").
    pub unidade: String,
    pub kg: bool,
    pub qtd: f64,
    /// Custo de uma unidade, já com desconto, frete, IPI e ST rateados no item.
    pub custo_un: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Nota {
    /// Chave de acesso (44 dígitos). Pode faltar em XMLs incompletos.
    pub chave: String,
    pub numero: String,
    pub fornecedor: String,
    pub emissao: String,
    pub total: f64,
    pub itens: Vec<ItemNota>,
}

/// Código de barras GTIN (8, 12, 13 ou 14 dígitos) com o dígito verificador certo.
pub fn gtin_valido(s: &str) -> bool {
    let t = s.trim();
    if !matches!(t.len(), 8 | 12 | 13 | 14) || !t.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if t.chars().all(|c| c == '0') {
        return false;
    }
    let d: Vec<u32> = t.chars().map(|c| c.to_digit(10).unwrap()).collect();
    let (corpo, dv) = d.split_at(d.len() - 1);
    let soma: u32 = corpo
        .iter()
        .rev()
        .enumerate()
        .map(|(i, x)| if i % 2 == 0 { x * 3 } else { *x })
        .sum();
    (10 - soma % 10) % 10 == dv[0]
}

fn num_xml(s: &str) -> f64 {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// "REFRIG COCA COLA 2L PET" → "Refrig Coca Cola 2L Pet". Palavras com números ficam como estão.
pub fn nome_bonito(s: &str) -> String {
    s.split_whitespace()
        .map(|p| {
            if p.chars().any(|c| c.is_ascii_digit()) {
                p.to_string()
            } else {
                let min = p.to_lowercase();
                let mut cs = min.chars();
                match cs.next() {
                    Some(c) => c.to_uppercase().chain(cs).collect(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn ler_nfe(xml: &str) -> Result<Nota, String> {
    let xml = xml.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| format!("O arquivo não é um XML válido ({e})."))?;
    let raiz = doc.root_element();
    let inf = raiz
        .descendants()
        .find(|n| n.has_tag_name("infNFe"))
        .ok_or("Este XML não é de uma NF-e (não tem a parte \"infNFe\").")?;
    let filho = |n: roxmltree::Node, nome: &str| -> String {
        n.children()
            .find(|c| c.has_tag_name(nome))
            .and_then(|c| c.text())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let grupo = |nome: &str| inf.children().find(|c| c.has_tag_name(nome));

    let mut nota = Nota {
        chave: inf
            .attribute("Id")
            .unwrap_or("")
            .trim_start_matches("NFe")
            .to_string(),
        ..Default::default()
    };
    if let Some(ide) = grupo("ide") {
        nota.numero = filho(ide, "nNF");
        let dh = filho(ide, "dhEmi");
        let dh = if dh.is_empty() { filho(ide, "dEmi") } else { dh };
        // "2026-11-05T10:20:00-03:00" → "05/11/2026"
        nota.emissao = match (dh.get(0..4), dh.get(5..7), dh.get(8..10)) {
            (Some(a), Some(m), Some(d)) => format!("{d}/{m}/{a}"),
            _ => dh,
        };
    }
    if let Some(emit) = grupo("emit") {
        let fantasia = filho(emit, "xFant");
        nota.fornecedor = if fantasia.is_empty() { filho(emit, "xNome") } else { fantasia };
    }
    if let Some(tot) = grupo("total").and_then(|t| t.children().find(|c| c.has_tag_name("ICMSTot"))) {
        nota.total = num_xml(&filho(tot, "vNF"));
    }

    for det in inf.children().filter(|c| c.has_tag_name("det")) {
        let Some(prod) = det.children().find(|c| c.has_tag_name("prod")) else {
            continue;
        };
        let ean = filho(prod, "cEAN");
        let ean_trib = filho(prod, "cEANTrib");
        // O código da unidade tributável costuma ser o da unidade vendida no balcão
        // (a nota pode vir em caixas, com o código da caixa em cEAN).
        let (codigo, qtd, unidade) = if gtin_valido(&ean_trib) {
            (ean_trib, num_xml(&filho(prod, "qTrib")), filho(prod, "uTrib"))
        } else if gtin_valido(&ean) {
            (ean, num_xml(&filho(prod, "qCom")), filho(prod, "uCom"))
        } else {
            (String::new(), num_xml(&filho(prod, "qCom")), filho(prod, "uCom"))
        };
        let imposto = |nome: &str| -> f64 {
            det.children()
                .filter(|c| c.has_tag_name("imposto"))
                .flat_map(|i| i.descendants())
                .filter(|n| n.has_tag_name(nome))
                .filter_map(|n| n.text())
                .map(num_xml)
                .sum()
        };
        let valor = num_xml(&filho(prod, "vProd")) - num_xml(&filho(prod, "vDesc"))
            + num_xml(&filho(prod, "vFrete"))
            + num_xml(&filho(prod, "vSeg"))
            + num_xml(&filho(prod, "vOutro"))
            + imposto("vIPI")
            + imposto("vICMSST");
        let un = unidade.trim().to_uppercase();
        nota.itens.push(ItemNota {
            descricao: filho(prod, "xProd"),
            codigo,
            cod_fornecedor: filho(prod, "cProd"),
            ncm: filho(prod, "NCM"),
            kg: matches!(un.as_str(), "KG" | "KGS" | "QUILO"),
            unidade: un,
            qtd,
            custo_un: if qtd > 0.0 { valor.max(0.0) / qtd } else { 0.0 },
        });
    }
    if nota.itens.is_empty() {
        return Err("A nota não tem nenhum produto.".into());
    }
    Ok(nota)
}

// ======================================================================
// Janela de importação
// ======================================================================

pub struct LinhaImport {
    pub item: ItemNota,
    pub incluir: bool,
    /// Produto do DultPães que recebe a entrada. None = cadastrar como novo.
    pub produto: Option<u32>,
    pub nome: String,
    pub categoria: String,
    pub qtd: String,
    pub custo: String,
    pub preco: String,
}

pub struct Importacao {
    pub nota: Nota,
    pub linhas: Vec<LinhaImport>,
    pub atualizar_custo: bool,
    pub margem: String,
    /// Quando esta nota já foi importada antes (data da auditoria).
    pub ja_importada: Option<String>,
}

const ASSUNTO_AUDITORIA: &str = "Nota fiscal";

impl App {
    pub fn escolher_xml(&mut self) {
        let Some(arq) = rfd::FileDialog::new()
            .set_title("Escolha o XML da nota fiscal do fornecedor")
            .add_filter("Nota fiscal (XML)", &["xml", "XML"])
            .pick_file()
        else {
            return;
        };
        let texto = match std::fs::read(&arq) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => {
                self.avisar(format!("Não deu para abrir o arquivo: {e}"), false);
                return;
            }
        };
        match ler_nfe(&texto) {
            Ok(nota) => self.importacao = Some(self.preparar_importacao(nota)),
            Err(e) => self.avisar(e, false),
        }
    }

    pub fn preparar_importacao(&self, nota: Nota) -> Importacao {
        preparar(&self.dados, nota)
    }
}

/// Liga cada item da nota a um produto que já existe (pelo código ou pelo nome).
pub fn preparar(dados: &Dados, nota: Nota) -> Importacao {
    // Produto de revenda costuma ir em "Outros"; se não existir, a primeira categoria.
    let categoria = dados
        .nomes_categorias()
        .into_iter()
        .find(|c| sem_acento(c) == "outros")
        .unwrap_or_else(|| dados.primeira_categoria());
    let linhas = nota
        .itens
        .iter()
        .map(|it| {
            let achado = dados.produto_por_codigo(&it.codigo).or_else(|| {
                let chave = sem_acento(&nome_bonito(&it.descricao));
                dados.produtos.iter().find(|p| p.ativo && sem_acento(&p.nome) == chave)
            });
            let un = if it.kg { Unidade::Kg } else { Unidade::Un };
            LinhaImport {
                incluir: true,
                produto: achado.map(|p| p.id),
                nome: nome_bonito(&it.descricao),
                categoria: achado.map(|p| p.categoria.clone()).unwrap_or_else(|| categoria.clone()),
                qtd: qtd_txt(arred3(it.qtd), un),
                custo: num_campo(it.custo_un),
                preco: achado.map(|p| num_campo(p.preco)).unwrap_or_default(),
                item: it.clone(),
            }
        })
        .collect();
    let ja_importada = (!nota.chave.is_empty())
        .then(|| {
            dados
                .auditoria
                .iter()
                .find(|r| r.acao == ASSUNTO_AUDITORIA && r.detalhe.contains(&nota.chave))
                .map(|r| r.quando.format("%d/%m/%Y às %H:%M").to_string())
        })
        .flatten();
    Importacao {
        nota,
        linhas,
        atualizar_custo: true,
        margem: "50".into(),
        ja_importada,
    }
}

/// O que a importação fez (para a auditoria e o aviso).
pub struct Importado {
    pub detalhe: String,
    pub novos: usize,
    pub entradas: usize,
}

/// Confere todas as linhas marcadas e, se estiver tudo certo, cadastra os novos e dá entrada
/// nos existentes. Em caso de erro, não muda nada.
pub fn importar(dados: &mut Dados, imp: &Importacao) -> Result<Importado, String> {
    // 1. Confere tudo antes de mexer nos dados.
    struct Pronto {
        produto: Option<u32>,
        nome: String,
        categoria: String,
        kg: bool,
        codigo: String,
        qtd: f64,
        custo: f64,
        preco: Option<f64>,
    }
    let mut prontos = vec![];
    let mut nomes_novos: Vec<String> = vec![];
    let mut codigos: Vec<(String, Option<u32>)> = vec![];
    for l in imp.linhas.iter().filter(|l| l.incluir) {
        let rotulo = &l.item.descricao;
        let qtd = if l.qtd.trim().is_empty() {
            0.0
        } else {
            match ler_num(&l.qtd).filter(|q| *q >= 0.0) {
                Some(q) => arred3(q),
                None => return Err(format!("Quantidade inválida em \"{rotulo}\".").into()),
            }
        };
        let custo = match ler_num(&l.custo).filter(|c| *c >= 0.0) {
            Some(c) => arred(c),
            None if l.custo.trim().is_empty() => 0.0,
            None => return Err(format!("Custo inválido em \"{rotulo}\".").into()),
        };
        let preco = if l.preco.trim().is_empty() {
            None
        } else {
            match ler_num(&l.preco).filter(|p| *p > 0.0) {
                Some(p) => Some(arred(p)),
                None => return Err(format!("Preço inválido em \"{rotulo}\".").into()),
            }
        };
        let codigo = limpar_codigo(&l.item.codigo);
        if l.produto.is_none() {
            let nome = l.nome.trim().to_string();
            if nome.is_empty() {
                return Err(format!("Dê um nome ao produto \"{rotulo}\".").into());
            }
            if preco.is_none() {
                return Err(format!("Informe o preço de venda de \"{nome}\" (ou use \"Sugerir preços\").").into());
            }
            let chave = sem_acento(&nome);
            if nomes_novos.contains(&chave)
                || dados.produtos.iter().any(|p| p.ativo && sem_acento(&p.nome) == chave)
            {
                return Err(format!(
                        "Já existe um produto chamado \"{nome}\". Escolha esse produto na coluna \
                         \"No DultPães\" ou mude o nome."
                    ).into());
            }
            nomes_novos.push(chave);
        }
        if !codigo.is_empty() {
            let dono = dados.produto_por_codigo(&codigo).map(|p| p.id);
            let outro_na_nota = codigos.iter().find(|(c, _)| *c == codigo).map(|(_, p)| *p);
            if let Some(o) = outro_na_nota {
                if o.is_none() || o != l.produto {
                    return Err(format!("O código {codigo} aparece duas vezes na nota para produtos diferentes.").into());
                }
            }
            if let Some(d) = dono.filter(|d| Some(*d) != l.produto) {
                let nome = dados.produto(d).map(|p| p.nome.clone()).unwrap_or_default();
                return Err(format!("O código {codigo} de \"{rotulo}\" já é do produto \"{nome}\".").into());
            }
            codigos.push((codigo.clone(), l.produto));
        }
        prontos.push(Pronto {
            produto: l.produto,
            nome: l.nome.trim().to_string(),
            categoria: l.categoria.clone(),
            kg: l.item.kg,
            codigo,
            qtd,
            custo,
            preco,
        });
    }
    if prontos.is_empty() {
        return Err("Marque pelo menos um item da nota.".into());
    }
    let atualizar_custo = imp.atualizar_custo;
    let nota = imp.nota.clone();

    // 2. Aplica.
    let (mut novos, mut entradas) = (vec![], vec![]);
    for p in prontos {
        match p.produto {
            Some(id) => {
                let Some(prod) = dados.produto_mut(id) else {
                    continue;
                };
                let antes = prod.clone();
                prod.repor_estoque(p.qtd);
                if atualizar_custo && p.custo > 0.0 {
                    prod.custo = p.custo;
                }
                if let Some(v) = p.preco {
                    prod.preco = v;
                }
                if prod.codigo.is_empty() {
                    prod.codigo = p.codigo;
                }
                let mut txt = antes.nome.clone();
                if prod.controla_estoque && p.qtd > 0.0 {
                    txt += &format!(" +{} {}", qtd_txt(p.qtd, prod.unidade), prod.unidade.sigla());
                }
                let dif = crate::telas::diferencas_produto(&antes, prod)
                    .into_iter()
                    .filter(|d| !d.starts_with("estoque"))
                    .collect::<Vec<_>>();
                if !dif.is_empty() {
                    txt += &format!(" ({})", dif.join("; "));
                }
                entradas.push(txt);
            }
            None => {
                let id = dados.novo_id();
                let unidade = if p.kg { Unidade::Kg } else { Unidade::Un };
                novos.push(format!(
                    "{} ({}/{}, estoque {})",
                    p.nome,
                    brl(p.preco.unwrap_or(0.0)),
                    unidade.sigla(),
                    qtd_txt(p.qtd, unidade)
                ));
                dados.produtos.push(Produto {
                    id,
                    nome: p.nome,
                    categoria: p.categoria,
                    unidade,
                    preco: p.preco.unwrap_or(0.0),
                    estoque: p.qtd,
                    estoque_min: 0.0,
                    ativo: true,
                    controla_estoque: true,
                    custo: p.custo,
                    codigo: p.codigo,
                });
            }
        }
    }
    let mut detalhe = format!(
        "Importou a NF-e nº {} de {}{}",
        if nota.numero.is_empty() { "?" } else { &nota.numero },
        if nota.fornecedor.is_empty() { "fornecedor sem nome" } else { &nota.fornecedor },
        if nota.chave.is_empty() { String::new() } else { format!(" (chave {})", nota.chave) },
    );
    if !novos.is_empty() {
        detalhe += &format!(". Cadastrou: {}", novos.join(", "));
    }
    if !entradas.is_empty() {
        detalhe += &format!(". Entrada em: {}", entradas.join(", "));
    }
    Ok(Importado { detalhe, novos: novos.len(), entradas: entradas.len() })
}

impl App {
    fn aplicar_importacao(&mut self) {
        if self.somente_leitura {
            self.avisar("Esta janela não grava alterações (veja o aviso no alto da tela).", false);
            return;
        }
        let Some(imp) = self.importacao.as_ref() else {
            return;
        };
        match importar(&mut self.dados, imp) {
            Err(e) => self.avisar(e, false),
            Ok(r) => {
                self.auditar(ASSUNTO_AUDITORIA, r.detalhe);
                self.importacao = None;
                self.salvar();
                if let Some(id) = self.prod_sel {
                    self.carregar_form_produto(Some(id));
                }
                self.avisar(
                    format!(
                        "Nota importada: {} produto(s) novo(s), {} com entrada de estoque.",
                        r.novos, r.entradas
                    ),
                    true,
                );
            }
        }
    }


    pub fn janela_importacao(&mut self, ctx: &egui::Context) {
        let mut aberta = true;
        let mut importar = false;
        let mut sugerir = false;
        let categorias = self.dados.nomes_categorias();
        let mut produtos: Vec<(u32, String, f64)> = self
            .dados
            .produtos
            .iter()
            .filter(|p| p.ativo)
            .map(|p| (p.id, p.nome.clone(), p.preco))
            .collect();
        produtos.sort_by_key(|(_, n, _)| sem_acento(n));
        let achar = |id: u32| produtos.iter().find(|(i, _, _)| *i == id);
        let Some(imp) = self.importacao.as_mut() else {
            return;
        };
        let largura = (ctx.screen_rect().width() - 260.0).clamp(820.0, 1150.0);

        egui::Window::new(RichText::new("Importar nota fiscal (XML)").strong().color(MARROM).size(19.0))
            .id(egui::Id::new("janela_nfe"))
            .open(&mut aberta)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::new(98.0, 10.0))
            .min_width(largura)
            .max_width(largura)
            .show(ctx, |ui| {
                let n = &imp.nota;
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(if n.fornecedor.is_empty() { "Fornecedor" } else { &n.fornecedor }).strong());
                    if !n.numero.is_empty() {
                        ui.label(RichText::new(format!("•  Nota nº {}", n.numero)).color(CINZA));
                    }
                    if !n.emissao.is_empty() {
                        ui.label(RichText::new(format!("•  emitida em {}", n.emissao)).color(CINZA));
                    }
                    if n.total > 0.0 {
                        ui.label(RichText::new(format!("•  total {}", brl(n.total))).color(CINZA));
                    }
                    ui.label(RichText::new(format!("•  {} itens", n.itens.len())).color(CINZA));
                });
                if let Some(q) = &imp.ja_importada {
                    ui.label(
                        RichText::new(format!(
                            "Atenção: esta nota já foi importada em {q}. Importar de novo soma o \
                             estoque outra vez."
                        ))
                        .color(VERMELHO)
                        .strong(),
                    );
                }
                ui.label(
                    RichText::new(
                        "Confira cada item. Os que já existem no DultPães recebem a entrada no estoque; \
                         os outros são cadastrados. Para ligar um item a um produto que você já tem \
                         (com outro nome), escolha-o na coluna \"No DultPães\".",
                    )
                    .color(CINZA)
                    .size(13.0),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut imp.atualizar_custo, "Atualizar o custo dos produtos que já existem");
                    ui.add_space(16.0);
                    ui.label("Margem:");
                    ui.add(
                        egui::TextEdit::singleline(&mut imp.margem)
                            .margin(MARGEM_CAMPO)
                            .desired_width(40.0),
                    );
                    ui.label("%");
                    if ui
                        .button("Sugerir preços")
                        .on_hover_text(
                            "Preenche o preço de venda dos produtos novos que estão sem preço: \
                             custo + margem, arredondado para cima de 10 em 10 centavos.",
                        )
                        .clicked()
                    {
                        sugerir = true;
                    }
                });
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .id_salt("nfe_lista")
                    .max_height((ctx.screen_rect().height() - 330.0).max(220.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Grid::new("nfe_grade")
                            .num_columns(7)
                            .striped(true)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                for t in ["", "Na nota", "No DultPães", "Categoria", "Entrada", "Custo un.", "Preço de venda"] {
                                    ui.label(RichText::new(t).strong().color(MARROM));
                                }
                                ui.end_row();
                                for (i, l) in imp.linhas.iter_mut().enumerate() {
                                    ui.push_id(i, |ui| {
                                        ui.checkbox(&mut l.incluir, "");
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_max_width(260.0);
                                        ui.add(egui::Label::new(RichText::new(&l.item.descricao).strong()).wrap());
                                        let cod = if l.item.codigo.is_empty() {
                                            "sem código de barras".to_string()
                                        } else {
                                            format!("código {}", l.item.codigo)
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{cod}  •  {} {} × {}",
                                                qtd_txt(l.item.qtd, if l.item.kg { Unidade::Kg } else { Unidade::Un }),
                                                l.item.unidade.to_lowercase(),
                                                brl(l.item.custo_un)
                                            ))
                                            .color(CINZA)
                                            .size(12.0),
                                        );
                                    });
                                    ui.add_enabled_ui(l.incluir, |ui| {
                                        ui.vertical(|ui| {
                                            let atual = match l.produto {
                                                Some(id) => achar(id).map(|p| p.1.clone()).unwrap_or_default(),
                                                None => "Cadastrar como novo".to_string(),
                                            };
                                            let antes = l.produto;
                                            egui::ComboBox::from_id_salt(("nfe_prod", i))
                                                .selected_text(atual)
                                                .width(220.0)
                                                .height(300.0)
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(&mut l.produto, None, "Cadastrar como novo");
                                                    for (id, nome, _) in &produtos {
                                                        ui.selectable_value(&mut l.produto, Some(*id), nome);
                                                    }
                                                });
                                            if l.produto.is_none() {
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut l.nome)
                                                        .id_salt(("nfe_nome", i))
                                                        .margin(MARGEM_CAMPO)
                                                        .hint_text("nome no caixa")
                                                        .desired_width(220.0),
                                                );
                                            }
                                            if antes != l.produto {
                                                l.preco = match l.produto {
                                                    Some(id) => achar(id).map(|p| num_campo(p.2)).unwrap_or_default(),
                                                    None => String::new(),
                                                };
                                            }
                                        });
                                    });
                                    ui.add_enabled_ui(l.incluir && l.produto.is_none(), |ui| {
                                        egui::ComboBox::from_id_salt(("nfe_cat", i))
                                            .selected_text(l.categoria.clone())
                                            .width(130.0)
                                            .show_ui(ui, |ui| {
                                                for c in &categorias {
                                                    ui.selectable_value(&mut l.categoria, c.clone(), c);
                                                }
                                            });
                                    });
                                    ui.add_enabled_ui(l.incluir, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(&mut l.qtd)
                                                    .id_salt(("nfe_qtd", i))
                                                    .margin(MARGEM_CAMPO)
                                                    .desired_width(60.0),
                                            )
                                            .on_hover_text(
                                                "Quanto entra no estoque. Se a nota veio em caixas, \
                                                 troque pela quantidade de unidades e corrija o custo.",
                                            );
                                            ui.label(RichText::new(if l.item.kg { "kg" } else { "un" }).color(CINZA));
                                        });
                                    });
                                    ui.add_enabled_ui(l.incluir, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut l.custo)
                                                .id_salt(("nfe_custo", i))
                                                .margin(MARGEM_CAMPO)
                                                .desired_width(70.0),
                                        );
                                    });
                                    ui.add_enabled_ui(l.incluir, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut l.preco)
                                                .id_salt(("nfe_preco", i))
                                                .margin(MARGEM_CAMPO)
                                                .hint_text("0,00")
                                                .desired_width(70.0),
                                        );
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let marcados = imp.linhas.iter().filter(|l| l.incluir).count();
                    let novos = imp.linhas.iter().filter(|l| l.incluir && l.produto.is_none()).count();
                    if ui
                        .add_enabled(
                            marcados > 0,
                            botao_cor("Importar", VERDE).min_size(Vec2::new(130.0, 34.0)),
                        )
                        .clicked()
                    {
                        importar = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{novos} produto(s) novo(s)  •  {} com entrada de estoque",
                            marcados - novos
                        ))
                        .color(CINZA),
                    );
                });
            });

        if sugerir {
            if let Some(imp) = self.importacao.as_mut() {
                match ler_num(&imp.margem).filter(|m| *m >= 0.0) {
                    Some(m) => {
                        for l in imp.linhas.iter_mut().filter(|l| l.produto.is_none() && l.preco.trim().is_empty()) {
                            if let Some(c) = ler_num(&l.custo).filter(|c| *c > 0.0) {
                                let p = (c * (1.0 + m / 100.0) * 10.0 - 1e-9).ceil() / 10.0;
                                l.preco = num_campo(p);
                            }
                        }
                    }
                    None => self.avisar("Margem inválida. Use, por exemplo, 50", false),
                }
            }
        }
        if importar {
            self.aplicar_importacao();
        }
        if !aberta {
            self.importacao = None;
        }
    }
}

// ======================================================================
// Open Food Facts: nome de um código de barras novo
// ======================================================================

/// Consulta em andamento (roda numa thread para a tela não travar).
/// O que o Open Food Facts devolveu para um código de barras.
#[derive(Debug, Default, PartialEq)]
pub struct Achado {
    pub nome: Option<String>,
    /// Foto da frente da embalagem, já reduzida e em JPEG (veja `fotos::preparar_foto`).
    pub foto: Option<Vec<u8>>,
}

pub struct Consulta {
    pub codigo: String,
    /// Produto que estava aberto no cadastro quando a busca começou (None = produto novo).
    pub produto: Option<u32>,
    pub rx: mpsc::Receiver<Result<Achado, String>>,
}

/// Maior foto que se baixa da internet (as do Open Food Facts têm bem menos que isto).
const MAX_FOTO_INTERNET: u64 = 8 * 1024 * 1024;

/// Endereço da foto da frente da embalagem. Só aceita endereços https do próprio
/// Open Food Facts (a resposta não pode mandar o programa buscar em outro lugar).
pub fn foto_off(json: &serde_json::Value) -> Option<String> {
    if json.get("status").and_then(|s| s.as_i64()) != Some(1) {
        return None;
    }
    let p = json.get("product")?;
    ["image_front_url", "image_url"]
        .iter()
        .filter_map(|k| p.get(*k).and_then(|v| v.as_str()))
        .map(str::trim)
        .find(|u| {
            u.strip_prefix("https://")
                .and_then(|resto| resto.split('/').next())
                .is_some_and(|host| host == "openfoodfacts.org" || host.ends_with(".openfoodfacts.org"))
        })
        .map(String::from)
}

/// Monta o nome a partir da resposta do Open Food Facts: nome + marca + quantidade.
pub fn nome_off(json: &serde_json::Value) -> Option<String> {
    if json.get("status").and_then(|s| s.as_i64()) != Some(1) {
        return None;
    }
    let p = json.get("product")?;
    let campo = |k: &str| {
        p.get(k)
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let mut nome = campo("product_name_pt")
        .or_else(|| campo("product_name"))
        .or_else(|| campo("generic_name_pt"))?;
    let chave = sem_acento(&nome);
    if let Some(marca) = campo("brands").and_then(|b| b.split(',').next().map(|m| m.trim().to_string())) {
        if !marca.is_empty() && !chave.contains(&sem_acento(&marca)) {
            nome = format!("{nome} {marca}");
        }
    }
    // "400 g ℮" → "400 g" (o ℮ é o sinal de "quantidade estimada" da embalagem).
    let quantidade = campo("quantity").map(|q| {
        let q = q.replace('℮', " ");
        let q = q.trim();
        q.strip_suffix(" e").unwrap_or(q).trim().to_string()
    });
    if let Some(q) = quantidade.filter(|q| !q.is_empty()) {
        let qs = sem_acento(&q).replace(' ', "");
        if !sem_acento(&nome).replace(' ', "").contains(&qs) {
            nome = format!("{nome} {q}");
        }
    }
    Some(nome)
}

fn agente_off() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .user_agent(concat!("DultPaes/", env!("CARGO_PKG_VERSION"), " (app de padaria)"))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Baixa a foto e deixa no formato do programa. Qualquer problema: fica sem foto.
fn baixar_foto(agente: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let mut resp = agente.get(url).call().ok()?;
    if resp.status().as_u16() != 200 {
        return None;
    }
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_FOTO_INTERNET)
        .read_to_vec()
        .ok()?;
    crate::fotos::preparar_foto(&bytes).ok()
}

fn consultar_off(codigo: &str) -> Result<Achado, String> {
    let agente = agente_off();
    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{codigo}.json\
         ?fields=product_name,product_name_pt,generic_name_pt,brands,quantity,\
         image_front_url,image_url"
    );
    let mut resp = agente.get(&url).call().map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    if status == 404 {
        return Ok(Achado::default());
    }
    if status != 200 {
        return Err(format!("o serviço respondeu {status}"));
    }
    let texto = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&texto).map_err(|e| e.to_string())?;
    Ok(Achado {
        nome: nome_off(&json),
        foto: foto_off(&json).and_then(|u| baixar_foto(&agente, &u)),
    })
}

impl App {
    /// Começa a buscar o nome e a foto do código no Open Food Facts (sem travar a tela).
    /// O resultado vai para o produto que está aberto no cadastro agora.
    pub fn buscar_na_internet(&mut self, codigo: &str) {
        let codigo = limpar_codigo(codigo);
        if self.demo || !gtin_valido(&codigo) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let c = codigo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(consultar_off(&c));
        });
        self.consulta = Some(Consulta { codigo, produto: self.prod_sel, rx });
    }

    /// Chamada a cada quadro: aplica a resposta quando ela chega.
    pub fn conferir_consulta(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.consulta else {
            return;
        };
        let res = match c.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("a consulta parou".into()),
        };
        let (codigo, produto) = (c.codigo.clone(), c.produto);
        self.consulta = None;
        // Só preenche se o cadastro ainda está no mesmo produto e com este código.
        let mesmo = self.prod_sel == produto && limpar_codigo(&self.form_prod.codigo) == codigo;
        if !mesmo {
            return;
        }
        match res {
            Ok(achado) => {
                // Nunca troca o que a pessoa já digitou ou escolheu.
                let mut nome_posto = None;
                if let Some(nome) = achado.nome {
                    if self.form_prod.nome.trim().is_empty() {
                        self.form_prod.nome = nome.clone();
                        nome_posto = Some(nome);
                    }
                }
                let mut foto_posta = false;
                if let Some(foto) = achado.foto {
                    if self.form_prod.foto.is_none() {
                        self.form_prod.foto = Some(std::sync::Arc::new(foto));
                        self.form_prod.foto_mudou = true;
                        foto_posta = true;
                    }
                }
                let novo = produto.is_none();
                match (nome_posto, foto_posta) {
                    (Some(nome), true) => self.avisar(
                        format!("Encontrado na internet: {nome}, com foto. Confira e informe o preço."),
                        true,
                    ),
                    (Some(nome), false) => self.avisar(
                        format!("Encontrado na internet: {nome}. Confira o nome e informe o preço."),
                        true,
                    ),
                    (None, true) => self.avisar(
                        "Foto encontrada na internet. Confira e clique em Salvar para gravar.",
                        true,
                    ),
                    (None, false) if novo && self.form_prod.nome.trim().is_empty() => self.avisar(
                        format!("Código {codigo} não está no Open Food Facts: preencha o nome."),
                        true,
                    ),
                    (None, false) => self.avisar(
                        format!("Não achei foto do código {codigo} no Open Food Facts."),
                        true,
                    ),
                }
            }
            Err(_) => self.avisar(
                if produto.is_none() {
                    "Não deu para consultar a internet agora. Preencha o nome à mão."
                } else {
                    "Não deu para consultar a internet agora."
                },
                false,
            ),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<nfeProc xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">
 <NFe><infNFe Id="NFe35261112345678000199550010000012341000012345" versao="4.00">
  <ide><nNF>1234</nNF><dhEmi>2026-11-05T10:20:00-03:00</dhEmi></ide>
  <emit><CNPJ>12345678000199</CNPJ><xNome>DISTRIBUIDORA EXEMPLO LTDA</xNome></emit>
  <det nItem="1"><prod>
    <cProd>A1</cProd><cEAN>17894900011514</cEAN><xProd>REFRIG COLA 2L PET</xProd><NCM>22021000</NCM>
    <uCom>CX</uCom><qCom>2.0000</qCom><vUnCom>60.00</vUnCom><vProd>120.00</vProd>
    <cEANTrib>7894900011517</cEANTrib><uTrib>UN</uTrib><qTrib>12.0000</qTrib>
    <vDesc>6.00</vDesc>
   </prod><imposto><ICMS><ICMS10><vICMSST>6.00</vICMSST></ICMS10></ICMS></imposto></det>
  <det nItem="2"><prod>
    <cProd>B2</cProd><cEAN>SEM GTIN</cEAN><xProd>QUEIJO MUSSARELA</xProd><NCM>04061010</NCM>
    <uCom>KG</uCom><qCom>3.500</qCom><vProd>140.00</vProd>
    <cEANTrib>SEM GTIN</cEANTrib><uTrib>KG</uTrib><qTrib>3.500</qTrib>
   </prod></det>
  <total><ICMSTot><vNF>260.00</vNF></ICMSTot></total>
 </infNFe></NFe>
</nfeProc>"#;

    #[test]
    fn le_nota_fiscal() {
        let n = ler_nfe(XML).unwrap();
        assert_eq!(n.chave, "35261112345678000199550010000012341000012345");
        assert_eq!(n.numero, "1234");
        assert_eq!(n.emissao, "05/11/2026");
        assert_eq!(n.fornecedor, "DISTRIBUIDORA EXEMPLO LTDA");
        assert_eq!(n.itens.len(), 2);
        let a = &n.itens[0];
        // Usa o código e a quantidade da unidade, não da caixa.
        assert_eq!(a.codigo, "7894900011517");
        assert_eq!(a.qtd, 12.0);
        assert!((a.custo_un - 10.0).abs() < 1e-9); // (120 - 6 + 6) / 12
        let b = &n.itens[1];
        assert_eq!(b.codigo, "");
        assert!(b.kg);
        assert!((b.custo_un - 40.0).abs() < 1e-9);
        assert!(ler_nfe("<html/>").is_err());
        assert!(ler_nfe("nada").is_err());
    }

    #[test]
    fn gtin_e_nomes() {
        assert!(gtin_valido("7894900011517"));
        assert!(!gtin_valido("7894900011518"));
        assert!(gtin_valido("17894900011514"));
        assert!(!gtin_valido("SEM GTIN") && !gtin_valido("10") && !gtin_valido("00000000"));
        assert_eq!(nome_bonito("REFRIG COLA 2L  PET"), "Refrig Cola 2L Pet");
        let j: serde_json::Value = serde_json::from_str(
            r#"{"status":1,"product":{"product_name":"Biscoito Recheado","brands":"Marca X, Outra","quantity":"140 g ℮"}}"#,
        )
        .unwrap();
        assert_eq!(nome_off(&j).as_deref(), Some("Biscoito Recheado Marca X 140 g"));
        let j: serde_json::Value = serde_json::from_str(r#"{"status":0}"#).unwrap();
        assert_eq!(nome_off(&j), None);

        // Foto: só endereços https do próprio Open Food Facts.
        let com = |url: &str| serde_json::json!({"status": 1, "product": {"image_front_url": url}});
        let boa = "https://images.openfoodfacts.org/images/products/301/front_pt.400.jpg";
        assert_eq!(foto_off(&com(boa)).as_deref(), Some(boa));
        assert_eq!(foto_off(&com("http://images.openfoodfacts.org/a.jpg")), None);
        assert_eq!(foto_off(&com("https://exemplo.com/openfoodfacts.org/a.jpg")), None);
        assert_eq!(foto_off(&com("https://openfoodfacts.org.exemplo.com/a.jpg")), None);
        assert_eq!(foto_off(&serde_json::json!({"status": 0, "product": {"image_front_url": boa}})), None);
        assert_eq!(foto_off(&serde_json::json!({"status": 1, "product": {}})), None);
    }

    #[test]
    fn importa_cadastra_e_da_entrada() {
        let xml = r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe"><infNFe Id="NFe35261100000000000000550010000000991000000999">
          <ide><nNF>99</nNF></ide><emit><xNome>FORNECEDOR</xNome></emit>
          <det nItem="1"><prod><cEAN>SEM GTIN</cEAN><xProd>LEITE INTEGRAL 1L</xProd><uCom>UN</uCom>
            <qCom>24</qCom><vProd>98.40</vProd><cEANTrib>SEM GTIN</cEANTrib></prod></det>
          <det nItem="2"><prod><cEAN>7894900011517</cEAN><xProd>REFRIG COLA 2L PET</xProd><uCom>UN</uCom>
            <qCom>6</qCom><vProd>66.00</vProd><cEANTrib>7894900011517</cEANTrib><uTrib>UN</uTrib><qTrib>6</qTrib></prod></det>
        </infNFe></NFe>"#;
        let mut d = crate::telas::dados_demo();
        let leite = d.produtos.iter().find(|p| p.nome == "Leite integral 1L").unwrap().clone();
        let qtd_produtos = d.produtos.len();

        let mut imp = preparar(&d, ler_nfe(xml).unwrap());
        assert_eq!(imp.linhas[0].produto, Some(leite.id)); // achou pelo nome
        assert_eq!(imp.linhas[1].produto, None); // novo
        assert!(imp.ja_importada.is_none());

        // Produto novo sem preço: recusa e não muda nada.
        assert!(importar(&mut d, &imp).is_err());
        assert_eq!(d.produtos.len(), qtd_produtos);

        imp.linhas[1].preco = "15,00".into();
        let r = importar(&mut d, &imp).unwrap();
        assert_eq!((r.novos, r.entradas), (1, 1));
        let l = d.produto(leite.id).unwrap();
        assert!((l.estoque - (leite.estoque + 24.0)).abs() < 1e-9);
        assert!((l.custo - 4.10).abs() < 1e-9);
        let novo = d.produto_por_codigo("7894900011517").unwrap().clone();
        assert_eq!(novo.nome, "Refrig Cola 2L Pet");
        assert!((novo.estoque - 6.0).abs() < 1e-9 && (novo.custo - 11.0).abs() < 1e-9);
        assert!((novo.preco - 15.0).abs() < 1e-9);

        // Abrir a mesma nota de novo: avisa e liga o refrigerante pelo código.
        d.auditar(None, ASSUNTO_AUDITORIA, r.detalhe);
        let imp2 = preparar(&d, ler_nfe(xml).unwrap());
        assert!(imp2.ja_importada.is_some());
        assert_eq!(imp2.linhas[1].produto, Some(novo.id));
    }

    /// Consulta de verdade (precisa de internet): `cargo test --release -- --ignored`.
    #[test]
    #[ignore]
    fn consulta_o_open_food_facts() {
        let achado = consultar_off("3017620422003").unwrap();
        println!("achou: {:?}, foto de {:?} bytes", achado.nome, achado.foto.as_ref().map(|f| f.len()));
        assert!(achado.nome.is_some_and(|n| sem_acento(&n).contains("nutella")));
        // A foto veio, é um JPEG e já está reduzida.
        let foto = achado.foto.expect("sem foto");
        let img = image::load_from_memory(&foto).unwrap();
        assert!(img.width() <= crate::fotos::LADO_FOTO && img.height() <= crate::fotos::LADO_FOTO);
        assert_eq!(consultar_off("7890000000007").unwrap(), Achado::default());
    }
}
