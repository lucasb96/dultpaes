//! Botão com a data que abre um calendário do mês para escolher o dia.

use crate::modelo::hoje;
use crate::relatorio::{inicio_mes, mes_ano, somar_meses};
use crate::*;
use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2};

/// Desenha um pequeno calendário (ícone) dentro do retângulo.
fn icone_calendario(p: &egui::Painter, r: Rect, cor: Color32) {
    let corpo = Rect::from_center_size(r.center() + Vec2::new(0.0, 1.0), Vec2::new(15.0, 14.0));
    p.rect_stroke(corpo, CornerRadius::same(2), Stroke::new(1.4_f32, cor), egui::StrokeKind::Inside);
    let topo = Rect::from_min_max(corpo.min, egui::pos2(corpo.max.x, corpo.min.y + 4.0));
    p.rect_filled(topo, CornerRadius::same(1), cor);
    for dx in [-3.5, 3.5] {
        let x = corpo.center().x + dx;
        p.line_segment(
            [egui::pos2(x, corpo.min.y - 2.5), egui::pos2(x, corpo.min.y + 1.5)],
            Stroke::new(1.6_f32, cor),
        );
    }
    for (i, j) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)] {
        let c = egui::pos2(corpo.min.x + 4.0 + i as f32 * 3.6, corpo.min.y + 7.5 + j as f32 * 3.3);
        p.circle_filled(c, 0.9, cor);
    }
}

/// Botão "📅 sábado, 07/11/2026 ▾" que abre o calendário.
/// `faixa` pinta os dias de uma semana/mês escolhido; `com_venda` põe um pontinho nos dias com vendas.
/// Devolve true quando outra data foi escolhida.
pub fn seletor_data(
    ui: &mut egui::Ui,
    id_salt: &str,
    data: &mut NaiveDate,
    texto: &str,
    faixa: Option<(NaiveDate, NaiveDate)>,
    com_venda: &dyn Fn(NaiveDate) -> bool,
    abrir: bool,
) -> bool {
    let id = ui.make_persistent_id(id_salt);
    let popup_id = id.with("popup");
    let aberto = ui.memory(|m| m.is_popup_open(popup_id));

    let fonte = FontId::proportional(16.0);
    let galley = ui.painter().layout_no_wrap(texto.to_string(), fonte, TEXTO);
    let tam = Vec2::new(galley.size().x + 58.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(tam, Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Clique para escolher a data no calendário");
    if ui.is_rect_visible(rect) {
        let fundo = if aberto {
            DOURADO
        } else if resp.hovered() {
            DOURADO_CLARO
        } else {
            BRANCO
        };
        let borda = if aberto || resp.hovered() { DOURADO } else { Color32::from_rgb(200, 182, 158) };
        ui.painter().rect(
            rect,
            CornerRadius::same(7),
            fundo,
            Stroke::new(1.0_f32, borda),
            egui::StrokeKind::Inside,
        );
        let ic = Rect::from_center_size(rect.left_center() + Vec2::new(18.0, 0.0), Vec2::splat(18.0));
        icone_calendario(ui.painter(), ic, MARROM);
        ui.painter().galley(
            egui::pos2(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0),
            galley,
            TEXTO,
        );
        let c = rect.right_center() - Vec2::new(14.0, -1.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![c + Vec2::new(-5.0, -3.0), c + Vec2::new(5.0, -3.0), c + Vec2::new(0.0, 3.0)],
            MARROM,
            Stroke::NONE,
        ));
    }
    let mes_id = id.with("mes");
    if resp.clicked() || (abrir && !aberto) {
        ui.data_mut(|d| d.insert_temp(mes_id, inicio_mes(*data)));
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let mut escolhido: Option<NaiveDate> = None;
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(7.0 * 40.0);
            escolhido = grade_mes(ui, mes_id, *data, faixa, com_venda);
        },
    );
    if let Some(d) = escolhido {
        ui.memory_mut(|m| m.close_popup());
        if d != *data {
            *data = d;
            return true;
        }
    }
    false
}

fn botao_seta(ui: &mut egui::Ui, t: &str, dica: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(t).size(15.0)).min_size(Vec2::new(30.0, 26.0)))
        .on_hover_text(dica)
        .clicked()
}

