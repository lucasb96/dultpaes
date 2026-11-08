//! Agenda das encomendas: a semana ou o mês, com a soma do que produzir em cada dia.

use crate::modelo::*;
use crate::relatorio::{fim_mes, inicio_mes, inicio_semana, mes_ano, somar_meses};
use crate::*;
use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};
use std::collections::HashMap;

const DIAS_CURTOS: [&str; 7] = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"];

fn maiuscula(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn cor_status(s: StatusEncomenda) -> Color32 {
    match s {
        StatusEncomenda::Pendente => Color32::from_rgb(236, 228, 216),
        StatusEncomenda::EmProducao => Color32::from_rgb(252, 222, 160),
        StatusEncomenda::Pronta => Color32::from_rgb(208, 236, 214),
        StatusEncomenda::Entregue => Color32::from_rgb(228, 228, 228),
        StatusEncomenda::Cancelada => Color32::from_rgb(250, 220, 215),
    }
}

impl App {
    /// Encomendas de um dia (sem as canceladas), pela hora.
    fn encomendas_do_dia(&self, dia: NaiveDate) -> Vec<Encomenda> {
        let mut v: Vec<Encomenda> = self
            .dados
            .encomendas
            .iter()
            .filter(|e| e.entrega == dia && e.status != StatusEncomenda::Cancelada)
            .cloned()
            .collect();
        v.sort_by(|a, b| (a.hora.as_str(), a.id).cmp(&(b.hora.as_str(), b.id)));
        v
    }

    /// Mostra a agenda. Devolve o número da encomenda que a pessoa quer editar.
    pub fn agenda_encomendas(&mut self, ui: &mut egui::Ui) -> Option<u32> {
        let h = hoje();
        let mut editar = None;

        // Período mostrado
        let (de, ate) = if self.agenda_mes {
            (inicio_mes(self.agenda_dia), fim_mes(self.agenda_dia))
        } else {
            let i = inicio_semana(self.agenda_dia);
            (i, i + Duration::days(6))
        };

        // Barra: semana/mês, navegação e resumo
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (mes, nome) in [(false, "Semana"), (true, "Mês")] {
                let sel = self.agenda_mes == mes;
                let b = egui::Button::new(
                    RichText::new(nome).color(if sel { BRANCO } else { TEXTO }).size(14.0),
                )
                .fill(if sel { MARROM } else { BOTAO })
                .min_size(Vec2::new(64.0, 28.0));
                if ui.add(b).clicked() {
                    self.agenda_mes = mes;
                }
            }
            ui.add_space(12.0);
            let (dica_ant, dica_prox) = if self.agenda_mes {
                ("Mês anterior", "Próximo mês")
            } else {
                ("Semana anterior", "Próxima semana")
            };
            if ui
                .add(egui::Button::new(" ◀ ").min_size(Vec2::new(36.0, 28.0)))
                .on_hover_text(dica_ant)
                .clicked()
            {
                self.agenda_dia = if self.agenda_mes {
                    somar_meses(self.agenda_dia, -1)
                } else {
                    self.agenda_dia - Duration::days(7)
                };
            }
            let titulo_per = if self.agenda_mes {
                maiuscula(&mes_ano(de))
            } else {
                format!("{} a {}", de.format("%d/%m"), data_br(ate))
            };
            ui.label(RichText::new(titulo_per).size(16.0).strong().color(MARROM));
            if ui
                .add(egui::Button::new(" ▶ ").min_size(Vec2::new(36.0, 28.0)))
                .on_hover_text(dica_prox)
                .clicked()
            {
                self.agenda_dia = if self.agenda_mes {
                    somar_meses(self.agenda_dia, 1)
                } else {
                    self.agenda_dia + Duration::days(7)
                };
            }
            let fora = if self.agenda_mes {
                inicio_mes(self.agenda_dia) != inicio_mes(h)
            } else {
                inicio_semana(self.agenda_dia) != inicio_semana(h)
            };
            if fora && ui.button("Hoje").clicked() {
                self.agenda_dia = h;
            }
        });

        // Resumo do período
        let do_periodo: Vec<&Encomenda> = self
            .dados
            .encomendas
            .iter()
            .filter(|e| e.entrega >= de && e.entrega <= ate && e.status != StatusEncomenda::Cancelada)
            .collect();
        let abertas = do_periodo.iter().filter(|e| e.status.aberta()).count();
        let valor: f64 = do_periodo.iter().map(|e| e.valor).sum();
        let falta: f64 = do_periodo
            .iter()
            .map(|e| (e.valor - e.sinal).max(0.0))
            .sum();
        ui.label(
            RichText::new(format!(
                "{} encomenda{} ({} em aberto)  •  {} no total  •  falta receber {}",
                do_periodo.len(),
                if do_periodo.len() == 1 { "" } else { "s" },
                abertas,
                brl(valor),
                brl(arred(falta))
            ))
            .color(CINZA)
            .size(13.0),
        );
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("agenda_rolar")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.agenda_mes {
                    if let Some(d) = self.grade_mes(ui, de, ate) {
                        self.agenda_dia = d;
                    }
                    ui.add_space(8.0);
                    let dia = self.agenda_dia;
                    if let Some(id) = self.cartao_dia(ui, dia, true) {
                        editar = Some(id);
                    }
                } else {
                    let mut d = de;
                    while d <= ate {
                        if let Some(id) = self.cartao_dia(ui, d, false) {
                            editar = Some(id);
                        }
                        ui.add_space(6.0);
                        d += Duration::days(1);
                    }
                }
            });
        editar
    }

    /// Calendário do mês: em cada dia, quantas encomendas há. Devolve o dia clicado.
    fn grade_mes(&self, ui: &mut egui::Ui, de: NaiveDate, ate: NaiveDate) -> Option<NaiveDate> {
        let h = hoje();
        let mut por_dia: HashMap<NaiveDate, (usize, usize)> = HashMap::new();
        for e in self
            .dados
            .encomendas
            .iter()
            .filter(|e| e.entrega >= de && e.entrega <= ate && e.status != StatusEncomenda::Cancelada)
        {
            let x = por_dia.entry(e.entrega).or_default();
            x.0 += 1;
            if e.status.aberta() {
                x.1 += 1;
            }
        }
        let mut clicado = None;
        let gap = 4.0;
        let largura = ui.available_width().min(900.0);
        let cw = ((largura - gap * 6.0) / 7.0).floor();
        let ch = 58.0;
        cartao(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            ui.horizontal(|ui| {
                for d in DIAS_CURTOS {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(cw - 4.0, 18.0), Sense::hover());
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        d,
                        FontId::proportional(13.0),
                        CINZA,
                    );
                }
            });
            let mut d = inicio_semana(de);
            while d <= ate {
                ui.horizontal(|ui| {
                    for _ in 0..7 {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(cw - 4.0, ch), Sense::click());
                        let no_mes = d.month() == de.month();
                        let (n, abertas) = por_dia.get(&d).copied().unwrap_or((0, 0));
                        let sel = d == self.agenda_dia;
                        let fundo = if !no_mes {
                            Color32::TRANSPARENT
                        } else if abertas > 0 {
                            DOURADO_CLARO
                        } else if resp.hovered() {
                            Color32::from_rgb(246, 239, 228)
                        } else {
                            Color32::from_rgb(252, 249, 244)
                        };
                        let p = ui.painter();
                        p.rect_filled(r, CornerRadius::same(6), fundo);
                        if sel {
                            p.rect_stroke(r, CornerRadius::same(6), Stroke::new(2.0_f32, MARROM), StrokeKind::Inside);
                        } else if resp.hovered() && no_mes {
                            p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0_f32, DOURADO), StrokeKind::Inside);
                        }
                        let cor_num = if !no_mes {
                            Color32::from_rgb(200, 190, 180)
                        } else if d == h {
                            VERMELHO
                        } else {
                            TEXTO
                        };
                        p.text(
                            r.left_top() + Vec2::new(7.0, 5.0),
                            Align2::LEFT_TOP,
                            d.day().to_string(),
                            if d == h { FontId::proportional(15.0) } else { FontId::proportional(14.0) },
                            cor_num,
                        );
                        if d == h && no_mes {
                            p.text(
                                r.right_top() + Vec2::new(-7.0, 6.0),
                                Align2::RIGHT_TOP,
                                "hoje",
                                FontId::proportional(11.0),
                                VERMELHO,
                            );
                        }
                        if n > 0 && no_mes {
                            let txt = if n == 1 { "1 encomenda".to_string() } else { format!("{n} encomendas") };
                            p.text(
                                r.left_bottom() + Vec2::new(7.0, -6.0),
                                Align2::LEFT_BOTTOM,
                                txt,
                                FontId::proportional(12.0),
                                if abertas > 0 { MARROM } else { CINZA },
                            );
                        }
                        if no_mes
                            && resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                        {
                            clicado = Some(d);
                        }
                        d += Duration::days(1);
                    }
                });
            }
        });
        clicado
    }

    /// Cartão de um dia: o que produzir e a lista das encomendas. Devolve a encomenda a editar.
    fn cartao_dia(&mut self, ui: &mut egui::Ui, dia: NaiveDate, mostrar_vazio: bool) -> Option<u32> {
        let h = hoje();
        let encs = self.encomendas_do_dia(dia);
        if encs.is_empty() && !mostrar_vazio {
            // Dia sem encomendas: só uma linha fina.
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(format!("{}, {}", maiuscula(dia_semana(dia)), dia.format("%d/%m")))
                        .color(if dia == h { VERMELHO } else { CINZA }),
                );
                ui.label(RichText::new("— nenhuma encomenda").color(CINZA).size(13.0));
            });
            return None;
        }
        let producao = producao_do_dia(&self.dados.encomendas, dia);
        let mut editar = None;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let t = format!("{}, {}", maiuscula(dia_semana(dia)), dia.format("%d/%m"));
                ui.label(
                    RichText::new(t)
                        .size(16.0)
                        .strong()
                        .color(if dia == h { VERMELHO } else { MARROM }),
                );
                if dia == h {
                    ui.label(RichText::new(" HOJE ").background_color(VERMELHO).color(BRANCO).size(12.0).strong());
                } else if dia < h {
                    ui.label(RichText::new("(já passou)").color(CINZA).size(12.5));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let n = encs.len();
                    if n > 0 {
                        ui.label(
                            RichText::new(if n == 1 { "1 encomenda".into() } else { format!("{n} encomendas") })
                                .color(CINZA),
                        );
                    }
                });
            });
            if encs.is_empty() {
                if mostrar_vazio || dia >= h {
                    ui.label(RichText::new("Nenhuma encomenda.").color(CINZA).size(13.5));
                }
                return;
            }
            if !producao.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    ui.label(RichText::new("Produzir:").strong().color(TEXTO));
                    for p in &producao {
                        let q = match p.unidade {
                            Unidade::Kg => format!("{} kg", qtd_txt(p.qtd, p.unidade)),
                            Unidade::Un => qtd_txt(p.qtd, p.unidade),
                        };
                        let r = ui.label(
                            RichText::new(format!(" {q} {} ", p.nome))
                                .background_color(DOURADO_CLARO)
                                .color(MARROM)
                                .strong(),
                        );
                        if p.encomendas > 1 {
                            r.on_hover_text(format!("Soma de {} encomendas", p.encomendas));
                        }
                    }
                });
            } else {
                ui.label(RichText::new("Tudo entregue.").color(VERDE).size(13.5));
            }
            ui.add_space(2.0);
            for e in &encs {
                let entregue = !e.status.aberta();
                ui.horizontal(|ui| {
                    let cor = if entregue { CINZA } else { TEXTO };
                    let hora = if e.hora.trim().is_empty() { "--:--".to_string() } else { e.hora.clone() };
                    ui.label(RichText::new(hora).strong().color(cor).size(14.5));
                    ui.label(RichText::new(format!("#{} {}", e.id, e.cliente)).strong().color(cor));
                    ui.label(
                        RichText::new(format!(" {} ", e.status.nome()))
                            .background_color(cor_status(e.status))
                            .color(TEXTO)
                            .size(12.5),
                    );
                    if e.endereco.trim().is_empty() {
                        ui.label(RichText::new("retira na padaria").color(CINZA).size(13.0));
                    } else {
                        ui.label(RichText::new("entregar").color(AZUL).size(13.0))
                            .on_hover_text(e.endereco.trim().replace('\n', ", "));
                    }
                    let falta = arred(e.valor - e.sinal);
                    if falta > 0.004 && !entregue {
                        ui.label(RichText::new(format!("falta {}", brl(falta))).color(VERMELHO).size(13.0));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Abrir").on_hover_text("Abrir esta encomenda no formulário ao lado").clicked() {
                            editar = Some(e.id);
                        }
                    });
                });
            }
        });
        editar
    }
}
