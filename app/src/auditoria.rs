//! Auditoria (quem fez o quê, e quando) e "Restaurar uma cópia" de segurança.

use crate::banco;
use crate::calendario::seletor_data;
use crate::modelo::*;
use crate::*;
use chrono::{Duration, NaiveDate};
use eframe::egui::{self, Align, Color32, Layout, RichText, Vec2};
use rust_xlsxwriter::{ExcelDateTime, Format, FormatBorder, Workbook, XlsxError};

/// Quantas linhas a tela mostra de uma vez (as mais recentes).
const MOSTRAR: usize = 500;

/// Filtro de usuário "sem usuário" (tentativas de entrada com senha errada).
const SEM_USUARIO: u32 = 0;

fn cor_acao(acao: &str) -> Color32 {
    match acao {
        "Venda" => Color32::from_rgb(220, 240, 226),
        "Venda cancelada" | "Dados" => Color32::from_rgb(252, 222, 216),
        "Entrada" => Color32::from_rgb(232, 232, 240),
        "Usuários" | "Ajustes" => Color32::from_rgb(252, 230, 190),
        "Perda" => Color32::from_rgb(250, 226, 210),
        _ => Color32::from_rgb(236, 230, 220),
    }
}

/// Planilha com as linhas da auditoria.
pub fn gerar_excel_auditoria(linhas: &[&Registro], titulo: &str) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Auditoria")?;
    let cab = Format::new()
        .set_bold()
        .set_font_color(0x693E1E)
        .set_background_color(0xFCE6BE)
        .set_border_bottom(FormatBorder::Thin);
    let dh = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    ws.write_string_with_format(0, 0, titulo, &Format::new().set_bold().set_font_size(14))?;
    for (i, (t, w)) in [("Data e hora", 20.0), ("Usuário", 20.0), ("Ação", 16.0), ("Detalhe", 110.0)]
        .iter()
        .enumerate()
    {
        ws.write_string_with_format(2, i as u16, *t, &cab)?;
        ws.set_column_width(i as u16, *w)?;
    }
    for (i, r) in linhas.iter().enumerate() {
        let l = i as u32 + 3;
        let q = r.quando;
        use chrono::{Datelike, Timelike};
        let d = ExcelDateTime::from_ymd(q.year() as u16, q.month() as u8, q.day() as u8)?
            .and_hms(q.hour() as u16, q.minute() as u8, q.second() as f64)?;
        ws.write_datetime_with_format(l, 0, d, &dh)?;
        ws.write_string(l, 1, if r.usuario.is_empty() { "—" } else { &r.usuario })?;
        ws.write_string(l, 2, &r.acao)?;
        ws.write_string(l, 3, &r.detalhe)?;
    }
    if !linhas.is_empty() {
        ws.autofilter(2, 0, linhas.len() as u32 + 2, 3)?;
    }
    ws.set_freeze_panes(3, 0)?;
    wb.save_to_buffer()
}

impl App {
    // ------------------------------------------------------------------
    // Tela da auditoria
    // ------------------------------------------------------------------

