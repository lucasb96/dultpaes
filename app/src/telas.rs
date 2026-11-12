//! Telas de produtos, encomendas, fiado, relatório e ajustes.

use crate::calendario::seletor_data;
use crate::modelo::*;
use crate::relatorio::*;
use crate::*;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use eframe::egui::{self, Align, Color32, Layout, RichText, Vec2};
use std::collections::HashSet;

/// Abre um arquivo no programa padrão do Windows, ou mostra-o selecionado na pasta.
pub fn abrir_arquivo(caminho: &std::path::Path, na_pasta: bool) {
    let mut cmd = std::process::Command::new("explorer");
    if na_pasta {
        cmd.arg("/select,").arg(caminho);
    } else {
        cmd.arg(caminho);
    }
    let _ = cmd.spawn();
}

/// "9", "9h", "9h30", "09:30" para "09:30". Vazio continua vazio (sem hora marcada).
pub fn ler_hora(s: &str) -> Option<String> {
    let t: String = s
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if t.is_empty() {
        return Some(String::new());
    }
    let t = t.replace('h', ":");
    let mut partes = t.split(':');
    let h: u32 = partes.next()?.parse().ok()?;
    let m: u32 = match partes.next() {
        None | Some("") => 0,
        Some(x) => x.parse().ok()?,
    };
    if partes.next().is_some_and(|x| !x.is_empty()) {
        return None;
    }
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// "07/11/2026", "7/11/26" ou só "07/11" (este ano; ou o próximo, se a data já passou).
pub fn ler_data(s: &str) -> Option<NaiveDate> {
    let t = s.trim().replace('-', "/").replace('.', "/");
    let partes: Vec<&str> = t.split('/').map(|p| p.trim()).collect();
    let h = hoje();
    let (d, m, a): (u32, u32, Option<i32>) = match partes.as_slice() {
        [d, m] => (d.parse().ok()?, m.parse().ok()?, None),
        [d, m, a] => (d.parse().ok()?, m.parse().ok()?, Some(a.parse().ok()?)),
        _ => return None,
    };
    let ano = match a {
        Some(a) if a < 100 => 2000 + a,
        Some(a) => a,
        None => h.year(),
    };
    let data = NaiveDate::from_ymd_opt(ano, m, d)?;
    if a.is_none() && data < h - Duration::days(60) {
        return NaiveDate::from_ymd_opt(ano + 1, m, d);
    }
    Some(data)
}

/// Itens de uma venda em uma linha: "0,450 kg Pão francês, 2 Café com leite".
fn resumo_itens(itens: &[ItemVenda]) -> String {
    itens
        .iter()
        .map(|i| match i.unidade {
            Unidade::Kg => format!("{} kg {}", peso_txt(i.qtd), i.nome),
            Unidade::Un => format!("{} {}", qtd_txt(i.qtd, i.unidade), i.nome),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// ======================================================================
// Produtos e estoque
// ======================================================================

/// O que mudou num produto, para a auditoria: "preço R$ 16,90 para R$ 17,50".
pub fn diferencas_produto(a: &Produto, b: &Produto) -> Vec<String> {
    let mut v = vec![];
    if a.nome != b.nome {
        v.push(format!("nome \"{}\" para \"{}\"", a.nome, b.nome));
    }
    if a.categoria != b.categoria {
        v.push(format!("categoria {} para {}", a.categoria, b.categoria));
    }
    if a.unidade != b.unidade {
        v.push(format!("vendido por {} para {}", a.unidade.sigla(), b.unidade.sigla()));
    }
    if (a.preco - b.preco).abs() > 0.004 {
        v.push(format!("preço {} para {}", brl(a.preco), brl(b.preco)));
    }
    if (a.custo - b.custo).abs() > 0.004 {
        v.push(format!("custo {} para {}", brl(a.custo), brl(b.custo)));
    }
    if a.codigo != b.codigo {
        let c = |s: &str| if s.is_empty() { "(nenhum)".to_string() } else { s.to_string() };
        v.push(format!("código {} para {}", c(&a.codigo), c(&b.codigo)));
    }
    if a.controla_estoque != b.controla_estoque {
        v.push(if b.controla_estoque {
            "passou a controlar estoque".into()
        } else {
            "deixou de controlar estoque".into()
        });
    }
    if (a.estoque - b.estoque).abs() > 0.0005 {
        v.push(format!(
            "estoque {} para {}",
            qtd_txt(a.estoque, a.unidade),
            qtd_txt(b.estoque, b.unidade)
        ));
    }
    if (a.estoque_min - b.estoque_min).abs() > 0.0005 {
        v.push(format!(
            "mínimo {} para {}",
            qtd_txt(a.estoque_min, a.unidade),
            qtd_txt(b.estoque_min, b.unidade)
        ));
    }
    v
}

/// Recado pequeno e cinza que quebra a linha quando não cabe.
fn nota(ui: &mut egui::Ui, texto: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(texto.into()).size(12.5).color(CINZA)).wrap());
}

impl App {
    pub fn carregar_form_produto(&mut self, id: Option<u32>) {
        self.prod_sel = id;
        self.entrada_txt.clear();
        self.confirmando = None;
        self.form_prod = match id.and_then(|i| self.dados.produto(i)) {
            Some(p) => FormProduto {
                nome: p.nome.clone(),
                categoria: p.categoria.clone(),
                kg: p.unidade == Unidade::Kg,
                preco: num_campo(p.preco),
                custo: p.custo_conhecido().map(num_campo).unwrap_or_default(),
                codigo: p.codigo.clone(),
                controla: p.controla_estoque,
                estoque: if p.controla_estoque {
                    qtd_txt(p.estoque, p.unidade)
                } else {
                    String::new()
                },
                minimo: if p.controla_estoque {
                    qtd_txt(p.estoque_min, p.unidade)
                } else {
                    String::new()
                },
                foto: self.dados.foto(p.id).cloned(),
                foto_mudou: false,
            },
            None => FormProduto::novo(self.dados.primeira_categoria()),
        };
    }

    fn salvar_produto(&mut self) {
        let f = &self.form_prod;
        let nome = f.nome.trim().to_string();
        if nome.is_empty() {
            self.avisar("Informe o nome do produto.", false);
            return;
        }
        let Some(preco) = ler_num(&f.preco).filter(|v| *v >= 0.0) else {
            self.avisar("Preço inválido. Use, por exemplo, 7,50", false);
            return;
        };
        let custo = if f.custo.trim().is_empty() {
            0.0
        } else {
            match ler_num(&f.custo).filter(|v| *v >= 0.0) {
                Some(c) => arred(c),
                None => {
                    self.avisar("Custo inválido. Use, por exemplo, 2,80 (ou deixe vazio).", false);
                    return;
                }
            }
        };
        let chave = sem_acento(&nome);
        let repetido = self
            .dados
            .produtos
            .iter()
            .any(|p| p.ativo && Some(p.id) != self.prod_sel && sem_acento(&p.nome) == chave);
        if repetido {
            self.avisar("Já existe um produto com esse nome.", false);
            return;
        }
        let codigo = limpar_codigo(&f.codigo);
        if let Some(outro) = self
            .dados
            .produto_por_codigo(&codigo)
            .filter(|p| Some(p.id) != self.prod_sel)
        {
            let msg = format!("O código {codigo} já é do produto \"{}\".", outro.nome);
            self.avisar(msg, false);
            return;
        }
        let controla = f.controla;
        let estoque = if controla {
            arred3(ler_num(&f.estoque).unwrap_or(0.0).max(0.0))
        } else {
            0.0
        };
        let minimo = if controla {
            arred3(ler_num(&f.minimo).unwrap_or(0.0).max(0.0))
        } else {
            0.0
        };
        let unidade = if f.kg { Unidade::Kg } else { Unidade::Un };
        let categoria = f.categoria.clone();
        let foto = f.foto.clone();
        let foto_mudou = f.foto_mudou;
        match self.prod_sel {
            Some(id) => {
                let mut mudou = None;
                // O que aconteceu com a foto (para a auditoria).
                let sobre_foto = match (foto_mudou, self.dados.foto(id).is_some(), foto.is_some()) {
                    (true, false, true) => Some("foto adicionada"),
                    (true, true, true) => Some("foto trocada"),
                    (true, true, false) => Some("foto removida"),
                    _ => None,
                };
                if let Some(p) = self.dados.produto_mut(id) {
                    let antes = p.clone();
                    p.nome = nome;
                    p.categoria = categoria;
                    p.unidade = unidade;
                    p.preco = arred(preco);
                    p.custo = custo;
                    p.codigo = codigo;
                    p.controla_estoque = controla;
                    p.estoque = estoque;
                    p.estoque_min = minimo;
                    let mut dif = diferencas_produto(&antes, p);
                    dif.extend(sobre_foto.map(String::from));
                    if !dif.is_empty() {
                        mudou = Some(format!("Alterou {}: {}", antes.nome, dif.join("; ")));
                    }
                    if sobre_foto.is_some() {
                        self.dados.definir_foto(id, foto);
                    }
                }
                if let Some(m) = mudou {
                    self.auditar("Produto", m);
                }
                self.avisar("Produto atualizado.", true);
            }
            None => {
                let id = self.dados.novo_id();
                self.dados.produtos.push(Produto {
                    id,
                    nome,
                    categoria,
                    unidade,
                    preco: arred(preco),
                    estoque,
                    estoque_min: minimo,
                    ativo: true,
                    controla_estoque: controla,
                    custo,
                    codigo,
                });
                self.prod_sel = Some(id);
                let com_foto = foto.is_some();
                if com_foto {
                    self.dados.definir_foto(id, foto);
                }
                if let Some(p) = self.dados.produto(id).cloned() {
                    self.auditar(
                        "Produto",
                        format!(
                            "Cadastrou {} ({}/{}{}{})",
                            p.nome,
                            brl(p.preco),
                            p.unidade.sigla(),
                            if p.controla_estoque {
                                format!(", estoque {}", qtd_txt(p.estoque, p.unidade))
                            } else {
                                String::new()
                            },
                            if com_foto { ", com foto" } else { "" }
                        ),
                    );
                }
                self.avisar("Produto cadastrado.", true);
            }
        }
        self.form_prod.foto_mudou = false;
        self.salvar();
    }

    pub fn tela_produtos(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("form_prod")
            .exact_width(364.0)
            .resizable(false)
            .frame(painel_lateral())
            .show(ctx, |ui| {
                // Com rolagem: em telas baixas o formulário (agora com a foto) não cabe inteiro.
                egui::ScrollArea::vertical()
                    .id_salt("form_prod_rolagem")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    titulo(
                        ui,
                        if self.prod_sel.is_some() {
                            "Editar produto"
                        } else {
                            "Novo produto"
                        },
                    );
                    ui.add_space(6.0);
                    egui::Grid::new("gprod")
                        .num_columns(2)
                        .spacing([10.0, 9.0])
                        .show(ui, |ui| {
                            ui.label("Nome");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.form_prod.nome).margin(MARGEM_CAMPO)
                                    .desired_width(200.0),
                            );
                            if std::mem::take(&mut self.focar_nome_prod) {
                                r.request_focus();
                            }
                            ui.end_row();
                            ui.label("Código");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.form_prod.codigo).margin(MARGEM_CAMPO)
                                    .hint_text("bipe ou digite (opcional)")
                                    .desired_width(200.0),
                            )
                            .on_hover_text(
                                "Clique aqui e passe o leitor no código de barras da embalagem. \
                                 Para itens sem código (pães, salgados), pode criar um código curto, \
                                 como 10, para digitar no caixa.",
                            );
                            // Produto novo com código de barras: Enter (ou o leitor) busca o nome e a foto.
                            let cod = limpar_codigo(&self.form_prod.codigo);
                            let pode_buscar = self.prod_sel.is_none() && crate::nfe::gtin_valido(&cod);
                            if pode_buscar
                                && r.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                && self.form_prod.nome.trim().is_empty()
                            {
                                self.buscar_na_internet(&cod);
                            }
                            ui.end_row();
                            if self.consulta.is_some() {
                                ui.label("");
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Buscando na internet…").color(CINZA).size(12.5),
                                    );
                                });
                                ui.end_row();
                            } else if pode_buscar {
                                ui.label("");
                                if ui
                                    .small_button("Buscar nome e foto na internet")
                                    .on_hover_text(
                                        "Procura este código de barras no Open Food Facts \
                                         (base gratuita de produtos alimentícios)",
                                    )
                                    .clicked()
                                {
                                    self.buscar_na_internet(&cod);
                                }
                                ui.end_row();
                            }
                            ui.label("Categoria");
                            egui::ComboBox::from_id_salt("cat_prod")
                                .selected_text(self.form_prod.categoria.clone())
                                .width(200.0)
                                .show_ui(ui, |ui| {
                                    for c in self.dados.nomes_categorias() {
                                        let rotulo = c.clone();
                                        ui.selectable_value(&mut self.form_prod.categoria, c, rotulo);
                                    }
                                });
                            ui.end_row();
                            ui.label("Vendido por");
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut self.form_prod.kg, false, "Unidade");
                                ui.radio_value(&mut self.form_prod.kg, true, "Quilo");
                            });
                            ui.end_row();
                            ui.label("Preço (R$)");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.form_prod.preco).margin(MARGEM_CAMPO)
                                    .hint_text("0,00")
                                    .desired_width(100.0),
                            );
                            ui.end_row();
                            ui.label("Custo (R$)");
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.form_prod.custo).margin(MARGEM_CAMPO)
                                        .hint_text("0,00")
                                        .desired_width(100.0),
                                )
                                .on_hover_text(
                                    "Quanto custa fazer ou comprar uma unidade (ou um quilo): \
                                     ingredientes, embalagem. Serve para calcular o lucro.",
                                );
                                let preco = ler_num(&self.form_prod.preco).unwrap_or(0.0);
                                match ler_num(&self.form_prod.custo).filter(|c| *c > 0.004) {
                                    Some(c) if preco > 0.004 => {
                                        let m = (preco - c) / preco;
                                        let cor = if m < 0.0 {
                                            VERMELHO
                                        } else if m < 0.2 {
                                            Color32::from_rgb(200, 120, 20)
                                        } else {
                                            VERDE
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "Lucro de {} por {} ({:.0}%)",
                                                brl(preco - c),
                                                if self.form_prod.kg { "quilo" } else { "unidade" },
                                                m * 100.0
                                            ))
                                            .color(cor)
                                            .size(12.5),
                                        );
                                    }
                                    _ => {
                                        ui.label(
                                            RichText::new("Opcional: serve para calcular o lucro")
                                                .color(CINZA)
                                                .size(12.0),
                                        );
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("Estoque");
                            ui.checkbox(&mut self.form_prod.controla, "Controlar estoque")
                                .on_hover_text(
                                    "Desmarque para itens feitos na hora, como café e pão na chapa: \
                                     eles não têm contagem de estoque.",
                                );
                            ui.end_row();
                            if self.form_prod.controla {
                                ui.label("Estoque atual");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.form_prod.estoque).margin(MARGEM_CAMPO)
                                        .hint_text("0")
                                        .desired_width(100.0),
                                );
                                ui.end_row();
                                ui.label("Estoque mínimo");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.form_prod.minimo).margin(MARGEM_CAMPO)
                                        .hint_text("0")
                                        .desired_width(100.0),
                                )
                                .on_hover_text("Quando o estoque chegar a este valor, o app avisa");
                                ui.end_row();
                            }
                        });
                    if !self.form_prod.controla {
                        ui.label(
                            RichText::new(
                                "Sem contagem de estoque: bom para café, pão na chapa e outros itens \
                                 feitos na hora.",
                            )
                            .size(12.5)
                            .color(CINZA),
                        );
                    }
                    ui.add_space(8.0);
                    self.campo_foto(ui);
                    ui.add_space(10.0);
                    let mut salvar = false;
                    let mut novo = false;
                    let mut excluir = None;
                    ui.horizontal(|ui| {
                        if ui
                            .add(botao_cor("Salvar", VERDE).min_size(Vec2::new(100.0, 34.0)))
                            .clicked()
                        {
                            salvar = true;
                        }
                        if ui.button("Novo").clicked() {
                            novo = true;
                        }
                        if let Some(id) = self.prod_sel {
                            if botao_confirmar(
                                ui,
                                &mut self.confirmando,
                                format!("produto-{id}"),
                                "Excluir",
                                "Excluir mesmo?",
                                false,
                            ) {
                                excluir = Some(id);
                            }
                        }
                    });
                    if salvar {
                        self.salvar_produto();
                    }
                    if novo {
                        self.carregar_form_produto(None);
                    }
                    if let Some(id) = excluir {
                        let mut nome = String::new();
                        if let Some(p) = self.dados.produto_mut(id) {
                            p.ativo = false;
                            nome = p.nome.clone();
                        }
                        // Produto fora do catálogo não precisa mais da foto.
                        self.dados.definir_foto(id, None);
                        self.auditar("Produto", format!("Excluiu {nome} do catálogo"));
                        self.salvar();
                        self.carregar_form_produto(None);
                        self.avisar("Produto removido do catálogo.", true);
                    }

                    let sel = self
                        .prod_sel
                        .filter(|id| self.dados.produto(*id).is_some_and(|p| p.controla_estoque));
                    if let Some(id) = sel {
                        ui.add_space(16.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Entrada de estoque / produção")
                                .strong()
                                .color(MARROM),
                        );
                        ui.label(
                            RichText::new("Some ao estoque o que saiu do forno ou chegou do fornecedor.")
                                .size(12.5)
                                .color(CINZA),
                        );
                        let mut lancar = false;
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.entrada_txt).margin(MARGEM_CAMPO)
                                    .hint_text("quantidade")
                                    .desired_width(100.0),
                            );
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                lancar = true;
                            }
                            if ui.add(botao_cor("Lançar entrada", AZUL)).clicked() {
                                lancar = true;
                            }
                        });
                        if lancar {
                            match ler_num(&self.entrada_txt).filter(|q| *q > 0.0) {
                                Some(q) => {
                                    let mut info = None;
                                    if let Some(p) = self.dados.produto_mut(id) {
                                        p.repor_estoque(q);
                                        info = Some((p.nome.clone(), qtd_txt(p.estoque, p.unidade), p.unidade));
                                    }
                                    if let Some((nome, est, un)) = info {
                                        self.auditar(
                                            "Estoque",
                                            format!(
                                                "Entrada de {} {} em {nome} (estoque agora {est})",
                                                qtd_txt(q, un),
                                                un.sigla()
                                            ),
                                        );
                                        self.form_prod.estoque = est.clone();
                                        self.avisar(format!("{nome}: estoque agora é {est}"), true);
                                    }
                                    self.entrada_txt.clear();
                                    self.salvar();
                                }
                                None => self.avisar("Digite uma quantidade válida.", false),
                            }
                        }
                    }
                    });
            });

        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                let mut enter_busca = false;
                ui.horizontal(|ui| {
                    titulo(ui, "Produtos e estoque");
                    ui.add_space(12.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.busca_prod).margin(MARGEM_CAMPO)
                            .hint_text("Buscar nome ou bipar código…")
                            .desired_width(230.0),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter_busca = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(botao_cor("Importar nota", AZUL))
                            .on_hover_text(
                                "Abra o XML da nota fiscal do fornecedor: cadastra os produtos novos                                  e dá entrada no estoque dos que já existem, com o custo da nota",
                            )
                            .clicked()
                        {
                            self.escolher_xml();
                        }
                        if ui
                            .add(botao_cor("Perdas e sobras", MARROM_CLARO))
                            .on_hover_text(
                                "Lançar o que sobrou, estragou ou queimou: sai do estoque e \
                                 aparece no relatório",
                            )
                            .clicked()
                        {
                            self.perdas_aberta = true;
                        }
                    });
                });
                // Filtro por categoria (igual ao do caixa).
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(self.cat_prod.is_none(), "Todas").clicked() {
                        self.cat_prod = None;
                    }
                    for c in self.dados.nomes_categorias() {
                        if ui
                            .selectable_label(self.cat_prod.as_deref() == Some(c.as_str()), &c)
                            .clicked()
                        {
                            self.cat_prod = Some(c);
                        }
                    }
                    ui.add_space(12.0);
                    ui.checkbox(&mut self.so_baixo, "Só estoque baixo");
                });
                ui.label(
                    RichText::new(
                        "Clique no nome de um produto para editar o preço, o custo ou lançar produção.",
                    )
                    .color(CINZA)
                    .size(12.5),
                );
                ui.add_space(6.0);
                // Enter (ou o leitor de código de barras) na busca: abre o produto daquele
                // código; se o código for novo, começa o cadastro com ele preenchido.
                if enter_busca && parece_codigo(&self.busca_prod) {
                    let codigo = limpar_codigo(&self.busca_prod);
                    match self.dados.produto_por_codigo(&codigo).map(|p| p.id) {
                        Some(id) => self.carregar_form_produto(Some(id)),
                        None => {
                            self.carregar_form_produto(None);
                            self.form_prod.codigo = codigo.clone();
                            self.focar_nome_prod = true;
                            self.avisar(
                                format!("Código {codigo} novo: preencha o nome e o preço e salve."),
                                true,
                            );
                            self.buscar_na_internet(&codigo);
                        }
                    }
                    self.busca_prod.clear();
                }
                let busca = sem_acento(self.busca_prod.trim());
                let busca_cod = limpar_codigo(&self.busca_prod);
                let mut lista: Vec<Produto> = self
                    .dados
                    .produtos
                    .iter()
                    .filter(|p| p.ativo)
                    .filter(|p| {
                        busca.is_empty()
                            || sem_acento(&p.nome).contains(&busca)
                            || (!busca_cod.is_empty() && p.codigo.contains(&busca_cod))
                    })
                    .filter(|p| !self.so_baixo || p.estoque_baixo())
                    .filter(|p| self.cat_prod.as_ref().is_none_or(|c| &p.categoria == c))
                    .cloned()
                    .collect();
                lista.sort_by(|a, b| {
                    let ia = self.dados.ordem_categoria(&a.categoria);
                    let ib = self.dados.ordem_categoria(&b.categoria);
                    ia.cmp(&ib).then(a.nome.cmp(&b.nome))
                });
                let mut editar = None;
                cartao(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("tprod")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if lista.is_empty() {
                                ui.label(RichText::new("Nenhum produto aqui.").color(CINZA));
                                return;
                            }
                            egui::Grid::new("tabela_prod")
                                .striped(true)
                                .num_columns(7)
                                .spacing([12.0, 8.0])
                                .min_col_width(50.0)
                                .show(ui, |ui| {
                                    for h in [
                                        "Produto", "Categoria", "Preço", "Custo e margem", "Estoque",
                                        "Mínimo", "",
                                    ] {
                                        ui.label(RichText::new(h).strong().color(MARROM));
                                    }
                                    ui.end_row();
                                    for p in &lista {
                                        let sel = self.prod_sel == Some(p.id);
                                        if ui
                                            .selectable_label(sel, RichText::new(&p.nome).strong())
                                            .clicked()
                                        {
                                            editar = Some(p.id);
                                        }
                                        ui.label(&p.categoria);
                                        ui.label(format!("{}/{}", brl(p.preco), p.unidade.sigla()));
                                        match (p.custo_conhecido(), p.margem()) {
                                            (Some(c), Some(m)) => {
                                                let cor = if m < 0.0 {
                                                    VERMELHO
                                                } else if m < 0.2 {
                                                    Color32::from_rgb(200, 120, 20)
                                                } else {
                                                    VERDE
                                                };
                                                ui.horizontal(|ui| {
                                                    ui.label(brl(c));
                                                    ui.label(
                                                        RichText::new(format!("{:.0}%", m * 100.0))
                                                            .color(cor)
                                                            .strong(),
                                                    );
                                                })
                                                .response
                                                .on_hover_text(format!(
                                                    "Lucro de {} em cada {} vendido",
                                                    brl(p.preco - c),
                                                    if p.unidade == Unidade::Kg { "quilo" } else { "item" }
                                                ));
                                            }
                                            (Some(c), None) => {
                                                ui.label(brl(c));
                                            }
                                            _ => {
                                                ui.label(RichText::new("não informado").color(CINZA).size(13.0));
                                            }
                                        }
                                        if !p.controla_estoque {
                                            ui.label(RichText::new("—").color(CINZA))
                                                .on_hover_text("Sem contagem de estoque");
                                            ui.label(RichText::new("—").color(CINZA));
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        let est = format!(
                                            "{} {}",
                                            qtd_txt(p.estoque, p.unidade),
                                            p.unidade.sigla()
                                        );
                                        if p.estoque_baixo() {
                                            ui.label(RichText::new(est).color(VERMELHO).strong());
                                        } else {
                                            ui.label(est);
                                        }
                                        ui.label(qtd_txt(p.estoque_min, p.unidade));
                                        if p.estoque_baixo() {
                                            ui.label(
                                                RichText::new(" Repor ")
                                                    .background_color(VERMELHO)
                                                    .color(BRANCO)
                                                    .size(12.0),
                                            );
                                        } else {
                                            ui.label("");
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                });
                if let Some(id) = editar {
                    self.carregar_form_produto(Some(id));
                }
            });
    }
}

