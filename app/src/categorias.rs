//! Ajustes: categorias de produtos (criar, renomear, mudar a cor, reordenar e excluir).

use crate::modelo::*;
use crate::*;
use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, Vec2};

/// O que foi pedido no cartão (aplicado depois de desenhar).
enum Acao {
    Criar,
    AbrirCor(String),
    Cor(String, [u8; 3]),
    CorNova([u8; 3]),
    Mover(String, isize),
    ComecarRenomear(String),
    Renomear,
    CancelarRenomear,
    Excluir(String),
}

/// Chave da paleta aberta para a categoria que está sendo criada.
const NOVA: &str = "\u{0}nova";

/// Quadradinho com a cor; clicável.
fn amostra(ui: &mut egui::Ui, c: [u8; 3], marcada: bool, tam: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tam), Sense::click());
    let borda = if marcada {
        Stroke::new(2.5_f32, MARROM)
    } else if resp.hovered() {
        Stroke::new(1.5_f32, MARROM_CLARO)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(200, 182, 158))
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), cor(c));
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(6), borda, egui::StrokeKind::Inside);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Linha com as cores da paleta. Devolve a cor escolhida.
fn paleta(ui: &mut egui::Ui, atual: [u8; 3]) -> Option<[u8; 3]> {
    let mut escolhida = None;
    egui::Frame::new()
        .fill(Color32::from_rgb(250, 245, 236))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.label(RichText::new("Escolha a cor do cartão no caixa:").color(CINZA).size(13.5));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for c in PALETA_CATEGORIAS {
                    if amostra(ui, c, c == atual, 30.0).clicked() {
                        escolhida = Some(c);
                    }
                }
            });
        });
    escolhida
}