    pub fn tela_auditoria(&mut self, ctx: &egui::Context) {
        let mut exportar = false;
        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    titulo(ui, "Auditoria");
                    ui.label(
                        RichText::new(
                            "Tudo o que é feito no programa fica registrado aqui: quem fez, o quê e \
                             quando. Os registros não podem ser apagados.",
                        )
                        .color(CINZA)
                        .size(13.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(botao_cor("Exportar Excel", VERDE).min_size(Vec2::new(0.0, 30.0)))
                            .on_hover_text("Salvar o que está na lista (com os filtros) numa planilha")
                            .clicked()
                        {
                            exportar = true;
                        }
                    });
                });
                ui.add_space(6.0);

                // Filtros
                let acoes: Vec<String> = {
                    let mut v: Vec<String> =
                        self.dados.auditoria.iter().map(|r| r.acao.clone()).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let usuarios: Vec<(u32, String)> = self
                    .dados
                    .usuarios
                    .iter()
                    .map(|u| {
                        (
                            u.id,
                            if u.ativo { u.nome.clone() } else { format!("{} (removido)", u.nome) },
                        )
                    })
                    .collect();
                ui.horizontal(|ui| {
                    let nada = |_: NaiveDate| false;
                    let faixa = Some((self.aud_de.min(self.aud_ate), self.aud_de.max(self.aud_ate)));
                    ui.label("De");
                    let t = data_br(self.aud_de);
                    seletor_data(ui, "aud_de", &mut self.aud_de, &t, faixa, &nada, false);
                    ui.label("até");
                    let t = data_br(self.aud_ate);
                    seletor_data(ui, "aud_ate", &mut self.aud_ate, &t, faixa, &nada, false);
                    for (rot, n) in [("Hoje", 0), ("7 dias", 6), ("30 dias", 29)] {
                        if ui.button(rot).clicked() {
                            self.aud_ate = hoje();
                            self.aud_de = hoje() - Duration::days(n);
                        }
                    }
                    ui.add_space(10.0);
                    ui.label("Usuário");
                    let nome_sel = match self.aud_usuario {
                        None => "Todos".to_string(),
                        Some(SEM_USUARIO) => "Sem usuário".to_string(),
                        Some(id) => usuarios
                            .iter()
                            .find(|u| u.0 == id)
                            .map(|u| u.1.clone())
                            .unwrap_or_default(),
                    };
                    egui::ComboBox::from_id_salt("aud_usuario")
                        .selected_text(nome_sel)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.aud_usuario, None, "Todos");
                            for (id, nome) in &usuarios {
                                ui.selectable_value(&mut self.aud_usuario, Some(*id), nome);
                            }
                            ui.selectable_value(&mut self.aud_usuario, Some(SEM_USUARIO), "Sem usuário")
                                .on_hover_text("Tentativas de entrar com senha errada");
                        });
                    ui.label("Ação");
                    egui::ComboBox::from_id_salt("aud_acao")
                        .selected_text(self.aud_acao.clone().unwrap_or_else(|| "Todas".into()))
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.aud_acao, None, "Todas");
                            for a in &acoes {
                                ui.selectable_value(&mut self.aud_acao, Some(a.clone()), a);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.aud_busca).margin(MARGEM_CAMPO)
                            .hint_text("Buscar no detalhe…")
                            .desired_width(180.0),
                    );
                });
                ui.add_space(6.0);

                let linhas = self.auditoria_filtrada();
                let total = linhas.len();
                ui.label(
                    RichText::new(if total > MOSTRAR {
                        format!("{total} registros (mostrando os {MOSTRAR} mais recentes)")
                    } else if total == 1 {
                        "1 registro".to_string()
                    } else {
                        format!("{total} registros")
                    })
                    .color(CINZA),
                );
                ui.add_space(4.0);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let colunas = |ui: &mut egui::Ui, a: RichText, b: RichText, c: RichText, d: RichText, wrap: bool| {
                        ui.horizontal_top(|ui| {
                            for (txt, w) in [(a, 128.0), (b, 130.0), (c, 120.0)] {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(w, 18.0),
                                    Layout::left_to_right(Align::Min),
                                    |ui| {
                                        ui.set_width(w);
                                        ui.add(egui::Label::new(txt).truncate());
                                    },
                                );
                            }
                            if wrap {
                                ui.add(egui::Label::new(d).wrap());
                            } else {
                                ui.label(d);
                            }
                        });
                    };
                    colunas(
                        ui,
                        RichText::new("Data e hora").strong().color(MARROM),
                        RichText::new("Usuário").strong().color(MARROM),
                        RichText::new("Ação").strong().color(MARROM),
                        RichText::new("Detalhe").strong().color(MARROM),
                        false,
                    );
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("aud_lista")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if linhas.is_empty() {
                                ui.label(RichText::new("Nenhum registro com esses filtros.").color(CINZA));
                            }
                            for r in linhas.iter().take(MOSTRAR) {
                                colunas(
                                    ui,
                                    RichText::new(r.quando.format("%d/%m/%Y %H:%M").to_string())
                                        .color(CINZA),
                                    if r.usuario.is_empty() {
                                        RichText::new("—").color(CINZA)
                                    } else {
                                        RichText::new(&r.usuario).strong()
                                    },
                                    RichText::new(format!(" {} ", r.acao))
                                        .background_color(cor_acao(&r.acao))
                                        .color(TEXTO)
                                        .size(13.0),
                                    RichText::new(&r.detalhe),
                                    true,
                                );
                                ui.add_space(3.0);
                            }
                        });
                });
            });
        if exportar {
            self.exportar_auditoria();
        }
    }

    /// Registros que passam nos filtros, do mais novo para o mais antigo.
    fn auditoria_filtrada(&self) -> Vec<Registro> {
        let (de, ate) = (self.aud_de.min(self.aud_ate), self.aud_de.max(self.aud_ate));
        let busca = sem_acento(self.aud_busca.trim());
        self.dados
            .auditoria
            .iter()
            .rev()
            .filter(|r| r.quando.date() >= de && r.quando.date() <= ate)
            .filter(|r| match self.aud_usuario {
                None => true,
                Some(SEM_USUARIO) => r.usuario_id.is_none(),
                Some(id) => r.usuario_id == Some(id),
            })
            .filter(|r| self.aud_acao.as_ref().is_none_or(|a| &r.acao == a))
            .filter(|r| busca.is_empty() || sem_acento(&r.detalhe).contains(&busca))
            .cloned()
            .collect()
    }

    fn exportar_auditoria(&mut self) {
        if self.demo {
            return;
        }
        let linhas = self.auditoria_filtrada();
        let refs: Vec<&Registro> = linhas.iter().collect();
        let (de, ate) = (self.aud_de.min(self.aud_ate), self.aud_de.max(self.aud_ate));
        let titulo = format!(
            "Auditoria {} — {} a {}",
            self.dados.nome_padaria,
            data_br(de),
            data_br(ate)
        );
        let nome = format!(
            "Auditoria {} a {}.xlsx",
            de.format("%d-%m-%Y"),
            ate.format("%d-%m-%Y")
        );
        let mut dlg = rfd::FileDialog::new()
            .set_title("Salvar a auditoria em Excel")
            .set_file_name(nome)
            .add_filter("Planilha do Excel", &["xlsx"]);
        if let Some(p) = std::env::var_os("USERPROFILE")
            .map(|u| std::path::PathBuf::from(u).join("Documents"))
            .filter(|p| p.is_dir())
        {
            dlg = dlg.set_directory(p);
        }
        let Some(mut caminho) = dlg.save_file() else {
            return;
        };
        if !caminho
            .extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("xlsx"))
        {
            let mut n = caminho.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            n.push(".xlsx");
            caminho.set_file_name(n);
        }
        match gerar_excel_auditoria(&refs, &titulo)
            .map_err(|e| e.to_string())
            .and_then(|b| std::fs::write(&caminho, b).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                crate::telas::abrir_arquivo(&caminho, true);
                self.avisar("Auditoria salva em Excel.", true);
            }
            Err(e) => self.avisar(
                format!("Não foi possível salvar ({e}). Se o arquivo estiver aberto, feche-o."),
                false,
            ),
        }
    }

    // ------------------------------------------------------------------
    // Ajustes: restaurar uma cópia
    // ------------------------------------------------------------------

    pub fn cartao_restaurar(&mut self, ui: &mut egui::Ui) {
        let mut restaurar = false;
        let mut listar = false;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Restaurar uma cópia").strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let t = if self.copias_lista.is_some() { "Atualizar lista" } else { "Ver as cópias" };
                    if ui.button(t).clicked() {
                        listar = true;
                    }
                });
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Volta os dados para como estavam quando a cópia foi feita. Antes, o \
                         programa guarda uma cópia de como está agora. Os usuários e a auditoria \
                         não mudam.",
                    )
                    .color(CINZA)
                    .size(13.0),
                )
                .wrap(),
            );
            let Some(lista) = self.copias_lista.clone() else {
                return;
            };
            if lista.is_empty() {
                ui.label(RichText::new("Ainda não há cópias.").color(CINZA));
                return;
            }
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("lista_copias")
                .max_height(230.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for c in &lista {
                        let sel = self.copia_escolhida.as_ref() == Some(&c.pasta);
                        let tipo = if c.automatica { "automática" } else { "manual" };
                        let resumo = if c.problema {
                            "não dá para ler (estragada)".to_string()
                        } else {
                            let ultima = c
                                .ultima_venda
                                .map(|q| format!(", última venda {}", q.format("%d/%m %H:%M")))
                                .unwrap_or_default();
                            format!(
                                "{} vendas, {} produtos{ultima}{}",
                                c.vendas,
                                c.produtos,
                                if c.formato_antigo { " (formato antigo)" } else { "" }
                            )
                        };
                        ui.horizontal(|ui| {
                            let r = ui.add_enabled(
                                !c.problema,
                                egui::SelectableLabel::new(
                                    sel,
                                    RichText::new(format!("{} ({tipo})", c.quando)).strong(),
                                ),
                            );
                            if r.clicked() {
                                self.copia_escolhida = Some(c.pasta.clone());
                                self.restaurar_senha.clear();
                            }
                            ui.label(RichText::new(resumo).color(CINZA).size(13.0));
                        });
                    }
                });
            if let Some(c) = self
                .copia_escolhida
                .as_ref()
                .and_then(|p| lista.iter().find(|c| &c.pasta == p))
            {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(Color32::from_rgb(253, 236, 232))
                    .stroke(egui::Stroke::new(1.0_f32, VERMELHO))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Restaurar a cópia de {}? Tudo o que foi feito depois dela \
                                     (vendas, encomendas, produtos...) sai do programa, mas fica \
                                     guardado na cópia que será feita agora.",
                                    c.quando
                                ))
                                .color(TEXTO),
                            )
                            .wrap(),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Sua senha");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.restaurar_senha).margin(MARGEM_CAMPO)
                                    .password(true)
                                    .desired_width(150.0),
                            );
                            if ui
                                .add_enabled(
                                    !self.restaurar_senha.is_empty(),
                                    botao_cor("Restaurar esta cópia", VERMELHO),
                                )
                                .clicked()
                            {
                                restaurar = true;
                            }
                            if ui.button("Cancelar").clicked() {
                                self.copia_escolhida = None;
                                self.restaurar_senha.clear();
                            }
                        });
                    });
            }
        });
        if listar {
            self.copias_lista = Some(banco::listar_copias(&Dados::pasta()));
            self.copia_escolhida = None;
        }
        if restaurar {
            self.restaurar_copia();
        }
    }

    /// Limpa o que estava aberto nas telas (depois de zerar ou restaurar).
    pub fn limpar_telas(&mut self) {
        self.carrinho.clear();
        self.cliente_fiado = None;
        self.cli_sel = None;
        self.enc_editando = None;
        self.enc_recente = None;
        self.form_enc = FormEncomenda::nova();
        self.perdas_qtd.clear();
        self.carregar_form_produto(None);
        self.padaria_salva = Some((
            self.dados.nome_padaria.clone(),
            self.dados.telefone_padaria.clone(),
            self.dados.endereco_padaria.clone(),
        ));
    }

    fn restaurar_copia(&mut self) {
        let senha = std::mem::take(&mut self.restaurar_senha);
        if self.demo || self.somente_leitura {
            self.avisar("Esta janela não grava alterações.", false);
            return;
        }
        let confere = self
            .usuario
            .and_then(|id| self.dados.usuario(id))
            .is_some_and(|u| u.admin && senha_confere(&senha, &u.senha));
        if !confere {
            self.avisar("Senha incorreta. Nada foi mudado.", false);
            return;
        }
        let Some(dir) = self.copia_escolhida.clone() else {
            return;
        };
        let quando = self
            .copias_lista
            .as_ref()
            .and_then(|l| l.iter().find(|c| c.pasta == dir))
            .map(|c| c.quando.clone())
            .unwrap_or_default();
        let copia = match banco::ler_copia(&dir) {
            Ok(d) => d,
            Err(e) => {
                self.avisar(format!("Não consegui ler a cópia ({e}). Nada foi mudado."), false);
                return;
            }
        };
        let antes = match self.dados.copia_seguranca() {
            Ok(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            Err(e) => {
                self.avisar(
                    format!("Não consegui guardar a situação atual ({e}). Nada foi mudado."),
                    false,
                );
                return;
            }
        };
        self.dados.restaurar_de(copia);
        self.auditar(
            "Dados",
            format!(
                "Restaurou a cópia de {quando} (como estava antes ficou em copias\\{antes})"
            ),
        );
        match self.dados.salvar_tudo_em(&Dados::pasta()) {
            Ok(()) => {
                self.limpar_telas();
                self.copia_escolhida = None;
                self.copias_lista = None;
                self.avisar(
                    format!("Cópia de {quando} restaurada. A situação de antes ficou em copias\\{antes}."),
                    true,
                );
            }
            Err(e) => {
                let c = Dados::carregar();
                self.dados = c.dados;
                self.avisar(format!("Não foi possível restaurar ({e}). Nada foi mudado."), false);
            }
        }
    }
}