// ======================================================================
// Fiado
// ======================================================================
impl App {
    fn receber_fiado(&mut self, cid: u32) {
        if self.somente_leitura {
            self.salvar();
            return;
        }
        match ler_num(&self.receber_txt).filter(|v| *v > 0.0) {
            Some(v) => {
                let v = arred(v);
                let forma = self.forma_receber;
                let id = self.dados.novo_id();
                self.dados.recebimentos.push(Recebimento {
                    id,
                    cliente_id: cid,
                    quando: agora(),
                    valor: v,
                    forma,
                });
                let mut nome = String::new();
                if let Some(c) = self.dados.cliente_mut(cid) {
                    c.saldo = arred(c.saldo - v);
                    nome = format!("{} (agora deve {})", c.nome, brl(c.saldo));
                }
                self.auditar("Fiado", format!("Recebeu {} de {nome} ({})", brl(v), forma.nome()));
                self.receber_txt.clear();
                self.forma_receber = Pagamento::Dinheiro;
                self.salvar();
                self.avisar(
                    format!("Pagamento de {} recebido ({}).", brl(v), forma.nome()),
                    true,
                );
            }
            None => self.avisar("Digite o valor recebido.", false),
        }
    }

    fn salvar_limite(&mut self, cid: u32) {
        let Some((_, t)) = self.limite_edit.clone() else {
            return;
        };
        let novo = if t.trim().is_empty() {
            0.0
        } else {
            match ler_num(&t).filter(|v| *v >= 0.0) {
                Some(v) => arred(v),
                None => {
                    self.avisar("Limite inválido.", false);
                    return;
                }
            }
        };
        let Some(c) = self.dados.cliente_mut(cid) else {
            return;
        };
        if (c.limite - novo).abs() < 0.005 {
            return;
        }
        let antes = c.limite;
        c.limite = novo;
        let nome = c.nome.clone();
        let txt = |v: f64| if v > 0.004 { brl(v) } else { "sem limite".to_string() };
        self.auditar(
            "Fiado",
            format!("Limite de crédito de {nome}: {} para {}", txt(antes), txt(novo)),
        );
        self.limite_edit = None;
        self.salvar();
        self.avisar(format!("Limite de {nome} salvo."), true);
    }

