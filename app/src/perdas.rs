//! Janela de perdas e sobras: o que saiu do estoque sem ser vendido
//! (sobrou no fim do dia, estragou, queimou, consumo da equipe).

use crate::modelo::*;
use crate::*;
use eframe::egui::{self, Align, Align2, Layout, RichText, Vec2};

/// Quantidade digitada para um produto (quilos aceitam "0,350" ou "350 g").
fn ler_qtd(t: &str, u: Unidade) -> Option<f64> {
    match u {
        Unidade::Kg => ler_peso(t),
        Unidade::Un => ler_num(t).filter(|q| *q > 0.0),
    }
}

fn qtd_un(q: f64, u: Unidade) -> String {
    format!("{} {}", qtd_txt(q, u), u.sigla())
}

impl App {
    fn registrar_perdas(&mut self) {
        if self.somente_leitura {
            self.avisar("Esta janela não grava alterações (veja o aviso no alto da tela).", false);
            return;
        }
        let mut itens: Vec<(u32, f64)> = vec![];
        for (pid, txt) in &self.perdas_qtd {
            let t = txt.trim();
            if t.is_empty() {
                continue;
            }
            let Some(p) = self.dados.produto(*pid) else {
                continue;
            };
            match ler_qtd(t, p.unidade) {
                Some(q) => itens.push((*pid, q)),
                None => {
                    let msg = format!("Quantidade inválida em \"{}\".", p.nome);
                    self.avisar(msg, false);
                    return;
                }
            }
        }
        if itens.is_empty() {
            self.avisar("Digite a quantidade de pelo menos um produto.", false);
            return;
        }
        let quando = agora();
        let motivo = self.perdas_motivo;
        let mut lancadas = vec![];
        for (pid, q) in itens {
            if self.dados.registrar_perda(pid, q, motivo, quando).is_some() {
                if let Some(p) = self.dados.produto(pid) {
                    lancadas.push(format!("{} {}", qtd_un(q, p.unidade), p.nome));
                }
            }
        }
        let n = lancadas.len();
        self.auditar(
            "Perda",
            format!("Lançou perdas ({}): {}", motivo.nome().to_lowercase(), lancadas.join(", ")),
        );
        self.perdas_qtd.clear();
        self.salvar();
        self.avisar(
            if n == 1 {
                format!("1 perda registrada ({}).", motivo.nome().to_lowercase())
            } else {
                format!("{n} perdas registradas ({}).", motivo.nome().to_lowercase())
            },
            true,
        );
    }