/// O mês com os dias para clicar. Devolve o dia clicado.
fn grade_mes(
    ui: &mut egui::Ui,
    mes_id: egui::Id,
    selecionada: NaiveDate,
    faixa: Option<(NaiveDate, NaiveDate)>,
    com_venda: &dyn Fn(NaiveDate) -> bool,
) -> Option<NaiveDate> {
    let mut mes: NaiveDate = ui.data(|d| d.get_temp(mes_id)).unwrap_or_else(|| inicio_mes(selecionada));
    let mut escolhido = None;
    let cel = Vec2::new(40.0, 34.0);
    let larg = cel.x * 7.0;

    ui.allocate_ui_with_layout(
        Vec2::new(larg, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if botao_seta(ui, "«", "Ano anterior") {
                mes = somar_meses(mes, -12);
            }
            if botao_seta(ui, "‹", "Mês anterior") {
                mes = somar_meses(mes, -1);
            }
            let resto = ui.available_width() - 2.0 * 32.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(resto.max(60.0), 26.0), Sense::hover());
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                mes_ano(mes),
                FontId::proportional(16.0),
                MARROM,
            );
            if botao_seta(ui, "›", "Próximo mês") {
                mes = somar_meses(mes, 1);
            }
            if botao_seta(ui, "»", "Próximo ano") {
                mes = somar_meses(mes, 12);
            }
        },
    );
    ui.add_space(4.0);

    // Dias da semana
    let (r, _) = ui.allocate_exact_size(Vec2::new(larg, 20.0), Sense::hover());
    for (i, n) in ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"].iter().enumerate() {
        ui.painter().text(
            egui::pos2(r.left() + cel.x * (i as f32 + 0.5), r.center().y),
            Align2::CENTER_CENTER,
            *n,
            FontId::proportional(12.5),
            if i >= 5 { MARROM_CLARO } else { CINZA },
        );
    }

    let primeiro = mes - Duration::days(mes.weekday().num_days_from_monday() as i64);
    let h = hoje();
    for semana in 0..6 {
        let (linha, _) = ui.allocate_exact_size(Vec2::new(larg, cel.y), Sense::hover());
        for dia in 0..7 {
            let d = primeiro + Duration::days(semana * 7 + dia);
            let rc = Rect::from_min_size(
                linha.min + Vec2::new(dia as f32 * cel.x, 0.0),
                cel,
            )
            .shrink(2.0);
            let resp = ui.interact(rc, mes_id.with(d), Sense::click());
            let do_mes = d.month() == mes.month();
            let sel = d == selecionada;
            let na_faixa = faixa.is_some_and(|(a, b)| d >= a && d <= b);
            let p = ui.painter();
            if sel {
                p.rect_filled(rc, CornerRadius::same(6), MARROM);
            } else if resp.hovered() {
                p.rect_filled(rc, CornerRadius::same(6), DOURADO);
            } else if na_faixa {
                p.rect_filled(rc, CornerRadius::same(6), DOURADO_CLARO);
            }
            if d == h && !sel {
                p.rect_stroke(
                    rc,
                    CornerRadius::same(6),
                    Stroke::new(1.5_f32, DOURADO),
                    egui::StrokeKind::Inside,
                );
            }
            let cor = if sel {
                BRANCO
            } else if !do_mes {
                Color32::from_rgb(190, 180, 170)
            } else {
                TEXTO
            };
            p.text(
                rc.center() - Vec2::new(0.0, 3.0),
                Align2::CENTER_CENTER,
                d.day().to_string(),
                FontId::proportional(15.0),
                cor,
            );
            if com_venda(d) {
                p.circle_filled(
                    rc.center_bottom() - Vec2::new(0.0, 5.0),
                    2.2,
                    if sel { DOURADO_CLARO } else { VERDE },
                );
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                escolhido = Some(d);
            }
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Hoje").clicked() {
            escolhido = Some(h);
        }
        if ui.button("Ontem").clicked() {
            escolhido = Some(h - Duration::days(1));
        }
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 2.5, VERDE);
        ui.label(RichText::new("dia com vendas").size(12.0).color(CINZA));
    });

    ui.data_mut(|dd| dd.insert_temp(mes_id, mes));
    escolhido
}