    /// Abre o WhatsApp do cliente com um lembrete da conta do fiado.
    fn cobrar_whatsapp(&mut self, ctx: &egui::Context, cid: u32) {
        let Some(c) = self.dados.cliente(cid).cloned() else {
            return;
        };
        let desde = match self.dados.devendo_desde(cid) {
            Some(d) => format!(" (desde {})", data_br(d)),
            None => String::new(),
        };
        let texto = format!(
            "Olá, {}! Aqui é da {}. Passando para lembrar que a sua conta no fiado está em {}{}. \
             Quando puder, é só passar aqui na padaria ou pagar por Pix. Obrigado!",
            c.nome.split_whitespace().next().unwrap_or(&c.nome),
            self.dados.nome_padaria,
            brl(c.saldo),
            desde
        );
        match link_whatsapp(&c.telefone, &texto) {
            Some(url) => {
                if !self.demo {
                    let _ = std::process::Command::new("rundll32")
                        .args(["url.dll,FileProtocolHandler", &url])
                        .spawn();
                }
                self.auditar(
                    "Fiado",
                    format!("Enviou cobrança pelo WhatsApp para {} ({})", c.nome, brl(c.saldo)),
                );
                self.salvar_quieto();
                self.avisar(
                    format!("Abrindo o WhatsApp de {}… confira a mensagem e toque em enviar.", c.nome),
                    true,
                );
            }
            None => {
                ctx.copy_text(texto);
                self.avisar(
                    "Telefone sem DDD: a mensagem foi copiada. Cole no WhatsApp (Ctrl+V) ou corrija o telefone.",
                    false,
                );
            }
        }
    }

    pub fn tela_fiado(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("det_cli")
            .exact_width(440.0)
            .resizable(false)
            .frame(painel_lateral())
            .show(ctx, |ui| {
                let Some(cid) = self.cli_sel.filter(|c| self.dados.cliente(*c).is_some()) else {
                    titulo(ui, "Conta do cliente");
                    ui.label(
                        RichText::new(
                            "Escolha um cliente na lista para ver a conta e receber pagamentos.",
                        )
                        .color(CINZA),
                    );
                    return;
                };
                let c = self.dados.cliente(cid).cloned().unwrap_or_default();
                titulo(ui, &c.nome);
                if !c.telefone.is_empty() {
                    ui.label(RichText::new(&c.telefone).color(CINZA));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Saldo devedor:");
                    ui.label(
                        RichText::new(brl(c.saldo))
                            .size(24.0)
                            .strong()
                            .color(if c.saldo > 0.004 { VERMELHO } else { VERDE }),
                    );
                });
                if let Some(desde) = self.dados.devendo_desde(cid) {
                    let dias = (hoje() - desde).num_days();
                    let atrasado = dias > DIAS_FIADO_ATRASADO;
                    ui.label(
                        RichText::new(format!(
                            "Devendo desde {} ({}){}",
                            data_br(desde),
                            if dias == 1 { "1 dia".to_string() } else { format!("{dias} dias") },
                            if atrasado { ": conta atrasada" } else { "" }
                        ))
                        .color(if atrasado { VERMELHO } else { CINZA })
                        .strong(),
                    );
                }
                if c.saldo > 0.004 {
                    let tem_tel = telefone_whatsapp(&c.telefone).is_some();
                    if ui
                        .add(botao_cor(
                            "Cobrar pelo WhatsApp",
                            if tem_tel { VERDE_WHATS } else { CINZA },
                        ))
                        .on_hover_text(if tem_tel {
                            "Abre a conversa com um lembrete educado da conta já escrito"
                        } else {
                            "Telefone sem DDD: o clique copia a mensagem para colar no WhatsApp"
                        })
                        .clicked()
                    {
                        self.cobrar_whatsapp(ui.ctx(), cid);
                    }
                }

                // Limite de crédito (só o administrador muda).
                ui.add_space(6.0);
                ui.label(RichText::new("Limite de crédito").strong());
                if self.limite_edit.as_ref().is_none_or(|(id, _)| *id != cid) {
                    let t = if c.limite > 0.004 { num_campo(c.limite) } else { String::new() };
                    self.limite_edit = Some((cid, t));
                }
                if self.eh_admin() {
                    let mut salvar_limite = false;
                    ui.horizontal(|ui| {
                        let (_, t) = self.limite_edit.as_mut().unwrap();
                        let r = ui.add(
                            egui::TextEdit::singleline(t)
                                .margin(MARGEM_CAMPO)
                                .hint_text("sem limite")
                                .desired_width(100.0),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            salvar_limite = true;
                        }
                        if ui.button("Salvar limite").clicked() {
                            salvar_limite = true;
                        }
                    });
                    if salvar_limite {
                        self.salvar_limite(cid);
                    }
                    ui.label(
                        RichText::new("Deixe vazio para não ter limite.").color(CINZA).size(12.5),
                    );
                } else {
                    ui.label(if c.limite > 0.004 { brl(c.limite) } else { "Sem limite".into() });
                }
                if let Some(disp) = c.disponivel() {
                    ui.label(
                        RichText::new(if c.saldo > c.limite + 0.004 {
                            format!("Acima do limite em {}.", brl(c.saldo - c.limite))
                        } else {
                            format!("Ainda pode comprar {} fiado.", brl(disp))
                        })
                        .color(if c.saldo > c.limite + 0.004 { VERMELHO } else { VERDE }),
                    );
                }

                ui.add_space(8.0);
                ui.label(RichText::new("Receber pagamento").strong());
                let mut receber = false;
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.receber_txt).margin(MARGEM_CAMPO)
                            .hint_text("valor pago")
                            .desired_width(90.0),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        receber = true;
                    }
                    if c.saldo > 0.004
                        && ui
                            .button("Tudo")
                            .on_hover_text("Preencher com a conta toda")
                            .clicked()
                    {
                        self.receber_txt = num_campo(c.saldo);
                    }
                });
                escolher_forma(ui, &mut self.forma_receber);
                if ui
                    .add(botao_cor("Receber pagamento", VERDE).min_size(Vec2::new(180.0, 32.0)))
                    .clicked()
                {
                    receber = true;
                }
                if receber {
                    self.receber_fiado(cid);
                }
                let mut remover = false;
                if c.saldo.abs() < 0.005 {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if botao_confirmar(
                            ui,
                            &mut self.confirmando,
                            format!("cliente-{cid}"),
                            "Remover cliente",
                            "Remover mesmo?",
                            true,
                        ) {
                            remover = true;
                        }
                    });
                }
                if remover {
                    self.dados.clientes.retain(|x| x.id != cid);
                    self.auditar(
                        "Fiado",
                        format!("Removeu o cliente {} (devia {})", c.nome, brl(c.saldo)),
                    );
                    self.cli_sel = None;
                    self.salvar();
                    self.avisar(format!("{} foi removido da lista.", c.nome), true);
                    return;
                }
                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Histórico").strong().color(MARROM));
                let mut hist: Vec<(NaiveDateTime, String, f64)> = self
                    .dados
                    .vendas
                    .iter()
                    .filter(|v| v.cliente_id == Some(cid) && !v.cancelada)
                    .map(|v| {
                        (
                            v.quando,
                            format!("Compra nº {}: {}", v.id, resumo_itens(&v.itens)),
                            v.valor_em(Pagamento::Fiado),
                        )
                    })
                    .chain(
                        self.dados
                            .recebimentos
                            .iter()
                            .filter(|r| r.cliente_id == cid)
                            .map(|r| {
                                (r.quando, format!("Pagamento ({})", r.forma.nome()), -r.valor)
                            }),
                    )
                    .collect();
                hist.sort_by(|a, b| b.0.cmp(&a.0));
                egui::ScrollArea::vertical()
                    .id_salt("hist")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if hist.is_empty() {
                            ui.label(RichText::new("Sem movimentação.").color(CINZA));
                        }
                        for (q, d, v) in hist {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(q.format("%d/%m %H:%M").to_string())
                                        .color(CINZA)
                                        .size(12.5),
                                );
                                if v >= 0.0 {
                                    ui.label(
                                        RichText::new(format!("+ {}", brl(v)))
                                            .color(VERMELHO)
                                            .strong(),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(format!("− {}", brl(-v)))
                                            .color(VERDE)
                                            .strong(),
                                    );
                                }
                            });
                            ui.add(egui::Label::new(RichText::new(d).size(13.0)).truncate());
                            ui.separator();
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                titulo(ui, "Fiado — contas de clientes");
                ui.add_space(6.0);
                let mut cadastrar = false;
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Novo cliente").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.novo_cli_nome).margin(MARGEM_CAMPO)
                                .hint_text("Nome")
                                .desired_width(220.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.novo_cli_tel).margin(MARGEM_CAMPO)
                                .hint_text("Telefone")
                                .desired_width(150.0),
                        );
                        if ui.add(botao_cor("Cadastrar", VERDE)).clicked() {
                            cadastrar = true;
                        }
                    });
                });
                if cadastrar {
                    if self.novo_cli_nome.trim().is_empty() {
                        self.avisar("Informe o nome do cliente.", false);
                    } else {
                        let id = self.dados.novo_id();
                        self.dados.clientes.push(Cliente {
                            id,
                            nome: self.novo_cli_nome.trim().to_string(),
                            telefone: self.novo_cli_tel.trim().to_string(),
                            saldo: 0.0,
                            limite: 0.0,
                        });
                        let nome = self.novo_cli_nome.trim().to_string();
                        self.auditar("Fiado", format!("Cadastrou o cliente {nome}"));
                        self.novo_cli_nome.clear();
                        self.novo_cli_tel.clear();
                        self.cli_sel = Some(id);
                        self.salvar();
                        self.avisar("Cliente cadastrado.", true);
                    }
                }
                ui.add_space(10.0);
                let total: f64 = self.dados.clientes.iter().map(|c| c.saldo.max(0.0)).sum();
                let devendo = self.dados.clientes.iter().filter(|c| c.saldo > 0.004).count();
                // Há quantos dias cada cliente deve (pela compra fiado mais antiga não paga).
                let dias_devendo: std::collections::HashMap<u32, i64> = self
                    .dados
                    .clientes
                    .iter()
                    .filter_map(|c| {
                        self.dados.devendo_desde(c.id).map(|d| (c.id, (hoje() - d).num_days()))
                    })
                    .collect();
                let atrasado = |id: u32| dias_devendo.get(&id).is_some_and(|d| *d > DIAS_FIADO_ATRASADO);
                let n_atrasados = self.dados.clientes.iter().filter(|c| atrasado(c.id)).count();
                ui.columns(3, |cols| {
                    indicador(&mut cols[0], "Total a receber", brl(total), VERMELHO);
                    indicador(&mut cols[1], "Clientes devendo", devendo.to_string(), MARROM);
                    indicador(
                        &mut cols[2],
                        &format!("Atrasados (mais de {DIAS_FIADO_ATRASADO} dias)"),
                        n_atrasados.to_string(),
                        if n_atrasados > 0 { VERMELHO } else { VERDE },
                    );
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.busca_cli)
                            .margin(MARGEM_CAMPO)
                            .hint_text("Buscar cliente por nome ou telefone…")
                            .desired_width(ui.available_width() - 170.0),
                    );
                    ui.checkbox(&mut self.so_atrasados, "Só atrasados");
                });
                ui.add_space(6.0);
                let filtro = sem_acento(self.busca_cli.trim());
                let mut clientes: Vec<Cliente> = self
                    .dados
                    .clientes
                    .iter()
                    .filter(|c| {
                        filtro.is_empty()
                            || sem_acento(&c.nome).contains(&filtro)
                            || c.telefone.contains(self.busca_cli.trim())
                    })
                    .filter(|c| !self.so_atrasados || atrasado(c.id))
                    .cloned()
                    .collect();
                clientes.sort_by(|a, b| {
                    b.saldo
                        .partial_cmp(&a.saldo)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.nome.cmp(&b.nome))
                });
                cartao(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("lcli")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Grid::new("tcli")
                                .striped(true)
                                .num_columns(4)
                                .spacing([24.0, 10.0])
                                .min_col_width(((ui.available_width() - 90.0) / 4.0).max(110.0))
                                .show(ui, |ui| {
                                    if clientes.is_empty() {
                                        ui.label(RichText::new("Nenhum cliente encontrado.").color(CINZA));
                                        ui.end_row();
                                    }
                                    for h in ["Cliente", "Telefone", "Deve", "Devendo há"] {
                                        ui.label(RichText::new(h).strong().color(MARROM));
                                    }
                                    ui.end_row();
                                    for c in &clientes {
                                        if ui
                                            .selectable_label(
                                                self.cli_sel == Some(c.id),
                                                RichText::new(&c.nome).strong(),
                                            )
                                            .clicked()
                                        {
                                            self.cli_sel = Some(c.id);
                                            self.confirmando = None;
                                        }
                                        ui.label(&c.telefone);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(brl(c.saldo))
                                                    .color(if c.saldo > 0.004 { VERMELHO } else { VERDE })
                                                    .strong(),
                                            );
                                            if c.limite > 0.004 && c.saldo > c.limite + 0.004 {
                                                ui.label(
                                                    RichText::new("acima do limite")
                                                        .color(VERMELHO)
                                                        .size(12.5),
                                                );
                                            }
                                        });
                                        match dias_devendo.get(&c.id) {
                                            Some(&d) if d > DIAS_FIADO_ATRASADO => {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!("{d} dias"))
                                                            .color(VERMELHO)
                                                            .strong(),
                                                    );
                                                    selo_pequeno(ui, "Atrasado", BRANCO, VERMELHO);
                                                });
                                            }
                                            Some(&d) => {
                                                ui.label(match d {
                                                    0 => "hoje".to_string(),
                                                    1 => "1 dia".to_string(),
                                                    _ => format!("{d} dias"),
                                                });
                                            }
                                            None => {
                                                ui.label(RichText::new("—").color(CINZA));
                                            }
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                });
            });
    }
}