impl App {
    pub fn cartao_categorias(&mut self, ui: &mut egui::Ui) {
        let mut acao: Option<Acao> = None;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Categorias de produtos").strong());
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "A ordem daqui é a dos botões de filtro no Caixa e em Produtos. \
                         Clique no quadradinho para mudar a cor do cartão no caixa.",
                    )
                    .color(CINZA)
                    .size(13.5),
                )
                .wrap(),
            );
            ui.add_space(6.0);

            let total = self.dados.categorias.len();
            for (i, c) in self.dados.categorias.clone().into_iter().enumerate() {
                let n = self.dados.produtos_na_categoria(&c.nome);
                let renomeando = self
                    .cat_renomear
                    .as_ref()
                    .is_some_and(|(orig, _)| *orig == c.nome);
                ui.horizontal(|ui| {
                    if amostra(ui, c.cor, false, 26.0)
                        .on_hover_text("Mudar a cor")
                        .clicked()
                    {
                        acao = Some(Acao::AbrirCor(c.nome.clone()));
                    }
                    if renomeando {
                        let (_, texto) = self.cat_renomear.as_mut().unwrap();
                        let r = ui.add(
                            egui::TextEdit::singleline(texto)
                                .margin(MARGEM_CAMPO)
                                .char_limit(MAX_NOME_CATEGORIA)
                                .desired_width(180.0),
                        );
                        if !r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                            r.request_focus();
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            acao = Some(Acao::Renomear);
                        }
                        if ui.add(botao_cor("Salvar", VERDE)).clicked() {
                            acao = Some(Acao::Renomear);
                        }
                        if ui.button("Cancelar").clicked() {
                            acao = Some(Acao::CancelarRenomear);
                        }
                        return;
                    }
                    // Nome em cima e a contagem embaixo (assim os botões não cobrem nada).
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(&c.nome).strong()).truncate());
                        ui.label(
                            RichText::new(match n {
                                0 => "nenhum produto".to_string(),
                                1 => "1 produto".to_string(),
                                _ => format!("{n} produtos"),
                            })
                            .color(CINZA)
                            .size(12.5),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if n > 0 {
                            if ui
                                .small_button("Excluir")
                                .on_hover_text("Só dá para excluir uma categoria sem produtos")
                                .clicked()
                            {
                                acao = Some(Acao::Excluir(c.nome.clone()));
                            }
                        } else if botao_confirmar(
                            ui,
                            &mut self.confirmando,
                            format!("categoria-{}", c.nome),
                            "Excluir",
                            "Excluir mesmo?",
                            true,
                        ) {
                            acao = Some(Acao::Excluir(c.nome.clone()));
                        }
                        if ui.small_button("Renomear").clicked() {
                            acao = Some(Acao::ComecarRenomear(c.nome.clone()));
                        }
                        if ui
                            .add_enabled(i + 1 < total, egui::Button::new("Descer").small())
                            .clicked()
                        {
                            acao = Some(Acao::Mover(c.nome.clone(), 1));
                        }
                        if ui
                            .add_enabled(i > 0, egui::Button::new("Subir").small())
                            .clicked()
                        {
                            acao = Some(Acao::Mover(c.nome.clone(), -1));
                        }
                    });
                });
                if self.cat_cor_aberta.as_deref() == Some(c.nome.as_str()) {
                    if let Some(nova) = paleta(ui, c.cor) {
                        acao = Some(Acao::Cor(c.nome.clone(), nova));
                    }
                }
                ui.add_space(2.0);
            }

            ui.separator();
            ui.label(RichText::new("Nova categoria").strong());
            ui.horizontal(|ui| {
                if amostra(ui, self.cat_nova_cor, false, 26.0)
                    .on_hover_text("Escolher a cor")
                    .clicked()
                {
                    acao = Some(Acao::AbrirCor(NOVA.to_string()));
                }
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.cat_nova)
                        .margin(MARGEM_CAMPO)
                        .char_limit(MAX_NOME_CATEGORIA)
                        .hint_text("ex.: Sorvetes")
                        .desired_width(220.0),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    acao = Some(Acao::Criar);
                }
                if ui.add(botao_cor("Adicionar", VERDE)).clicked() {
                    acao = Some(Acao::Criar);
                }
            });
            if self.cat_cor_aberta.as_deref() == Some(NOVA) {
                if let Some(nova) = paleta(ui, self.cat_nova_cor) {
                    acao = Some(Acao::CorNova(nova));
                }
            }
        });

        if let Some(a) = acao {
            self.aplicar_categoria(a);
        }
    }

    fn aplicar_categoria(&mut self, a: Acao) {
        match a {
            Acao::AbrirCor(nome) => {
                self.cat_cor_aberta = if self.cat_cor_aberta.as_deref() == Some(nome.as_str()) {
                    None
                } else {
                    Some(nome)
                };
            }
            Acao::CorNova(c) => {
                self.cat_nova_cor = c;
                self.cat_cor_aberta = None;
            }
            Acao::Cor(nome, c) => {
                self.cat_cor_aberta = None;
                if let Some(cat) = self.dados.categorias.iter_mut().find(|x| x.nome == nome) {
                    if cat.cor != c {
                        cat.cor = c;
                        self.auditar("Categoria", format!("Mudou a cor da categoria \"{nome}\""));
                        self.salvar();
                    }
                }
            }
            Acao::Criar => match self.dados.criar_categoria(&self.cat_nova, self.cat_nova_cor) {
                Ok(nome) => {
                    self.auditar("Categoria", format!("Criou a categoria \"{nome}\""));
                    self.cat_nova.clear();
                    self.cat_cor_aberta = None;
                    // Próxima sugestão de cor: uma que ainda não está em uso.
                    self.cat_nova_cor = PALETA_CATEGORIAS
                        .into_iter()
                        .find(|c| !self.dados.categorias.iter().any(|x| x.cor == *c))
                        .unwrap_or(PALETA_CATEGORIAS[6]);
                    self.salvar();
                    self.avisar(format!("Categoria \"{nome}\" criada."), true);
                }
                Err(e) => self.avisar(e, false),
            },
            Acao::Mover(nome, passo) => {
                if self.dados.mover_categoria(&nome, passo) {
                    self.auditar(
                        "Categoria",
                        format!(
                            "Mudou a ordem: \"{nome}\" {}",
                            if passo < 0 { "subiu" } else { "desceu" }
                        ),
                    );
                    self.salvar();
                }
            }
            Acao::ComecarRenomear(nome) => {
                self.cat_renomear = Some((nome.clone(), nome));
                self.confirmando = None;
            }
            Acao::CancelarRenomear => self.cat_renomear = None,
            Acao::Renomear => {
                let Some((antigo, novo)) = self.cat_renomear.clone() else {
                    return;
                };
                if novo.trim() == antigo {
                    self.cat_renomear = None;
                    return;
                }
                match self.dados.renomear_categoria(&antigo, &novo) {
                    Ok((novo, n)) => {
                        self.cat_renomear = None;
                        for filtro in [&mut self.cat_filtro, &mut self.cat_prod] {
                            if filtro.as_deref() == Some(antigo.as_str()) {
                                *filtro = Some(novo.clone());
                            }
                        }
                        if self.form_prod.categoria == antigo {
                            self.form_prod.categoria = novo.clone();
                        }
                        if self.cat_cor_aberta.as_deref() == Some(antigo.as_str()) {
                            self.cat_cor_aberta = None;
                        }
                        self.auditar(
                            "Categoria",
                            format!(
                                "Renomeou a categoria \"{antigo}\" para \"{novo}\" ({n} produto{})",
                                if n == 1 { "" } else { "s" }
                            ),
                        );
                        self.salvar();
                        self.avisar("Categoria renomeada.", true);
                    }
                    Err(e) => self.avisar(e, false),
                }
            }
            Acao::Excluir(nome) => match self.dados.excluir_categoria(&nome) {
                Ok(()) => {
                    for filtro in [&mut self.cat_filtro, &mut self.cat_prod] {
                        if filtro.as_deref() == Some(nome.as_str()) {
                            *filtro = None;
                        }
                    }
                    if self.form_prod.categoria == nome {
                        self.form_prod.categoria = self.dados.primeira_categoria();
                    }
                    self.auditar("Categoria", format!("Excluiu a categoria \"{nome}\""));
                    self.salvar();
                    self.avisar(format!("Categoria \"{nome}\" excluída."), true);
                }
                Err(e) => self.avisar(e, false),
            },
        }
    }
}