    pub fn janela_perdas(&mut self, ctx: &egui::Context) {
        let mut aberta = true;
        let mut registrar = false;
        let mut desfazer = None;
        let h = hoje();

        let busca = sem_acento(self.perdas_busca.trim());
        let mut produtos: Vec<Produto> = self
            .dados
            .produtos
            .iter()
            .filter(|p| p.ativo)
            .filter(|p| busca.is_empty() || sem_acento(&p.nome).contains(&busca))
            .cloned()
            .collect();
        produtos.sort_by(|a, b| {
            let ia = self.dados.ordem_categoria(&a.categoria);
            let ib = self.dados.ordem_categoria(&b.categoria);
            ia.cmp(&ib).then(a.nome.cmp(&b.nome))
        });
        let mut de_hoje: Vec<Perda> = self
            .dados
            .perdas
            .iter()
            .filter(|p| p.quando.date() == h)
            .cloned()
            .collect();
        de_hoje.sort_by_key(|p| std::cmp::Reverse((p.quando, p.id)));

        egui::Window::new(RichText::new("Perdas e sobras").strong().color(MARROM).size(19.0))
            .id(egui::Id::new("janela_perdas"))
            .open(&mut aberta)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::new(98.0, 10.0))
            .min_width(640.0)
            .max_width(640.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Lance o que saiu do estoque sem ser vendido. A quantidade sai do estoque \
                         e o valor aparece no Relatório, para ajustar a produção.",
                    )
                    .color(CINZA)
                    .size(13.0),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Motivo:").strong());
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for m in MotivoPerda::TODOS {
                        let sel = self.perdas_motivo == m;
                        let b = egui::Button::new(
                            RichText::new(m.nome()).color(if sel { BRANCO } else { TEXTO }).size(13.5),
                        )
                        .fill(if sel { MARROM } else { BOTAO });
                        if ui.add(b).on_hover_text(m.explicacao()).clicked() {
                            self.perdas_motivo = m;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.perdas_busca).margin(MARGEM_CAMPO)
                        .hint_text("Buscar produto…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);

                let mut total_custo = 0.0;
                let mut total_venda = 0.0;
                let mut digitados = 0;
                egui::ScrollArea::vertical()
                    .id_salt("perdas_lista")
                    .max_height(320.0)
                    .min_scrolled_height(320.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if produtos.is_empty() {
                            ui.label(RichText::new("Nenhum produto encontrado.").color(CINZA));
                        }
                        egui::Grid::new("perdas_grade")
                            .num_columns(4)
                            .striped(true)
                            .spacing([16.0, 6.0])
                            .min_col_width(70.0)
                            .show(ui, |ui| {
                                for t in ["Produto", "Em estoque", "Quantidade perdida", "Valor (custo)"] {
                                    ui.label(RichText::new(t).strong().color(MARROM));
                                }
                                ui.end_row();
                                for p in &produtos {
                                    ui.label(&p.nome);
                                    if p.controla_estoque {
                                        ui.label(
                                            RichText::new(qtd_un(p.estoque, p.unidade)).color(CINZA),
                                        );
                                    } else {
                                        ui.label(RichText::new("—").color(CINZA));
                                    }
                                    let campo = self.perdas_qtd.entry(p.id).or_default();
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(campo).margin(MARGEM_CAMPO)
                                                .hint_text("0")
                                                .desired_width(70.0),
                                        );
                                        ui.label(RichText::new(p.unidade.sigla()).color(CINZA));
                                    });
                                    let q = if campo.trim().is_empty() {
                                        None
                                    } else {
                                        digitados += 1;
                                        ler_qtd(campo, p.unidade)
                                    };
                                    match (q, p.custo_conhecido()) {
                                        (Some(q), Some(c)) => {
                                            total_custo += c * q;
                                            total_venda += p.preco * q;
                                            ui.label(RichText::new(brl(c * q)).color(VERMELHO));
                                        }
                                        (Some(q), None) => {
                                            total_venda += p.preco * q;
                                            ui.label(RichText::new("sem custo").color(CINZA).size(13.0))
                                                .on_hover_text(
                                                    "Cadastre o custo deste produto para o valor \
                                                     da perda entrar no lucro.",
                                                );
                                        }
                                        (None, _) if !campo.trim().is_empty() => {
                                            ui.label(RichText::new("inválida").color(VERMELHO).size(13.0));
                                        }
                                        _ => {
                                            ui.label("");
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let pode = digitados > 0;
                    if ui
                        .add_enabled(
                            pode,
                            botao_cor("Registrar perdas", VERMELHO).min_size(Vec2::new(150.0, 32.0)),
                        )
                        .clicked()
                    {
                        registrar = true;
                    }
                    if pode {
                        ui.label(
                            RichText::new(format!(
                                "{} de custo  •  {} em preço de venda",
                                brl(arred(total_custo)),
                                brl(arred(total_venda))
                            ))
                            .color(CINZA),
                        );
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Lançadas hoje").strong().color(MARROM));
                    if !de_hoje.is_empty() {
                        let custo: f64 = de_hoje.iter().filter_map(|p| p.valor_custo()).sum();
                        let venda: f64 = de_hoje.iter().map(|p| p.valor_venda()).sum();
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Total: {} de custo ({} em vendas)",
                                    brl(custo),
                                    brl(venda)
                                ))
                                .strong()
                                .color(VERMELHO),
                            );
                        });
                    }
                });
                if de_hoje.is_empty() {
                    ui.label(RichText::new("Nenhuma perda lançada hoje.").color(CINZA));
                }
                egui::ScrollArea::vertical()
                    .id_salt("perdas_hoje")
                    .max_height(150.0)
                    .min_scrolled_height(150.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Grid::new("perdas_hoje_grade")
                            .num_columns(5)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                for p in &de_hoje {
                                    ui.label(RichText::new(p.quando.format("%H:%M").to_string()).color(CINZA));
                                    ui.label(format!("{} {}", qtd_un(p.qtd, p.unidade), p.nome));
                                    ui.label(RichText::new(p.motivo.nome()).color(MARROM_CLARO));
                                    match p.valor_custo() {
                                        Some(v) => ui.label(brl(v)),
                                        None => ui.label(RichText::new("sem custo").color(CINZA)),
                                    };
                                    ui.horizontal(|ui| {
                                        if botao_confirmar(
                                            ui,
                                            &mut self.confirmando,
                                            format!("perda-{}", p.id),
                                            "Desfazer",
                                            "Desfazer e devolver ao estoque?",
                                            true,
                                        ) {
                                            desfazer = Some(p.id);
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
            });

        if registrar {
            self.registrar_perdas();
        }
        if let Some(id) = desfazer {
            if let Some(p) = self.dados.perdas.iter().find(|p| p.id == id).cloned() {
                self.auditar(
                    "Perda",
                    format!(
                        "Desfez a perda de {} {} ({}, lançada às {})",
                        qtd_un(p.qtd, p.unidade),
                        p.nome,
                        p.motivo.nome().to_lowercase(),
                        p.quando.format("%H:%M")
                    ),
                );
            }
            if self.dados.desfazer_perda(id) {
                self.salvar();
                self.avisar("Perda desfeita; a quantidade voltou ao estoque.", true);
            }
        }
        if !aberta {
            self.perdas_aberta = false;
            self.perdas_qtd.clear();
            self.perdas_busca.clear();
        }
    }
}