// ======================================================================
// Relatório do dia e caixa
// ======================================================================
impl App {
    /// Primeiro e último dia do período escolhido no relatório.
    pub fn periodo_rel(&self) -> (NaiveDate, NaiveDate) {
        match self.rel_modo {
            ModoRel::Dia => (self.dia, self.dia),
            ModoRel::Semana => {
                let i = inicio_semana(self.dia);
                (i, i + Duration::days(6))
            }
            ModoRel::Mes => (inicio_mes(self.dia), fim_mes(self.dia)),
            ModoRel::Periodo => (self.rel_de.min(self.rel_ate), self.rel_de.max(self.rel_ate)),
        }
    }

    pub fn tela_relatorio(&mut self, ctx: &egui::Context) {
        let dias_com_venda: HashSet<NaiveDate> = self
            .dados
            .vendas
            .iter()
            .filter(|v| !v.cancelada)
            .map(|v| v.quando.date())
            .collect();
        let com_venda = |d: NaiveDate| dias_com_venda.contains(&d);
        let mut exportar: Option<bool> = None; // Some(true) = PDF, Some(false) = Excel
        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                // Linha 1: título, tipo de período e exportação
                ui.horizontal(|ui| {
                    titulo(ui, "Relatório");
                    ui.add_space(14.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for m in ModoRel::TODOS {
                        let sel = self.rel_modo == m;
                        let b = egui::Button::new(
                            RichText::new(m.nome())
                                .color(if sel { BRANCO } else { TEXTO })
                                .size(14.5),
                        )
                        .fill(if sel { MARROM } else { BOTAO })
                        .min_size(Vec2::new(64.0, 28.0));
                        if ui.add(b).clicked() && !sel {
                            if m == ModoRel::Periodo {
                                let (de, ate) = self.periodo_rel();
                                self.rel_de = de;
                                self.rel_ate = ate;
                            }
                            self.rel_modo = m;
                            self.confirmando = None;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if ui
                            .add(botao_cor("Exportar Excel", VERDE).min_size(Vec2::new(0.0, 30.0)))
                            .on_hover_text("Salvar este relatório como planilha do Excel (.xlsx)")
                            .clicked()
                        {
                            exportar = Some(false);
                        }
                        if ui
                            .add(botao_cor("Exportar PDF", VERMELHO).min_size(Vec2::new(0.0, 30.0)))
                            .on_hover_text("Salvar este relatório em PDF, pronto para imprimir ou enviar")
                            .clicked()
                        {
                            exportar = Some(true);
                        }
                    });
                });
                ui.add_space(6.0);

                // Linha 2: escolha da data / do período
                let abrir = std::mem::take(&mut self.abrir_cal);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 34.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                    let (de, ate) = self.periodo_rel();
                    match self.rel_modo {
                        ModoRel::Dia => {
                            if ui.add(egui::Button::new(" ◀ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Dia anterior").clicked() {
                                self.dia -= Duration::days(1);
                            }
                            let t = format!("{}, {}", dia_semana(self.dia), data_br(self.dia));
                            seletor_data(ui, "cal_dia", &mut self.dia, &t, None, &com_venda, abrir);
                            if ui.add(egui::Button::new(" ▶ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Próximo dia").clicked() {
                                self.dia += Duration::days(1);
                            }
                            if self.dia != hoje() && ui.button("Hoje").clicked() {
                                self.dia = hoje();
                            }
                        }
                        ModoRel::Semana => {
                            if ui.add(egui::Button::new(" ◀ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Semana anterior").clicked() {
                                self.dia -= Duration::days(7);
                            }
                            let t = format!("Semana de {} a {}", de.format("%d/%m"), data_br(ate));
                            seletor_data(ui, "cal_sem", &mut self.dia, &t, Some((de, ate)), &com_venda, abrir);
                            if ui.add(egui::Button::new(" ▶ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Próxima semana").clicked() {
                                self.dia += Duration::days(7);
                            }
                            if inicio_semana(self.dia) != inicio_semana(hoje())
                                && ui.button("Esta semana").clicked()
                            {
                                self.dia = hoje();
                            }
                        }
                        ModoRel::Mes => {
                            if ui.add(egui::Button::new(" ◀ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Mês anterior").clicked() {
                                self.dia = somar_meses(self.dia, -1);
                            }
                            let t = texto_periodo(de, ate);
                            seletor_data(ui, "cal_mes", &mut self.dia, &t, Some((de, ate)), &com_venda, abrir);
                            if ui.add(egui::Button::new(" ▶ ").min_size(Vec2::new(40.0, 32.0))).on_hover_text("Próximo mês").clicked() {
                                self.dia = somar_meses(self.dia, 1);
                            }
                            if inicio_mes(self.dia) != inicio_mes(hoje()) && ui.button("Este mês").clicked() {
                                self.dia = hoje();
                            }
                        }
                        ModoRel::Periodo => {
                            ui.label(RichText::new("De").size(15.0));
                            let t = format!("{}, {}", dia_semana(self.rel_de), data_br(self.rel_de));
                            seletor_data(ui, "cal_de", &mut self.rel_de, &t, Some((de, ate)), &com_venda, abrir);
                            ui.label(RichText::new("até").size(15.0));
                            let t = format!("{}, {}", dia_semana(self.rel_ate), data_br(self.rel_ate));
                            seletor_data(ui, "cal_ate", &mut self.rel_ate, &t, Some((de, ate)), &com_venda, false);
                            ui.add_space(8.0);
                            for (rot, n) in [("Últimos 7 dias", 6), ("Últimos 30 dias", 29)] {
                                if ui.button(rot).clicked() {
                                    self.rel_ate = hoje();
                                    self.rel_de = hoje() - Duration::days(n);
                                }
                            }
                        }
                    }
                    if self.rel_modo != ModoRel::Dia {
                        let dias = (ate - de).num_days() + 1;
                        ui.label(RichText::new(format!("{dias} dias")).color(CINZA));
                    }
                    },
                );

                // Aviso do último arquivo salvo
                if let Some(c) = self.ultimo_export.clone() {
                    ui.add_space(4.0);
                    let mut fechar = false;
                    egui::Frame::new()
                        .fill(Color32::from_rgb(226, 242, 231))
                        .stroke(egui::Stroke::new(1.0_f32, VERDE))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let nome = c
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                ui.label(RichText::new("Relatório salvo:").color(VERDE).strong());
                                ui.label(RichText::new(nome).color(TEXTO));
                                if ui.button("Abrir").clicked() {
                                    abrir_arquivo(&c, false);
                                }
                                if ui.button("Mostrar na pasta").clicked() {
                                    abrir_arquivo(&c, true);
                                }
                                if ui.small_button("×").on_hover_text("Fechar aviso").clicked() {
                                    fechar = true;
                                }
                            });
                        });
                    if fechar {
                        self.ultimo_export = None;
                    }
                }
                ui.add_space(8.0);

                let (de, ate) = self.periodo_rel();
                let resumo = Resumo::calcular(&self.dados, de, ate);
                let mut rolagem = egui::ScrollArea::vertical()
                    .id_salt("rel")
                    .auto_shrink([false, false]);
                if let Some(y) = self.rolar {
                    rolagem = rolagem.vertical_scroll_offset(y);
                }
                rolagem.show(ui, |ui| {
                        self.conteudo_relatorio(ui, &resumo);
                    });
            });
        if let Some(pdf) = exportar {
            self.exportar_relatorio(pdf);
        }
    }

    fn exportar_relatorio(&mut self, pdf: bool) {
        if self.demo {
            return;
        }
        let (de, ate) = self.periodo_rel();
        let r = Resumo::calcular(&self.dados, de, ate);
        let (ext, tipo) = if pdf { ("pdf", "Documento PDF") } else { ("xlsx", "Planilha do Excel") };
        let mut dlg = rfd::FileDialog::new()
            .set_title(if pdf { "Salvar relatório em PDF" } else { "Salvar relatório em Excel" })
            .set_file_name(r.nome_arquivo(ext))
            .add_filter(tipo, &[ext]);
        let pasta = self
            .ultimo_export
            .as_ref()
            .and_then(|c| c.parent().map(|p| p.to_path_buf()))
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|u| std::path::PathBuf::from(u).join("Documents"))
                    .filter(|p| p.is_dir())
            });
        if let Some(p) = pasta {
            dlg = dlg.set_directory(p);
        }
        let Some(mut caminho) = dlg.save_file() else {
            return;
        };
        if !caminho
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(ext))
        {
            let mut nome = caminho.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            nome.push(format!(".{ext}"));
            caminho.set_file_name(nome);
        }
        let bytes = if pdf {
            Ok(gerar_pdf(&r, agora()))
        } else {
            gerar_excel(&r, agora()).map_err(|e| e.to_string())
        };
        match bytes.and_then(|b| std::fs::write(&caminho, b).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.ultimo_export = Some(caminho);
                self.avisar(
                    if pdf { "Relatório salvo em PDF." } else { "Relatório salvo em Excel." },
                    true,
                );
            }
            Err(e) => self.avisar(
                format!(
                    "Não foi possível salvar ({e}). Se o arquivo estiver aberto em outro programa, feche-o e tente de novo."
                ),
                false,
            ),
        }
    }

    fn conteudo_relatorio(&mut self, ui: &mut egui::Ui, r: &Resumo) {
        let dia = self.dia;
        let um_dia = r.um_dia();

        // Indicadores lado a lado, dividindo a largura igualmente.
        let mut inds: Vec<(String, String, Color32)> = vec![
            ("Faturamento (vendas)".into(), brl(r.faturamento), VERDE),
            ("Vendas".into(), r.n_vendas.to_string(), MARROM),
            ("Ticket médio".into(), brl(r.ticket()), MARROM),
            ("Recebido de fiado e encomendas".into(), brl(r.total_receb), AZUL),
        ];
        if inds.len() + usize::from(r.margem().is_some()) + usize::from(!um_dia) > 5 {
            inds[3].0 = "Fiado e encomendas".into();
        }
        if let Some(m) = r.margem() {
            let l = r.lucro_bruto();
            inds.push((
                format!("Lucro bruto ({:.0}%)", m * 100.0),
                brl(l),
                if l < 0.0 { VERMELHO } else { VERDE },
            ));
        }
        if !um_dia {
            let dias = r.por_dia.len().max(1) as f64;
            inds.push(("Média por dia".into(), brl(r.faturamento / dias), MARROM));
        }
        // Comparação com o período anterior (faturamento, vendas e ticket médio).
        let (pde, pate, nome_ant) = periodo_anterior(self.rel_modo, r.de, r.ate);
        let ant = Resumo::calcular(&self.dados, pde, pate);
        let variacao = |atual: f64, antes: f64| -> Option<(String, Color32)> {
            if antes <= 0.004 {
                return (atual > 0.004).then(|| (format!("{nome_ant}: —"), CINZA));
            }
            let p = (atual - antes) / antes * 100.0;
            Some(if p.abs() < 0.5 {
                (format!("sem mudança vs {nome_ant}"), CINZA)
            } else if p > 0.0 {
                (format!("+{:.0}% vs {nome_ant}", p), VERDE)
            } else {
                (format!("−{:.0}% vs {nome_ant}", -p), VERMELHO)
            })
        };
        let comps = [
            variacao(r.faturamento, ant.faturamento),
            variacao(r.n_vendas as f64, ant.n_vendas as f64),
            variacao(r.ticket(), ant.ticket()),
        ];
        ui.columns(inds.len(), |cols| {
            for (i, (c, (rot, val, cor))) in cols.iter_mut().zip(inds).enumerate() {
                indicador_comp(c, &rot, val, cor, comps.get(i).cloned().flatten());
            }
        });
        ui.add_space(10.0);
        grafico_horas(ui, r);
        ui.add_space(10.0);

        let mut lancar = false;
        ui.columns(2, |cols| {
            cartao(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Por forma de pagamento").strong().color(MARROM));
                egui::Grid::new("pg")
                    .num_columns(4)
                    .spacing([14.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for h in ["Forma", "Vendas", "Recebimentos", "Entrou"] {
                            ui.label(RichText::new(h).color(CINZA).size(13.0));
                        }
                        ui.end_row();
                        for f in &r.formas {
                            ui.label(f.forma.nome());
                            ui.label(brl(f.vendido));
                            if f.forma == Pagamento::Fiado {
                                ui.label(RichText::new("—").color(CINZA));
                                ui.label(RichText::new("a receber").color(CINZA));
                            } else {
                                ui.label(brl(f.recebido));
                                ui.label(RichText::new(brl(f.vendido + f.recebido)).strong());
                            }
                            ui.end_row();
                        }
                        ui.label(RichText::new("Total").strong());
                        ui.label(RichText::new(brl(r.faturamento)).strong());
                        ui.label(RichText::new(brl(r.total_receb)).strong());
                        ui.label(RichText::new(brl(r.entrou())).strong().color(VERDE));
                        ui.end_row();
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.rel_por_lucro { "Mais lucrativos" } else { "Mais vendidos" })
                            .strong()
                            .color(MARROM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.selectable_value(&mut self.rel_por_lucro, true, "por lucro");
                        ui.selectable_value(&mut self.rel_por_lucro, false, "por faturamento");
                        ui.label(RichText::new("Ordenar:").color(CINZA).size(13.0));
                    });
                });
                let lista: Vec<&ProdutoVendido> = if self.rel_por_lucro {
                    r.mais_lucrativos()
                } else {
                    r.produtos.iter().collect()
                };
                if r.produtos.is_empty() {
                    ui.label(RichText::new("Nenhuma venda neste período.").color(CINZA));
                } else if lista.is_empty() {
                    nota(ui, "Cadastre o custo dos produtos (em Produtos) para ver quais dão mais lucro.");
                }
                egui::Grid::new("top")
                    .num_columns(4)
                    .spacing([20.0, 5.0])
                    .show(ui, |ui| {
                        for p in lista.iter().take(if um_dia { 8 } else { 12 }) {
                            ui.label(&p.nome);
                            let qtd = match p.unidade {
                                Unidade::Kg => format!("{} kg", peso_txt(p.qtd)),
                                Unidade::Un => format!("{} un", qtd_txt(p.qtd, p.unidade)),
                            };
                            ui.label(RichText::new(qtd).color(CINZA));
                            ui.label(brl(p.total));
                            match (p.lucro(), p.margem()) {
                                (Some(l), m) => {
                                    let txt = match m {
                                        Some(m) => format!("lucro {} ({:.0}%)", brl(l), m * 100.0),
                                        None => format!("lucro {}", brl(l)),
                                    };
                                    ui.label(
                                        RichText::new(txt)
                                            .color(if l < 0.0 { VERMELHO } else { VERDE })
                                            .size(13.5),
                                    );
                                }
                                (None, _) => {
                                    ui.label("");
                                }
                            }
                            ui.end_row();
                        }
                    });
                if lista.len() > if um_dia { 8 } else { 12 } {
                    ui.label(
                        RichText::new("A lista completa sai no PDF e no Excel.")
                            .size(12.5)
                            .color(CINZA),
                    );
                }
            });

            let ui = &mut cols[1];
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(if um_dia {
                        "Dinheiro na gaveta"
                    } else {
                        "Dinheiro na gaveta (soma do período)"
                    })
                    .strong()
                    .color(MARROM),
                );
                let esperado = r.gaveta.esperado();
                egui::Grid::new("cx")
                    .num_columns(2)
                    .spacing([20.0, 5.0])
                    .show(ui, |ui| {
                        for (t, v) in r.gaveta.linhas() {
                            ui.label(t);
                            ui.label(brl(v));
                            ui.end_row();
                        }
                        ui.label(RichText::new("= Esperado na gaveta").strong());
                        ui.label(RichText::new(brl(esperado)).strong().size(18.0).color(MARROM));
                        ui.end_row();
                    });
                if !um_dia {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Para conferir a gaveta ou lançar fundo de troco, suprimento e \
                                 sangria, escolha \"Dia\".",
                            )
                            .size(13.0)
                            .color(CINZA),
                        )
                        .wrap(),
                    );
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label("Contado na gaveta:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.contado_txt).margin(MARGEM_CAMPO)
                            .hint_text("0,00")
                            .desired_width(90.0),
                    );
                    if let Some(c) = ler_num(&self.contado_txt) {
                        let dif = c - esperado;
                        if dif.abs() < 0.005 {
                            ui.label(RichText::new("Caixa confere").color(VERDE).strong());
                        } else if dif > 0.0 {
                            ui.label(
                                RichText::new(format!("Sobra {}", brl(dif))).color(AZUL).strong(),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("Falta {}", brl(-dif)))
                                    .color(VERMELHO)
                                    .strong(),
                            );
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("Lançar movimento").strong());
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("tipomov")
                        .selected_text(self.mov_tipo.nome())
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for t in [TipoMov::Abertura, TipoMov::Suprimento, TipoMov::Sangria] {
                                ui.selectable_value(&mut self.mov_tipo, t, t.nome());
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mov_valor).margin(MARGEM_CAMPO)
                            .hint_text("valor")
                            .desired_width(80.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mov_obs).margin(MARGEM_CAMPO)
                            .hint_text("observação (opcional)")
                            .desired_width(200.0),
                    );
                    if ui.add(botao_cor("Lançar", AZUL)).clicked() {
                        lancar = true;
                    }
                });
                for m in &r.movimentos {
                    ui.label(
                        RichText::new(format!(
                            "{}  {}  {}  {}",
                            m.quando.format("%H:%M"),
                            m.tipo.nome(),
                            brl(m.valor),
                            m.obs
                        ))
                        .size(12.5)
                        .color(CINZA),
                    );
                }
            });
        });
        if lancar {
            match ler_num(&self.mov_valor).filter(|v| *v > 0.0) {
                Some(v) => {
                    let id = self.dados.novo_id();
                    let quando = if dia == hoje() {
                        agora()
                    } else {
                        dia.and_hms_opt(12, 0, 0).unwrap_or_else(agora)
                    };
                    self.dados.movimentos.push(MovCaixa {
                        id,
                        quando,
                        tipo: self.mov_tipo,
                        valor: arred(v),
                        obs: self.mov_obs.trim().to_string(),
                    });
                    let obs = self.mov_obs.trim().to_string();
                    let tipo = self.mov_tipo.nome();
                    self.auditar(
                        "Caixa",
                        format!(
                            "{tipo}: {}{}",
                            brl(arred(v)),
                            if obs.is_empty() { String::new() } else { format!(" ({obs})") }
                        ),
                    );
                    self.mov_valor.clear();
                    self.mov_obs.clear();
                    self.salvar();
                    self.avisar("Movimento lançado.", true);
                }
                None => self.avisar("Digite um valor válido.", false),
            }
        }

        // Custo e lucro; perdas e sobras.
        ui.add_space(10.0);
        let mut abrir_perdas = false;
        ui.columns(2, |cols| {
            cartao(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Custo e lucro").strong().color(MARROM));
                if !r.tem_custo() {
                    nota(ui, "Para ver o lucro, cadastre o custo dos produtos: em Produtos, clique \
                             no produto e preencha \"Custo\".");
                    if r.perdas.is_empty() {
                        return;
                    }
                }
                let cor = |v: f64| if v < 0.0 { VERMELHO } else { VERDE };
                egui::Grid::new("lucro")
                    .num_columns(2)
                    .spacing([20.0, 5.0])
                    .show(ui, |ui| {
                        if r.tem_custo() {
                            ui.label("Vendas com custo cadastrado");
                            ui.label(brl(r.receita_com_custo));
                            ui.end_row();
                            ui.label("− Custo dos produtos");
                            ui.label(brl(r.custo_vendas));
                            ui.end_row();
                            let margem = r
                                .margem()
                                .map(|m| format!(" ({:.0}%)", m * 100.0))
                                .unwrap_or_default();
                            ui.label(RichText::new(format!("= Lucro bruto{margem}")).strong());
                            ui.label(
                                RichText::new(brl(r.lucro_bruto()))
                                    .strong()
                                    .size(17.0)
                                    .color(cor(r.lucro_bruto())),
                            );
                            ui.end_row();
                        }
                        ui.label("− Perdas e sobras (custo)");
                        ui.label(RichText::new(brl(r.perdas_custo())).color(VERMELHO));
                        ui.end_row();
                        if r.tem_custo() {
                            ui.label(RichText::new("= Lucro depois das perdas").strong());
                            ui.label(
                                RichText::new(brl(r.lucro_final()))
                                    .strong()
                                    .size(17.0)
                                    .color(cor(r.lucro_final())),
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(4.0);
                if r.receita_sem_custo > 0.004 && r.tem_custo() {
                    nota(
                        ui,
                        format!(
                            "{} em vendas de produtos sem custo cadastrado ficaram fora da conta.",
                            brl(r.receita_sem_custo)
                        ),
                    );
                }
                nota(ui, "Lucro bruto: ainda não desconta aluguel, luz, gás e salários.");
            });

            cartao(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Perdas e sobras").strong().color(MARROM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(botao_cor("Lançar perdas", MARROM_CLARO).small()).clicked() {
                            abrir_perdas = true;
                        }
                    });
                });
                if r.perdas.is_empty() {
                    ui.label(RichText::new("Nenhuma perda lançada neste período.").color(CINZA));
                    return;
                }
                egui::Grid::new("perdas_rel")
                    .num_columns(4)
                    .spacing([16.0, 5.0])
                    .show(ui, |ui| {
                        for t in ["Produto", "Perdido", "% perdido", "Custo"] {
                            ui.label(RichText::new(t).color(CINZA).size(13.0));
                        }
                        ui.end_row();
                        for p in r.perdas_produto.iter().take(10) {
                            ui.label(&p.nome);
                            ui.label(format!("{} {}", qtd_txt(p.qtd, p.unidade), p.unidade.sigla()));
                            let pct = p.parte_perdida() * 100.0;
                            ui.label(
                                RichText::new(format!("{pct:.0}%"))
                                    .color(if pct >= 15.0 { VERMELHO } else { TEXTO })
                                    .strong(),
                            )
                            .on_hover_text(format!(
                                "Vendido: {} {}  •  perdido: {} {}",
                                qtd_txt(p.vendido, p.unidade),
                                p.unidade.sigla(),
                                qtd_txt(p.qtd, p.unidade),
                                p.unidade.sigla()
                            ));
                            match p.custo {
                                Some(c) => ui.label(brl(c)),
                                None => ui.label(RichText::new("sem custo").color(CINZA)),
                            };
                            ui.end_row();
                        }
                    });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Total: {} de custo  •  {} em preço de venda",
                        brl(r.perdas_custo()),
                        brl(r.perdas_venda())
                    ))
                    .strong()
                    .color(VERMELHO),
                );
                if r.perdas_produto.iter().any(|p| p.parte_perdida() >= 0.15) {
                    nota(ui, "Em vermelho: mais de 15% do que saiu foi perdido. Vale produzir um \
                             pouco menos desses itens.");
                }
            });
        });
        if abrir_perdas {
            self.perdas_aberta = true;
        }

        // Quem vendeu quanto.
        if !r.por_usuario.is_empty() {
            ui.add_space(10.0);
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Vendas por usuário").strong().color(MARROM));
                egui::Grid::new("por_usuario")
                    .num_columns(3)
                    .striped(true)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        for x in &r.por_usuario {
                            ui.label(&x.nome);
                            ui.label(
                                RichText::new(if x.vendas == 1 {
                                    "1 venda".to_string()
                                } else {
                                    format!("{} vendas", x.vendas)
                                })
                                .color(CINZA),
                            );
                            ui.label(RichText::new(brl(x.total)).strong());
                            ui.end_row();
                        }
                    });
            });
        }

        // Recebimentos de fiado e de encomendas.
        if !r.recebimentos.is_empty() {
            ui.add_space(10.0);
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Recebimentos de fiado e encomendas")
                        .strong()
                        .color(MARROM),
                );
                egui::Grid::new("receb")
                    .num_columns(4)
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for l in r.recebimentos.iter().take(300) {
                            let q = if um_dia {
                                l.quando.format("%H:%M").to_string()
                            } else {
                                l.quando.format("%d/%m %H:%M").to_string()
                            };
                            ui.label(q);
                            ui.label(&l.descricao);
                            ui.label(l.forma.nome());
                            ui.label(RichText::new(brl(l.valor)).strong());
                            ui.end_row();
                        }
                    });
            });
        }

        ui.add_space(10.0);
        if !um_dia {
            // Período: um resumo por dia; clicar num dia abre o relatório daquele dia.
            let mut abrir_dia = None;
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resumo por dia").strong().color(MARROM));
                    ui.label(
                        RichText::new("(a lista de cada venda sai no PDF e no Excel)")
                            .size(12.5)
                            .color(CINZA),
                    );
                });
                egui::Grid::new("pordia")
                    .num_columns(7)
                    .striped(true)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Data", "Dia", "Vendas", "Faturamento", "Recebimentos", "Entrou", ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for d in r.por_dia.iter().take(400) {
                            let cor = if d.vendas == 0 { CINZA } else { TEXTO };
                            ui.label(RichText::new(data_br(d.data)).color(cor));
                            ui.label(RichText::new(dia_semana(d.data)).color(cor));
                            ui.label(RichText::new(d.vendas.to_string()).color(cor));
                            ui.label(RichText::new(brl(d.faturamento)).color(cor));
                            ui.label(RichText::new(brl(d.recebimentos)).color(cor));
                            ui.label(RichText::new(brl(d.entrou)).strong().color(cor));
                            if ui.small_button("Ver dia").clicked() {
                                abrir_dia = Some(d.data);
                            }
                            ui.end_row();
                        }
                        ui.label(RichText::new("Total").strong());
                        ui.label("");
                        ui.label(RichText::new(r.n_vendas.to_string()).strong());
                        ui.label(RichText::new(brl(r.faturamento)).strong());
                        ui.label(RichText::new(brl(r.total_receb)).strong());
                        ui.label(RichText::new(brl(r.entrou())).strong().color(VERDE));
                        ui.end_row();
                    });
            });
            if let Some(d) = abrir_dia {
                self.dia = d;
                self.rel_modo = ModoRel::Dia;
            }
        } else {
            let mut cancelar = None;
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Vendas do dia").strong().color(MARROM));
                if r.vendas.is_empty() {
                    ui.label(RichText::new("Nenhuma venda registrada.").color(CINZA));
                    return;
                }
                egui::Grid::new("lv")
                    .num_columns(7)
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Nº", "Hora", "Itens", "Pagamento", "Usuário", "Total", ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for v in r.vendas.iter().rev() {
                            ui.label(v.id.to_string());
                            ui.label(v.quando.format("%H:%M").to_string());
                            let mut itens = v.itens.clone();
                            if itens.chars().count() > 60 {
                                itens = itens.chars().take(58).collect::<String>() + "…";
                            }
                            ui.label(itens);
                            let pg = if v.cliente.is_empty() {
                                v.forma.clone()
                            } else {
                                format!("{} ({})", v.forma, v.cliente)
                            };
                            ui.label(pg);
                            ui.label(RichText::new(&v.usuario).color(MARROM_CLARO));
                            if v.cancelada {
                                ui.label(RichText::new(brl(v.total)).strikethrough().color(CINZA));
                                ui.label(RichText::new("Cancelada").color(VERMELHO));
                            } else {
                                ui.label(RichText::new(brl(v.total)).strong());
                                ui.horizontal(|ui| {
                                    if botao_confirmar(
                                        ui,
                                        &mut self.confirmando,
                                        format!("venda-{}", v.id),
                                        "Cancelar",
                                        "Cancelar a venda?",
                                        true,
                                    ) {
                                        cancelar = Some(v.id);
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
            if let Some(id) = cancelar {
                self.cancelar_venda(id);
            }
        }

        let baixos: Vec<Produto> = self
            .dados
            .produtos
            .iter()
            .filter(|p| p.estoque_baixo())
            .cloned()
            .collect();
        if !baixos.is_empty() {
            ui.add_space(10.0);
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Repor / produzir").strong().color(VERMELHO));
                ui.horizontal_wrapped(|ui| {
                    for p in baixos {
                        ui.label(
                            RichText::new(format!(
                                " {}: {} {} ",
                                p.nome,
                                qtd_txt(p.estoque, p.unidade),
                                p.unidade.sigla()
                            ))
                            .background_color(Color32::from_rgb(252, 225, 220)),
                        );
                    }
                });
            });
        }
    }

    fn cancelar_venda(&mut self, id: u32) {
        let Some(v) = self
            .dados
            .vendas
            .iter_mut()
            .find(|v| v.id == id && !v.cancelada)
        else {
            return;
        };
        v.cancelada = true;
        let v = v.clone();
        self.dados.venda_alterada(v.id);
        let quem = match self.dados.nome_usuario(v.usuario_id) {
            n if n.is_empty() => String::new(),
            n => format!(", feita por {n}"),
        };
        self.auditar(
            "Venda cancelada",
            format!(
                "Cancelou a venda nº {} de {} ({}{quem}): {}",
                v.id,
                v.quando.format("%d/%m/%Y %H:%M"),
                brl(v.total),
                crate::usuarios::itens_txt(&v.itens)
            ),
        );
        for it in &v.itens {
            if let Some(p) = self.dados.produto_mut(it.produto_id) {
                p.repor_estoque(it.qtd);
            }
        }
        let no_fiado = v.valor_em(Pagamento::Fiado);
        if let Some(c) = v.cliente_id.and_then(|c| self.dados.cliente_mut(c)) {
            c.saldo = arred(c.saldo - no_fiado);
        }
        self.salvar();
        self.avisar(
            format!("Venda nº {id} cancelada e itens devolvidos ao estoque."),
            true,
        );
    }
}

// ======================================================================
// Ajustes
// ======================================================================
impl App {
    /// Ajustes: até quanto de desconto quem não é administrador pode dar no caixa.
    fn cartao_desconto(&mut self, ui: &mut egui::Ui) {
        let atual = self.dados.desconto_max_pct;
        let txt = self.desc_max_txt.get_or_insert_with(|| {
            if atual > 0.0 { num_pct(atual) } else { String::new() }
        });
        let mut salvar = false;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Desconto no caixa").strong());
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Até quanto de desconto (em % da venda) quem não é administrador pode                          dar. Acima disso, só o administrador. Deixe vazio para não ter limite.",
                    )
                    .color(CINZA)
                    .size(13.5),
                )
                .wrap(),
            );
            ui.horizontal(|ui| {
                ui.label("Desconto máximo");
                let r = ui.add(
                    egui::TextEdit::singleline(txt)
                        .margin(MARGEM_CAMPO)
                        .hint_text("sem limite")
                        .desired_width(80.0),
                );
                ui.label("%");
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    salvar = true;
                }
                if ui.button("Salvar").clicked() {
                    salvar = true;
                }
            });
        });
        if salvar {
            let t = self.desc_max_txt.clone().unwrap_or_default();
            let novo = if t.trim().is_empty() {
                Some(0.0)
            } else {
                ler_num(&t).filter(|v| (0.0..=100.0).contains(v))
            };
            match novo {
                None => self.avisar("Digite um número de 0 a 100.", false),
                Some(v) if (v - atual).abs() < 0.001 => {}
                Some(v) => {
                    self.dados.desconto_max_pct = v;
                    let f = |x: f64| if x > 0.0 { format!("{}%", num_pct(x)) } else { "sem limite".into() };
                    self.auditar("Ajustes", format!("Desconto máximo do caixa: {} para {}", f(atual), f(v)));
                    self.desc_max_txt = None;
                    self.salvar();
                    self.avisar("Desconto máximo salvo.", true);
                }
            }
        }
    }

    pub fn tela_ajustes(&mut self, ctx: &egui::Context) {
        // Usuários e "zerar dados" numa coluna à direita.
        egui::SidePanel::right("ajustes_usuarios")
            .exact_width(560.0)
            .resizable(false)
            .frame(painel_central())
            .show(ctx, |ui| {
                let mut rolagem = egui::ScrollArea::vertical()
                    .id_salt("ajustes_dir")
                    .auto_shrink([false, false]);
                if let Some(y) = self.rolar {
                    // Só nas capturas de tela: já rola e mostra a lista de cópias.
                    rolagem = rolagem.vertical_scroll_offset(y);
                    if self.copias_lista.is_none() {
                        let lista = crate::banco::listar_copias(&Dados::pasta());
                        self.copia_escolhida = lista.first().map(|c| c.pasta.clone());
                        self.copias_lista = Some(lista);
                    }
                }
                rolagem.show(ui, |ui| {
                        ui.add_space(38.0);
                        self.cartao_usuarios(ui);
                        ui.add_space(10.0);
                        self.cartao_categorias(ui);
                        ui.add_space(10.0);
                        self.cartao_desconto(ui);
                        ui.add_space(10.0);
                        self.cartao_zerar(ui);
                        ui.add_space(10.0);
                        self.cartao_restaurar(ui);
                    });
            });
        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                titulo(ui, "Ajustes");
                ui.add_space(8.0);
                let mut salvar = false;
                let mut copia = false;
                let mut abrir = false;
                egui::ScrollArea::vertical().id_salt("ajustes_esq").show(ui, |ui| {
                cartao(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(720.0));
                    ui.label(RichText::new("Nome da padaria").strong());
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.dados.nome_padaria).margin(MARGEM_CAMPO)
                                .desired_width(320.0),
                        );
                        if r.lost_focus() || ui.button("Salvar").clicked() {
                            salvar = true;
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new("Telefone e endereço da padaria").strong());
                    ui.label(
                        RichText::new("Aparecem no PDF das encomendas que você manda ao cliente.")
                            .color(CINZA),
                    );
                    egui::Grid::new("contato_padaria")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Telefone");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.dados.telefone_padaria).margin(MARGEM_CAMPO)
                                    .hint_text("(00) 0000-0000")
                                    .desired_width(320.0),
                            );
                            salvar |= r.lost_focus();
                            ui.end_row();
                            ui.label("Endereço");
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.dados.endereco_padaria).margin(MARGEM_CAMPO)
                                    .hint_text("Rua, número, bairro")
                                    .desired_width(320.0),
                            );
                            salvar |= r.lost_focus();
                            ui.end_row();
                        });
                    ui.add_space(12.0);
                    ui.label(RichText::new("Seus dados").strong());
                    ui.label(
                        RichText::new(
                            "Tudo é salvo automaticamente neste computador, a cada venda ou \
                             alteração, no banco de dados padaria.db, nesta pasta:",
                        )
                        .color(CINZA),
                    );
                    ui.label(
                        RichText::new(Dados::pasta().display().to_string())
                            .monospace()
                            .size(12.5),
                    );
                    ui.label(
                        RichText::new(
                            "Todo dia, antes da primeira alteração, o programa guarda sozinho uma \
                             cópia na pasta \"copias\" (ficam as 30 mais recentes). Se o arquivo \
                             de dados estragar, ele recupera a cópia mais nova ao abrir.",
                        )
                        .color(CINZA),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(botao_cor("Fazer cópia de segurança agora", AZUL))
                            .clicked()
                        {
                            copia = true;
                        }
                        if ui.button("Abrir a pasta dos dados").clicked() {
                            abrir = true;
                        }
                    });
                    ui.label(
                        RichText::new(
                            "Dica: de vez em quando, copie o arquivo padaria.db (ou a pasta \
                             \"copias\") para um pen drive ou para a nuvem. Com o programa \
                             fechado, basta copiar o padaria.db.",
                        )
                        .size(12.5)
                        .color(CINZA),
                    );
                    ui.add_space(12.0);
                    ui.label(RichText::new("Dicas de uso").strong());
                    for d in [
                        "Pão francês e frios são vendidos por quilo: ao clicar no produto, digite o peso da balança (0,350 ou 350).",
                        "Na busca do caixa, digite parte do nome (sem acento mesmo) e aperte Enter para adicionar.",
                        "Use F2 para finalizar a venda rapidamente.",
                        "Café, pão na chapa e outros itens feitos na hora podem ficar sem controle de estoque.",
                        "No Relatório, lance o fundo de troco ao abrir e confira a gaveta ao fechar.",
                        "Sinais de encomendas e pagamentos de fiado entram na conferência da gaveta.",
                        "Cancelar uma venda devolve os itens ao estoque e tira o valor do fiado.",
                        "Para trocar de usuário, use o botão \"Sair\" no alto da tela.",
                    ] {
                        ui.add(egui::Label::new(format!("•  {d}")).wrap());
                    }
                });
                });
                if salvar {
                    // Só anota na auditoria se algo mudou de fato.
                    let agora_ = (
                        self.dados.nome_padaria.clone(),
                        self.dados.telefone_padaria.clone(),
                        self.dados.endereco_padaria.clone(),
                    );
                    let antes = self.padaria_salva.get_or_insert_with(|| agora_.clone()).clone();
                    if antes != agora_ {
                        let mut dif = vec![];
                        if antes.0 != agora_.0 {
                            dif.push(format!("nome \"{}\" para \"{}\"", antes.0, agora_.0));
                        }
                        if antes.1 != agora_.1 {
                            dif.push(format!("telefone \"{}\" para \"{}\"", antes.1, agora_.1));
                        }
                        if antes.2 != agora_.2 {
                            dif.push(format!("endereço \"{}\" para \"{}\"", antes.2, agora_.2));
                        }
                        self.auditar("Ajustes", format!("Dados da padaria: {}", dif.join("; ")));
                        self.padaria_salva = Some(agora_);
                    }
                    self.salvar();
                }
                if copia {
                    if self.demo {
                        self.avisar("Modo demonstração: nada é gravado.", false);
                    } else if self.somente_leitura {
                        self.salvar();
                    } else {
                        match self.dados.copia_seguranca() {
                            Ok(p) => {
                                let nome = p
                                    .file_name()
                                    .map(|f| f.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                self.auditar("Dados", format!("Fez uma cópia de segurança (copias\\{nome})"));
                                self.salvar();
                                self.avisar(format!("Cópia salva em copias\\{nome}"), true)
                            }
                            Err(e) => self.avisar(format!("Erro na cópia: {e}"), false),
                        }
                    }
                }
                if abrir {
                    if self.demo {
                        self.avisar("Modo demonstração: nada é gravado.", false);
                    } else {
                        let pasta = Dados::pasta();
                        let _ = std::fs::create_dir_all(&pasta);
                        if std::process::Command::new("explorer").arg(&pasta).spawn().is_err() {
                            self.avisar("Não consegui abrir a pasta.", false);
                        }
                    }
                }
            });
    }
}

// ======================================================================
// Dados de demonstração (só para a captura de tela)
// ======================================================================
pub fn dados_demo() -> Dados {
    let mut d = Dados::exemplo_inicial();
    // Usuários de exemplo (sem senha: a demonstração já entra como administrador).
    for (nome, login, admin) in [("Lucas", "admin", true), ("Maria", "maria", false)] {
        let id = d.novo_id();
        d.usuarios.push(Usuario {
            id,
            nome: nome.into(),
            login: login.into(),
            senha: String::new(),
            admin,
            ativo: true,
        });
    }
    d.nome_padaria = crate::modelo::NOME_PADRAO.into();
    d.telefone_padaria = "(11) 3333-4444".into();
    d.endereco_padaria = "Av. Central, 100 — Centro".into();
    let h = hoje();
    let base = h.and_hms_opt(7, 0, 0).unwrap_or_else(agora);
    let ontem = base - Duration::hours(14);
    let maria = d.novo_id();
    d.clientes.push(Cliente {
        id: maria,
        nome: "Dona Maria".into(),
        telefone: "(11) 98888-1234".into(),
        saldo: 42.50,
        limite: 100.0,
    });
    let antonio = d.novo_id();
    d.clientes.push(Cliente {
        id: antonio,
        nome: "Seu Antônio".into(),
        telefone: "(11) 97777-5678".into(),
        saldo: 8.00,
        limite: 0.0,
    });
    let id = d.novo_id();
    d.movimentos.push(MovCaixa {
        id,
        quando: base - Duration::minutes(5),
        tipo: TipoMov::Abertura,
        valor: 100.0,
        obs: "Troco do dia".into(),
    });

    let vendas: [(&str, f64, Pagamento, i64); 6] = [
        ("Pão francês", 0.6, Pagamento::Dinheiro, 5),
        ("Café com leite", 2.0, Pagamento::Pix, 22),
        ("Coxinha", 3.0, Pagamento::Debito, 61),
        ("Bolo de fubá inteiro", 1.0, Pagamento::Credito, 95),
        ("Pão de queijo", 6.0, Pagamento::Dinheiro, 130),
        ("Sonho de creme", 4.0, Pagamento::Pix, 170),
    ];
    for (nome, q, pg, min) in vendas {
        let Some(pos) = d.produtos.iter().position(|p| p.nome == nome) else {
            continue;
        };
        let id = d.novo_id();
        let p = &mut d.produtos[pos];
        p.baixar_estoque(q);
        let it = ItemVenda {
            produto_id: p.id,
            nome: p.nome.clone(),
            unidade: p.unidade,
            qtd: q,
            preco_unit: p.preco,
            custo_unit: None,
        };
        let total = it.subtotal();
        d.registrar_venda(Venda {
            id,
            quando: base + Duration::minutes(min),
            itens: vec![it],
            desconto: 0.0,
            total,
            pagamento: pg,
            recebido: total,
            cliente_id: None,
            cancelada: false,
            usuario_id: None,
            partes: vec![],
        });
    }
    // Compras fiado de ontem, que explicam os saldos devedores.
    let fiados: [(u32, &[(&str, f64)], f64); 2] = [
        (
            maria,
            &[
                ("Bolo de fubá inteiro", 1.0),
                ("Manteiga 200g", 1.0),
                ("Pão de queijo", 2.0),
            ],
            42.50,
        ),
        (antonio, &[("Café com leite", 3.0)], 18.00),
    ];
    for (cid, itens, total) in fiados {
        let itens: Vec<ItemVenda> = itens
            .iter()
            .filter_map(|(n, q)| {
                d.produtos.iter().find(|p| p.nome == *n).map(|p| ItemVenda {
                    produto_id: p.id,
                    nome: p.nome.clone(),
                    unidade: p.unidade,
                    qtd: *q,
                    preco_unit: p.preco,
                    custo_unit: None,
                })
            })
            .collect();
        let id = d.novo_id();
        // A conta do Seu Antônio é antiga (aparece como atrasada).
        let quando = if cid == antonio { ontem - Duration::days(40) } else { ontem };
        d.registrar_venda(Venda {
            id,
            quando,
            itens,
            desconto: 0.0,
            total,
            pagamento: Pagamento::Fiado,
            recebido: total,
            cliente_id: Some(cid),
            cancelada: false,
            usuario_id: None,
            partes: vec![],
        });
    }
    // Seu Antônio pagou parte da conta hoje.
    let id = d.novo_id();
    d.recebimentos.push(Recebimento {
        id,
        cliente_id: antonio,
        quando: base + Duration::minutes(160),
        valor: 10.0,
        forma: Pagamento::Dinheiro,
    });
    if let Some(p) = d.produtos.iter_mut().find(|p| p.nome == "Refrigerante lata") {
        p.estoque = 6.0;
    }
    // Algumas "fotos" desenhadas, para as capturas mostrarem produtos com e sem foto.
    for (nome, cor, largura, altura) in [
        ("Pão francês", [214, 150, 70], 0.82, 0.48),
        ("Pão de queijo", [236, 196, 110], 0.62, 0.58),
        ("Sonho de creme", [228, 170, 100], 0.70, 0.62),
        ("Coxinha", [222, 140, 50], 0.56, 0.68),
        ("Bolo de fubá inteiro", [240, 200, 90], 0.80, 0.66),
    ] {
        if let Some(id) = d.produtos.iter().find(|p| p.nome == nome).map(|p| p.id) {
            d.definir_foto(id, Some(crate::fotos::foto_demo(cor, largura, altura)));
        }
    }
    // Encomendas: uma para hoje (sinal pago ontem) e uma para amanhã (sinal pago hoje).
    let juliana = d.novo_id();
    d.encomendas.push(Encomenda {
        id: juliana,
        cliente: "Juliana".into(),
        telefone: "(11) 96666-0000".into(),
        descricao: "Escrever \"Feliz aniversário, Lara!\" em cima.".into(),
        entrega: h,
        hora: "16:00".into(),
        valor: 120.0,
        sinal: 60.0,
        status: StatusEncomenda::EmProducao,
        criada: ontem,
        itens: vec![ItemEncomenda {
            produto_id: None,
            nome: "Bolo de chocolate com morangos (2 kg)".into(),
            unidade: Unidade::Un,
            qtd: 1.0,
            preco_unit: 120.0,
        }],
        endereco: String::new(),
        taxa_entrega: 0.0,
    });
    let id = d.novo_id();
    d.pag_encomendas.push(PagEncomenda {
        id,
        encomenda_id: juliana,
        quando: ontem,
        valor: 60.0,
        forma: Pagamento::Pix,
        tipo: "Sinal".into(),
    });
    let rafael = d.novo_id();
    let mut itens: Vec<ItemEncomenda> = [("Coxinha", 30.0), ("Pão de queijo", 20.0)]
        .iter()
        .filter_map(|(nome, q)| {
            let p = d.produtos.iter().find(|p| p.nome == *nome)?;
            Some(ItemEncomenda {
                produto_id: Some(p.id),
                nome: p.nome.clone(),
                unidade: p.unidade,
                qtd: if p.unidade == Unidade::Kg { 1.0 } else { *q },
                preco_unit: p.preco,
            })
        })
        .collect();
    itens.push(ItemEncomenda {
        produto_id: None,
        nome: "Torta de frango grande".into(),
        unidade: Unidade::Un,
        qtd: 1.0,
        preco_unit: 55.0,
    });
    let taxa = 8.0;
    let valor = arred(itens.iter().map(|i| i.subtotal()).sum::<f64>() + taxa);
    d.encomendas.push(Encomenda {
        id: rafael,
        cliente: "Rafael".into(),
        telefone: "(11) 95555-4321".into(),
        descricao: "Salgados bem quentinhos; tocar o interfone 12.".into(),
        entrega: h + Duration::days(1),
        hora: "10:00".into(),
        valor,
        sinal: 40.0,
        status: StatusEncomenda::Pendente,
        criada: base + Duration::minutes(80),
        itens,
        endereco: "Rua das Palmeiras, 245, apto 12 — Jardim Primavera".into(),
        taxa_entrega: taxa,
    });
    let id = d.novo_id();
    d.pag_encomendas.push(PagEncomenda {
        id,
        encomenda_id: rafael,
        quando: base + Duration::minutes(80),
        valor: 40.0,
        forma: Pagamento::Dinheiro,
        tipo: "Sinal".into(),
    });

    // Custos (o café coado fica sem custo, para mostrar como aparece).
    for (nome, custo) in [
        ("Pão francês", 6.80),
        ("Pão de queijo", 0.60),
        ("Pão de forma caseiro", 5.00),
        ("Pão doce", 0.90),
        ("Baguete", 2.80),
        ("Sonho de creme", 2.20),
        ("Bolo de cenoura (fatia)", 2.30),
        ("Bolo de fubá inteiro", 10.00),
        ("Brigadeiro", 0.90),
        ("Coxinha", 2.60),
        ("Esfiha de carne", 2.40),
        ("Pão na chapa", 1.50),
        ("Café com leite", 1.80),
        ("Suco de laranja", 3.00),
        ("Refrigerante lata", 3.60),
        ("Leite integral 1L", 4.10),
        ("Queijo muçarela", 38.00),
        ("Presunto", 26.00),
        ("Manteiga 200g", 8.20),
    ] {
        if let Some(p) = d.produtos.iter_mut().find(|p| p.nome == nome) {
            p.custo = custo;
        }
    }

    // Perdas e sobras de hoje.
    let fim_do_dia = base + Duration::hours(12);
    for (nome, q, motivo) in [
        ("Pão francês", 0.8, MotivoPerda::Sobra),
        ("Sonho de creme", 3.0, MotivoPerda::Estragou),
        ("Coxinha", 2.0, MotivoPerda::Queimou),
        ("Pão de queijo", 5.0, MotivoPerda::Sobra),
    ] {
        if let Some(pid) = d.produtos.iter().find(|p| p.nome == nome).map(|p| p.id) {
            d.registrar_perda(pid, q, motivo, fim_do_dia);
        }
    }

    // Mais encomendas pela semana, para a agenda.
    fn itens_de(d: &Dados, lista: &[(&str, f64)]) -> Vec<ItemEncomenda> {
        lista
            .iter()
            .filter_map(|(nome, q)| {
                let p = d.produtos.iter().find(|p| p.nome == *nome)?;
                Some(ItemEncomenda {
                    produto_id: Some(p.id),
                    nome: p.nome.clone(),
                    unidade: p.unidade,
                    qtd: *q,
                    preco_unit: p.preco,
                })
            })
            .collect()
    }
    let extras: [(&str, &str, i64, &str, &[(&str, f64)], &str, StatusEncomenda); 4] = [
        ("Lúcia Ferreira", "(11) 94444-1111", 1, "15:30", &[("Pão de queijo", 20.0), ("Bolo de fubá inteiro", 1.0)], "", StatusEncomenda::Pendente),
        ("Marcos", "(11) 93333-2222", 2, "09:00", &[("Brigadeiro", 50.0), ("Bolo de cenoura (fatia)", 12.0)], "", StatusEncomenda::Pendente),
        ("Escritório Bela Vista", "(11) 3222-7000", 3, "08:00", &[("Coxinha", 40.0), ("Esfiha de carne", 30.0), ("Suco de laranja", 6.0)], "Av. Paulista, 900, 12º andar", StatusEncomenda::Pendente),
        ("Carla Souza", "(11) 94444-2222", -1, "11:00", &[("Sonho de creme", 12.0)], "", StatusEncomenda::Entregue),
    ];
    for (cliente, tel, dias, hora, lista, end, status) in extras {
        let itens = itens_de(&d, lista);
        let taxa = if end.is_empty() { 0.0 } else { 10.0 };
        let valor = arred(itens.iter().map(|i| i.subtotal()).sum::<f64>() + taxa);
        let id = d.novo_id();
        d.encomendas.push(Encomenda {
            id,
            cliente: cliente.into(),
            telefone: tel.into(),
            descricao: String::new(),
            entrega: h + Duration::days(dias),
            hora: hora.into(),
            valor,
            sinal: if status == StatusEncomenda::Entregue { valor } else { 0.0 },
            status,
            criada: ontem,
            itens,
            endereco: end.into(),
            taxa_entrega: taxa,
        });
    }

    // Quem vendeu e o que ficou na auditoria.
    let lucas = d.usuarios[0].id;
    let maria = d.usuarios[1].id;
    for (i, v) in d.vendas.iter_mut().enumerate() {
        v.usuario_id = Some(if i % 3 == 0 { lucas } else { maria });
    }
    let vendas: Vec<(u32, NaiveDateTime, f64, Option<u32>, String)> = d
        .vendas
        .iter()
        .filter(|v| v.quando.date() == h)
        .map(|v| (v.id, v.quando, v.total, v.usuario_id, crate::usuarios::itens_txt(&v.itens)))
        .collect();
    let reg = |d: &mut Dados, quando: NaiveDateTime, u: Option<u32>, acao: &str, det: String| {
        d.auditar(u, acao, det);
        if let Some(r) = d.auditoria.last_mut() {
            r.quando = quando;
        }
    };
    reg(&mut d, base - Duration::minutes(8), None, "Entrada", "Tentativa de entrar com senha errada (usuário \"maria\")".into());
    reg(&mut d, base - Duration::minutes(7), Some(maria), "Entrada", "Entrou no programa".into());
    reg(&mut d, base - Duration::minutes(5), Some(maria), "Caixa", "Fundo de troco: R$ 100,00 (Troco do dia)".into());
    for (id, quando, total, u, itens) in vendas {
        reg(&mut d, quando, u, "Venda", format!("Venda nº {id}: {} (Dinheiro): {itens}", brl(total)));
    }
    reg(&mut d, base + Duration::minutes(180), Some(lucas), "Produto", "Alterou Pão francês: preço R$ 16,50 para R$ 16,90; custo R$ 6,50 para R$ 6,80".into());
    reg(&mut d, base + Duration::minutes(185), Some(lucas), "Estoque", "Entrada de 40 un em Pão de queijo (estoque agora 69)".into());
    reg(&mut d, base + Duration::minutes(200), Some(maria), "Encomenda", "Encomenda nº 34 de Juliana: Pendente para Em produção".into());
    reg(&mut d, base + Duration::minutes(720), Some(maria), "Perda", "Lançou perdas (sobrou): 0,8 kg Pão francês, 5 un Pão de queijo".into());
    d.auditoria_gravada = d.auditoria.len();
    d
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn horas_e_datas() {
        assert_eq!(ler_hora("9").as_deref(), Some("09:00"));
        assert_eq!(ler_hora("9h30").as_deref(), Some("09:30"));
        assert_eq!(ler_hora(" 15:05 ").as_deref(), Some("15:05"));
        assert_eq!(ler_hora("").as_deref(), Some(""));
        assert_eq!(ler_hora("25:00"), None);
        assert_eq!(ler_hora("abc"), None);
        assert_eq!(ler_data("25/12/2026"), NaiveDate::from_ymd_opt(2026, 12, 25));
        assert_eq!(ler_data("5/1/27"), NaiveDate::from_ymd_opt(2027, 1, 5));
        assert!(ler_data("31/02/2026").is_none());
        assert!(ler_data("1/1/1/2026").is_none());
        let d = ler_data("01/03").unwrap();
        assert!(d >= hoje() - Duration::days(60));
    }

    #[test]
    fn demonstracao_tem_dados_coerentes() {
        let d = dados_demo();
        let antonio = d.clientes.iter().find(|c| c.nome == "Seu Antônio").unwrap();
        assert_eq!(antonio.saldo, 8.0);
        assert!(d.vendas.iter().all(|v| v.total > 0.0));
        assert_eq!(d.pag_encomendas.len(), 2);
        let cafe = d.produtos.iter().find(|p| p.nome == "Café com leite").unwrap();
        assert!(!cafe.controla_estoque);
    }
}

/// Vendas por hora: uma barra por hora (faturamento), destaque no horário de pico.
/// Passando o mouse numa barra mostra o valor e o número de vendas.
fn grafico_horas(ui: &mut egui::Ui, r: &Resumo) {
    let com_venda: Vec<usize> = (0..24).filter(|h| r.por_hora[*h].1 > 0).collect();
    cartao(ui, |ui| {
        ui.set_width(ui.available_width());
        let (Some(&prim), Some(&ult)) = (com_venda.first(), com_venda.last()) else {
            ui.label(RichText::new("Vendas por hora").strong().color(MARROM));
            ui.label(RichText::new("Nenhuma venda no período.").color(CINZA));
            return;
        };
        // Mostra pelo menos das 6h às 20h, para o desenho não mudar muito de um dia para outro.
        let (h0, h1) = (prim.min(6), ult.max(20));
        let pico = (h0..=h1)
            .max_by(|a, b| r.por_hora[*a].0.partial_cmp(&r.por_hora[*b].0).unwrap())
            .unwrap_or(prim);
        let maximo = r.por_hora[pico].0.max(0.01);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Vendas por hora").strong().color(MARROM));
            ui.label(
                RichText::new(format!(
                    "Horário de pico: {pico}h às {}h ({} em {} venda{}){}",
                    pico + 1,
                    brl(r.por_hora[pico].0),
                    r.por_hora[pico].1,
                    if r.por_hora[pico].1 == 1 { "" } else { "s" },
                    if r.um_dia() { "" } else { ", somando o período" }
                ))
                .color(CINZA)
                .size(13.5),
            );
        });
        ui.add_space(4.0);

        let altura = 150.0;
        let (area, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), altura), Sense::hover());
        let p = ui.painter_at(area);
        let n = (h1 - h0 + 1) as f32;
        let topo_valor = 18.0; // espaço para o rótulo do pico
        let base_y = area.bottom() - 18.0; // espaço para as horas embaixo
        let alto_max = base_y - area.top() - topo_valor;
        let passo = area.width() / n;
        let larg = (passo - 2.0).min(46.0); // 2px de folga entre as barras
        let fonte = FontId::proportional(12.0);
        p.line_segment(
            [egui::pos2(area.left(), base_y), egui::pos2(area.right(), base_y)],
            Stroke::new(1.0_f32, BORDA),
        );
        let mouse = ui.ctx().pointer_hover_pos();
        let mut dica: Option<(egui::Rect, String)> = None;
        for (i, h) in (h0..=h1).enumerate() {
            let (valor, qtd) = r.por_hora[h];
            let cx = area.left() + passo * (i as f32 + 0.5);
            let coluna = egui::Rect::from_min_max(
                egui::pos2(cx - passo / 2.0, area.top()),
                egui::pos2(cx + passo / 2.0, base_y),
            );
            let sobre = mouse.is_some_and(|m| coluna.contains(m));
            if valor > 0.0 {
                let alt = (valor / maximo) as f32 * alto_max;
                let barra = egui::Rect::from_min_max(
                    egui::pos2(cx - larg / 2.0, base_y - alt.max(2.0)),
                    egui::pos2(cx + larg / 2.0, base_y),
                );
                let cor_barra = if h == pico || sobre { MARROM } else { MARROM_CLARO };
                p.rect_filled(
                    barra,
                    CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 },
                    cor_barra,
                );
                if h == pico {
                    p.text(
                        egui::pos2(cx, barra.top() - 3.0),
                        Align2::CENTER_BOTTOM,
                        brl(valor),
                        FontId::proportional(12.5),
                        TEXTO,
                    );
                }
            }
            if sobre {
                dica = Some((
                    coluna,
                    if qtd == 0 {
                        format!("{h}h às {}h: nenhuma venda", h + 1)
                    } else {
                        format!(
                            "{h}h às {}h: {} em {qtd} venda{}",
                            h + 1,
                            brl(valor),
                            if qtd == 1 { "" } else { "s" }
                        )
                    },
                ));
            }
            p.text(
                egui::pos2(cx, base_y + 3.0),
                Align2::CENTER_TOP,
                format!("{h}h"),
                fonte.clone(),
                if valor > 0.0 { CINZA } else { Color32::from_rgb(190, 180, 170) },
            );
        }
        if let Some((coluna, texto)) = dica {
            let id = ui.id().with("dica_hora");
            let resp = ui.interact(coluna, id, Sense::hover());
            resp.on_hover_text_at_pointer(texto);
        }
    });
}
