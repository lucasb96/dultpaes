//! Tela de encomendas: itens do cadastro ou digitados à mão, endereço de entrega,
//! sinal, recebimento do restante e o PDF para mandar ao cliente.

use crate::modelo::*;
use crate::relatorio::{gerar_pdf_encomenda, nome_arquivo_encomenda};
use crate::telas::{abrir_arquivo, ler_data, ler_hora};
use crate::*;
use chrono::NaiveDate;
use eframe::egui::{self, Align, Color32, Layout, RichText, Vec2};

/// Faixa verde com um recado e botões.
fn faixa_ok(ui: &mut egui::Ui, conteudo: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(Color32::from_rgb(226, 242, 231))
        .stroke(egui::Stroke::new(1.0_f32, VERDE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(conteudo);
        });
}

/// Itens da encomenda em uma linha, para a auditoria.
fn resumo_itens_enc(itens: &[ItemEncomenda]) -> String {
    itens
        .iter()
        .map(|i| match i.unidade {
            Unidade::Kg => format!("{} kg {}", qtd_txt(i.qtd, i.unidade), i.nome),
            Unidade::Un => format!("{} {}", qtd_txt(i.qtd, i.unidade), i.nome),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn subtitulo(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(16.0).strong().color(MARROM));
}

impl App {
    fn salvar_encomenda(&mut self) {
        let f = &self.form_enc;
        if f.cliente.trim().is_empty() {
            self.avisar("Informe o nome do cliente.", false);
            return;
        }
        if f.itens.is_empty() {
            self.avisar(
                "Acrescente pelo menos um item: escolha um produto ou digite um item à mão.",
                false,
            );
            return;
        }
        let itens = match f.itens_lidos() {
            Ok(v) => v,
            Err(m) => {
                self.avisar(m, false);
                return;
            }
        };
        let Some(data) = ler_data(&f.data) else {
            self.avisar("Data inválida. Use dd/mm/aaaa (ex.: 25/12/2026).", false);
            return;
        };
        let Some(hora) = ler_hora(&f.hora) else {
            self.avisar("Hora inválida. Use hh:mm (ex.: 15:30).", false);
            return;
        };
        let taxa = f.taxa_lida();
        let valor = arred(itens.iter().map(|i| i.subtotal()).sum::<f64>() + taxa);
        let cliente = f.cliente.trim().to_string();
        let telefone = f.telefone.trim().to_string();
        let descricao = f.descricao.trim().to_string();
        let endereco = f.endereco.trim().to_string();
        match self.enc_editando {
            Some(id) => {
                let resumo_novo = format!(
                    "Alterou a encomenda nº {id} de {cliente}: {}, entrega {} {}, total {}",
                    resumo_itens_enc(&itens),
                    data_br(data),
                    hora,
                    brl(valor)
                );
                self.auditar("Encomenda", resumo_novo);
                if let Some(e) = self.dados.encomendas.iter_mut().find(|e| e.id == id) {
                    e.cliente = cliente;
                    e.telefone = telefone;
                    e.descricao = descricao;
                    e.entrega = data;
                    e.hora = hora;
                    e.valor = valor;
                    e.itens = itens;
                    e.endereco = endereco;
                    e.taxa_entrega = taxa;
                }
                self.enc_editando = None;
                self.salvar();
                self.enc_recente = Some(id);
                self.enc_pdf = None;
                self.avisar(format!("Encomenda nº {id} atualizada."), true);
            }
            None => {
                let sinal = arred(ler_num(&f.sinal).unwrap_or(0.0).max(0.0));
                let forma = f.forma_sinal;
                let id = self.dados.novo_id();
                let quando = agora();
                self.auditar(
                    "Encomenda",
                    format!(
                        "Anotou a encomenda nº {id} de {cliente}: {}, entrega {} {}, total {}{}",
                        resumo_itens_enc(&itens),
                        data_br(data),
                        hora,
                        brl(valor),
                        if sinal > 0.004 {
                            format!(", sinal {} ({})", brl(sinal), forma.nome())
                        } else {
                            String::new()
                        }
                    ),
                );
                self.dados.encomendas.push(Encomenda {
                    id,
                    cliente,
                    telefone,
                    descricao,
                    entrega: data,
                    hora,
                    valor,
                    sinal,
                    status: StatusEncomenda::Pendente,
                    criada: quando,
                    itens,
                    endereco,
                    taxa_entrega: taxa,
                });
                if sinal > 0.004 {
                    let pid = self.dados.novo_id();
                    self.dados.pag_encomendas.push(PagEncomenda {
                        id: pid,
                        encomenda_id: id,
                        quando,
                        valor: sinal,
                        forma,
                        tipo: "Sinal".into(),
                    });
                }
                self.salvar();
                self.enc_recente = Some(id);
                self.enc_pdf = None;
                self.avisar(
                    format!("Encomenda nº {id} anotada para {}.", data_br(data)),
                    true,
                );
            }
        }
        self.form_enc = FormEncomenda::nova();
    }

    fn editar_encomenda(&mut self, id: u32) {
        let Some(e) = self.dados.encomendas.iter().find(|e| e.id == id) else {
            return;
        };
        // Encomendas antigas tinham só o texto do pedido: vira um item digitado à mão.
        let (itens, obs) = if e.itens.is_empty() && !e.descricao.trim().is_empty() {
            (
                vec![FormItemEnc {
                    produto_id: None,
                    nome: e.descricao.replace('\n', " ").trim().to_string(),
                    unidade: Unidade::Un,
                    qtd: "1".into(),
                    preco: if e.valor > 0.004 { num_campo(e.valor) } else { String::new() },
                }],
                String::new(),
            )
        } else {
            (e.itens.iter().map(FormItemEnc::de).collect(), e.descricao.clone())
        };
        self.form_enc = FormEncomenda {
            cliente: e.cliente.clone(),
            telefone: e.telefone.clone(),
            descricao: obs,
            data: data_br(e.entrega),
            hora: e.hora.clone(),
            endereco: e.endereco.clone(),
            itens,
            taxa: if e.taxa_entrega > 0.004 { num_campo(e.taxa_entrega) } else { String::new() },
            ..FormEncomenda::nova()
        };
        self.enc_editando = Some(id);
        self.enc_recente = None;
    }

    /// Recebe o que falta de uma encomenda.
    fn receber_encomenda(&mut self, id: u32, forma: Pagamento) {
        let pid = self.dados.novo_id();
        let Some(e) = self.dados.encomendas.iter_mut().find(|e| e.id == id) else {
            return;
        };
        let falta = arred(e.valor - e.sinal);
        if falta <= 0.004 {
            return;
        }
        e.sinal = e.valor;
        let cliente = e.cliente.clone();
        self.auditar(
            "Encomenda",
            format!(
                "Recebeu {} da encomenda nº {id} de {cliente} ({})",
                brl(falta),
                forma.nome()
            ),
        );
        self.dados.pag_encomendas.push(PagEncomenda {
            id: pid,
            encomenda_id: id,
            quando: agora(),
            valor: falta,
            forma,
            tipo: "Restante".into(),
        });
        self.salvar();
        self.avisar(
            format!("Recebido {} da encomenda nº {id} ({}).", brl(falta), forma.nome()),
            true,
        );
    }

    /// Salva o PDF de uma encomenda onde a pessoa escolher.
    fn pdf_encomenda(&mut self, id: u32) {
        let Some(e) = self.dados.encomendas.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        if self.demo {
            return;
        }
        let mut dlg = rfd::FileDialog::new()
            .set_title("Salvar o PDF da encomenda")
            .set_file_name(nome_arquivo_encomenda(&e))
            .add_filter("Documento PDF", &["pdf"]);
        let pasta = self
            .enc_pdf
            .as_ref()
            .or(self.ultimo_export.as_ref())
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
            .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("pdf"))
        {
            let mut nome = caminho.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            nome.push(".pdf");
            caminho.set_file_name(nome);
        }
        let bytes = gerar_pdf_encomenda(
            &e,
            &self.dados.nome_padaria,
            &self.dados.telefone_padaria,
            &self.dados.endereco_padaria,
            agora(),
        );
        match std::fs::write(&caminho, bytes) {
            Ok(()) => {
                self.enc_pdf = Some(caminho);
                self.enc_recente = None;
                self.avisar(format!("PDF da encomenda nº {id} salvo."), true);
            }
            Err(err) => self.avisar(
                format!(
                    "Não foi possível salvar o PDF ({err}). Se ele estiver aberto em outro \
                     programa, feche-o e tente de novo."
                ),
                false,
            ),
        }
    }

    /// Abre o WhatsApp do cliente com o resumo da encomenda já escrito.
    /// Sem telefone com DDD, copia a mensagem para colar onde quiser.
    fn whatsapp_encomenda(&mut self, ctx: &egui::Context, id: u32) {
        let Some(e) = self.dados.encomendas.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        let texto = e.texto_whatsapp(&self.dados.nome_padaria);
        match link_whatsapp(&e.telefone, &texto) {
            Some(url) => {
                if !self.demo {
                    let _ = std::process::Command::new("rundll32")
                        .args(["url.dll,FileProtocolHandler", &url])
                        .spawn();
                }
                self.avisar(
                    format!("Abrindo o WhatsApp de {}… confira a mensagem e toque em enviar.", e.cliente),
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

    /// Escolher produtos do cadastro e digitar itens à mão; lista dos itens.
    fn form_itens(&mut self, ui: &mut egui::Ui) {
        subtitulo(ui, "Itens da encomenda");
        ui.add_space(2.0);
        let r = ui.add(
            egui::TextEdit::singleline(&mut self.form_enc.busca).margin(MARGEM_CAMPO)
                .hint_text("Buscar produto do cadastro…")
                .desired_width(f32::INFINITY),
        );
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let busca = sem_acento(self.form_enc.busca.trim());
        let mut escolhido: Option<Produto> = None;
        if !busca.is_empty() {
            let achados: Vec<&Produto> = self
                .dados
                .produtos
                .iter()
                .filter(|p| p.ativo && sem_acento(&p.nome).contains(&busca))
                .take(6)
                .collect();
            if enter {
                escolhido = achados.first().map(|p| (*p).clone());
            }
            egui::Frame::new()
                .fill(Color32::from_rgb(254, 250, 242))
                .stroke(egui::Stroke::new(1.0_f32, BORDA))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if achados.is_empty() {
                        ui.label(
                            RichText::new("Nenhum produto com esse nome. Digite-o à mão abaixo.")
                                .color(CINZA)
                                .size(13.0),
                        );
                    }
                    for p in &achados {
                        let preco = match p.unidade {
                            Unidade::Kg => format!("{}/kg", brl(p.preco)),
                            Unidade::Un => brl(p.preco),
                        };
                        let b = egui::Button::new(
                            RichText::new(format!("+  {}   —   {}", p.nome, preco)).size(14.0),
                        )
                        .fill(Color32::TRANSPARENT)
                        .min_size(Vec2::new(ui.available_width(), 26.0));
                        if ui.add(b).clicked() {
                            escolhido = Some((*p).clone());
                        }
                    }
                });
        }
        if let Some(p) = escolhido {
            self.form_enc.acrescentar_produto(&p);
            self.form_enc.busca.clear();
        }

        ui.add_space(6.0);
        ui.label(RichText::new("Não está no cadastro? Digite o item:").color(CINZA).size(13.0));
        let mut acrescentar = false;
        {
            let f = &mut self.form_enc;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let r1 = ui.add(
                    egui::TextEdit::singleline(&mut f.manual_nome).margin(MARGEM_CAMPO)
                        .hint_text("Ex.: Bolo personalizado")
                        .desired_width(168.0),
                );
                if f.focar_manual {
                    r1.request_focus();
                    f.focar_manual = false;
                }
                let r2 = ui.add(
                    egui::TextEdit::singleline(&mut f.manual_qtd).margin(MARGEM_CAMPO)
                        .hint_text("Qtd")
                        .desired_width(36.0),
                );
                let r3 = ui.add(
                    egui::TextEdit::singleline(&mut f.manual_preco).margin(MARGEM_CAMPO)
                        .hint_text("Preço")
                        .desired_width(62.0),
                );
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && (r1.lost_focus() || r2.lost_focus() || r3.lost_focus());
                if ui
                    .add(botao_cor("+", MARROM).min_size(Vec2::new(30.0, 24.0)))
                    .on_hover_text("Acrescentar este item")
                    .clicked()
                    || enter
                {
                    acrescentar = true;
                }
            });
        }
        if acrescentar {
            let f = &mut self.form_enc;
            let nome = f.manual_nome.trim().to_string();
            if nome.is_empty() {
                self.avisar("Escreva o nome do item para acrescentar.", false);
            } else if !f.manual_qtd.trim().is_empty()
                && !ler_num(&f.manual_qtd).is_some_and(|q| q > 0.0)
            {
                self.avisar("Quantidade inválida.", false);
            } else if !f.manual_preco.trim().is_empty()
                && !ler_num(&f.manual_preco).is_some_and(|p| p >= 0.0)
            {
                self.avisar("Preço inválido.", false);
            } else {
                let qtd = ler_num(&f.manual_qtd).unwrap_or(1.0);
                f.itens.push(FormItemEnc {
                    produto_id: None,
                    nome,
                    unidade: Unidade::Un,
                    qtd: qtd_txt(qtd, Unidade::Un),
                    preco: ler_num(&f.manual_preco).map(num_campo).unwrap_or_default(),
                });
                f.manual_nome.clear();
                f.manual_qtd = "1".into();
                f.manual_preco.clear();
                f.focar_manual = true;
            }
        }

        ui.add_space(8.0);
        let f = &mut self.form_enc;
        if f.itens.is_empty() {
            ui.label(RichText::new("Nenhum item ainda.").color(CINZA).italics());
            return;
        }
        let mut remover = None;
        egui::Frame::new()
            .fill(Color32::from_rgb(254, 252, 247))
            .stroke(egui::Stroke::new(1.0_f32, BORDA))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Grid::new("itens_enc")
                    .num_columns(5)
                    .spacing([6.0, 5.0])
                    .show(ui, |ui| {
                        for t in ["Qtd", "Item", "Preço", "Subtotal", ""] {
                            ui.label(RichText::new(t).size(12.0).color(CINZA));
                        }
                        ui.end_row();
                        for (i, it) in f.itens.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                ui.add(egui::TextEdit::singleline(&mut it.qtd).margin(MARGEM_CAMPO).desired_width(40.0));
                                if it.unidade == Unidade::Kg {
                                    ui.label(RichText::new("kg").size(12.0).color(CINZA));
                                }
                            });
                            if it.produto_id.is_some() {
                                ui.allocate_ui(Vec2::new(150.0, 22.0), |ui| {
                                    ui.set_width(150.0);
                                    ui.add(egui::Label::new(RichText::new(&it.nome)).truncate())
                                        .on_hover_text(&it.nome);
                                });
                            } else {
                                ui.add(
                                    egui::TextEdit::singleline(&mut it.nome).margin(MARGEM_CAMPO)
                                        .desired_width(150.0)
                                        .text_color(MARROM_CLARO),
                                )
                                .on_hover_text("Item digitado à mão (fora do cadastro)");
                            }
                            ui.add_sized(
                                [64.0, 22.0],
                                egui::TextEdit::singleline(&mut it.preco).margin(MARGEM_CAMPO).hint_text("0,00"),
                            );
                            let q = match it.unidade {
                                Unidade::Kg => ler_peso(&it.qtd),
                                Unidade::Un => ler_num(&it.qtd),
                            };
                            let pr = ler_num(&it.preco).unwrap_or(0.0);
                            let sub = match q {
                                Some(q) if pr > 0.004 => RichText::new(brl(arred(q * pr))).strong(),
                                Some(_) => RichText::new("a combinar").color(CINZA).size(12.5),
                                None => RichText::new("?").color(VERMELHO).strong(),
                            };
                            ui.label(sub);
                            if ui.small_button("×").on_hover_text("Tirar este item").clicked() {
                                remover = Some(i);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(i) = remover {
            f.itens.remove(i);
        }
    }

    pub fn tela_encomendas(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("form_enc")
            .exact_width(460.0)
            .resizable(false)
            .frame(painel_lateral())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("form_enc_rolar")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.form_encomenda(ui);
                    });
            });

        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| self.lista_encomendas(ui));
    }

    fn form_encomenda(&mut self, ui: &mut egui::Ui) {
        let editando = self.enc_editando;
        match editando {
            Some(id) => titulo(ui, &format!("Editar encomenda nº {id}")),
            None => titulo(ui, "Nova encomenda"),
        }
        ui.add_space(6.0);
        let pago = editando
            .and_then(|id| self.dados.encomendas.iter().find(|e| e.id == id))
            .map(|e| e.sinal)
            .unwrap_or(0.0);
        {
            let f = &mut self.form_enc;
            egui::Grid::new("genc")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Cliente");
                    ui.add(egui::TextEdit::singleline(&mut f.cliente).margin(MARGEM_CAMPO).desired_width(300.0));
                    ui.end_row();
                    ui.label("Telefone");
                    ui.add(
                        egui::TextEdit::singleline(&mut f.telefone).margin(MARGEM_CAMPO)
                            .hint_text("(00) 00000-0000")
                            .desired_width(300.0),
                    );
                    ui.end_row();
                    ui.label("Entrega");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut f.data).margin(MARGEM_CAMPO)
                                .hint_text("dd/mm/aaaa")
                                .desired_width(100.0),
                        );
                        ui.label("às");
                        ui.add(
                            egui::TextEdit::singleline(&mut f.hora).margin(MARGEM_CAMPO)
                                .hint_text("hh:mm")
                                .desired_width(56.0),
                        );
                    });
                    ui.end_row();
                    ui.label("Endereço");
                    ui.vertical(|ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut f.endereco).margin(MARGEM_CAMPO)
                                .hint_text("Rua, número, complemento, bairro")
                                .desired_rows(2)
                                .desired_width(300.0),
                        );
                        ui.label(
                            RichText::new("Deixe vazio se o cliente vai retirar na padaria.")
                                .size(12.0)
                                .color(CINZA),
                        );
                    });
                    ui.end_row();
                });
        }
        ui.add_space(10.0);
        self.form_itens(ui);
        ui.add_space(10.0);

        let mut salvar = false;
        let mut cancelar_edicao = false;
        {
            let f = &mut self.form_enc;
            ui.label("Observações");
            ui.add(
                egui::TextEdit::multiline(&mut f.descricao).margin(MARGEM_CAMPO)
                    .hint_text("Ex.: escrever \"Parabéns, Ana\", vela nº 5, sem lactose")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            let soma = f.soma_parcial();
            let taxa = f.taxa_lida();
            let total = arred(soma + taxa);
            egui::Grid::new("genc_valores")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Itens");
                    ui.label(brl(soma));
                    ui.end_row();
                    ui.label("Taxa de entrega");
                    ui.add(
                        egui::TextEdit::singleline(&mut f.taxa).margin(MARGEM_CAMPO)
                            .hint_text("0,00")
                            .desired_width(100.0),
                    );
                    ui.end_row();
                    ui.label(RichText::new("Total").strong());
                    ui.label(
                        RichText::new(if total > 0.004 { brl(total) } else { "a combinar".into() })
                            .size(18.0)
                            .strong()
                            .color(MARROM),
                    );
                    ui.end_row();
                    if editando.is_some() {
                        ui.label("Já pago");
                        ui.label(RichText::new(brl(pago)).strong().color(VERDE));
                        ui.end_row();
                    } else {
                        ui.label("Sinal pago");
                        ui.add(
                            egui::TextEdit::singleline(&mut f.sinal).margin(MARGEM_CAMPO)
                                .hint_text("0,00")
                                .desired_width(100.0),
                        );
                        ui.end_row();
                        if ler_num(&f.sinal).is_some_and(|v| v > 0.004) {
                            ui.label("Pago com");
                            escolher_forma(ui, &mut f.forma_sinal);
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let texto = if editando.is_some() { "Salvar alterações" } else { "Anotar encomenda" };
                if ui
                    .add(botao_cor(texto, VERDE).min_size(Vec2::new(170.0, 34.0)))
                    .clicked()
                {
                    salvar = true;
                }
                if editando.is_some() && ui.button("Cancelar edição").clicked() {
                    cancelar_edicao = true;
                }
            });
        }
        if editando.is_some() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Para registrar o pagamento do restante, use o botão \"Receber\" na encomenda.",
                )
                .size(12.5)
                .color(CINZA),
            );
        }
        if salvar {
            self.salvar_encomenda();
        }
        if cancelar_edicao {
            self.enc_editando = None;
            self.form_enc = FormEncomenda::nova();
        }
    }

    fn lista_encomendas(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            titulo(ui, "Encomendas");
            ui.add_space(12.0);
            ui.selectable_value(&mut self.filtro_enc, FiltroEnc::Abertas, "Em aberto");
            ui.selectable_value(&mut self.filtro_enc, FiltroEnc::Hoje, "Para hoje");
            ui.selectable_value(&mut self.filtro_enc, FiltroEnc::Todas, "Todas");
            ui.add_space(6.0);
            if ui
                .selectable_label(
                    self.filtro_enc == FiltroEnc::Agenda,
                    RichText::new("Agenda e produção").strong(),
                )
                .on_hover_text("Encomendas da semana ou do mês e o que produzir em cada dia")
                .clicked()
            {
                self.filtro_enc = FiltroEnc::Agenda;
            }
        });
        ui.add_space(6.0);

        // Recado depois de anotar, com os botões do PDF e do WhatsApp
        let mut gerar_pdf = None;
        let mut whats = None;
        if let Some(id) = self.enc_recente {
            match self.dados.encomendas.iter().find(|e| e.id == id) {
                Some(e) => {
                    let mut fechar = false;
                    faixa_ok(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Nº {id} de {} salva.", e.cliente))
                                .color(VERDE)
                                .strong(),
                        );
                        if ui
                            .add(botao_cor("Gerar PDF", AZUL))
                            .on_hover_text("Salvar o PDF da encomenda para mandar ao cliente")
                            .clicked()
                        {
                            gerar_pdf = Some(id);
                        }
                        if ui
                            .add(botao_cor("Enviar pelo WhatsApp", VERDE_WHATS))
                            .on_hover_text("Abre a conversa com o cliente com o resumo já escrito")
                            .clicked()
                        {
                            whats = Some(id);
                        }
                        if ui.small_button("×").on_hover_text("Fechar aviso").clicked() {
                            fechar = true;
                        }
                    });
                    if fechar {
                        self.enc_recente = None;
                    }
                    ui.add_space(6.0);
                }
                None => self.enc_recente = None,
            }
        }
        if let Some(c) = self.enc_pdf.clone() {
            let mut fechar = false;
            faixa_ok(ui, |ui| {
                let nome = c
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                ui.label(RichText::new("PDF salvo:").color(VERDE).strong());
                ui.label(RichText::new(nome).color(TEXTO));
                if ui.button("Abrir").clicked() {
                    abrir_arquivo(&c, false);
                }
                if ui
                    .button("Mostrar na pasta")
                    .on_hover_text("Para anexar no WhatsApp ou no e-mail")
                    .clicked()
                {
                    abrir_arquivo(&c, true);
                }
                if ui.small_button("×").on_hover_text("Fechar aviso").clicked() {
                    fechar = true;
                }
            });
            if fechar {
                self.enc_pdf = None;
            }
            ui.add_space(6.0);
        }
        ui.add_space(2.0);

        if self.filtro_enc == FiltroEnc::Agenda {
            if let Some(id) = self.agenda_encomendas(ui) {
                self.editar_encomenda(id);
            }
            if let Some(id) = gerar_pdf {
                self.pdf_encomenda(id);
            }
            if let Some(id) = whats {
                self.whatsapp_encomenda(ui.ctx(), id);
            }
            return;
        }

        let h = hoje();
        let filtro = self.filtro_enc;
        let mut ids: Vec<(NaiveDate, String, u32)> = self
            .dados
            .encomendas
            .iter()
            .filter(|e| match filtro {
                FiltroEnc::Abertas => e.status.aberta(),
                FiltroEnc::Hoje => e.entrega == h && e.status.aberta(),
                FiltroEnc::Todas | FiltroEnc::Agenda => true,
            })
            .map(|e| (e.entrega, e.hora.clone(), e.id))
            .collect();
        ids.sort();
        if filtro == FiltroEnc::Todas {
            ids.reverse();
        }
        let mut excluir = None;
        let mut editar = None;
        let mut receber = None;
        let mut mudou = false;
        let mut situacoes: Vec<String> = vec![];
        egui::ScrollArea::vertical()
            .id_salt("lenc")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if ids.is_empty() {
                    ui.label(RichText::new("Nenhuma encomenda aqui.").color(CINZA));
                }
                for (_, _, id) in ids {
                    let Some(e) = self.dados.encomendas.iter_mut().find(|e| e.id == id) else {
                        continue;
                    };
                    let confirmando = &mut self.confirmando;
                    cartao(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // Cabeçalho: nº, cliente, telefone e a situação (à direita).
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("#{}  {}", e.id, e.cliente))
                                    .size(17.0)
                                    .strong()
                                    .color(MARROM),
                            );
                            if !e.telefone.is_empty() {
                                ui.label(RichText::new(&e.telefone).color(CINZA));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let antes = e.status;
                                egui::ComboBox::from_id_salt(("st", e.id))
                                    .selected_text(e.status.nome())
                                    .width(130.0)
                                    .show_ui(ui, |ui| {
                                        for s in StatusEncomenda::TODOS {
                                            ui.selectable_value(&mut e.status, s, s.nome());
                                        }
                                    });
                                ui.label(RichText::new("Situação").color(CINZA).size(13.5));
                                if antes != e.status {
                                    mudou = true;
                                    situacoes.push(format!(
                                        "Encomenda nº {} de {}: {} para {}",
                                        e.id,
                                        e.cliente,
                                        antes.nome(),
                                        e.status.nome()
                                    ));
                                }
                            });
                        });
                        ui.label(e.resumo());
                        if !e.itens.is_empty() && !e.descricao.trim().is_empty() {
                            ui.label(
                                RichText::new(format!("Obs.: {}", e.descricao.trim()))
                                    .italics()
                                    .color(MARROM_CLARO),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            let quando = if e.entrega == h {
                                RichText::new(format!("Entrega: HOJE às {}", e.hora))
                                    .color(VERMELHO)
                                    .strong()
                            } else if e.entrega < h && e.status.aberta() {
                                RichText::new(format!(
                                    "Atrasada: {} {}",
                                    data_br(e.entrega),
                                    e.hora
                                ))
                                .color(VERMELHO)
                                .strong()
                            } else {
                                RichText::new(format!(
                                    "Entrega: {}, {} às {}",
                                    dia_semana(e.entrega),
                                    data_br(e.entrega),
                                    e.hora
                                ))
                                .strong()
                            };
                            ui.label(quando);
                            ui.label(RichText::new("•").color(CINZA));
                            if e.endereco.trim().is_empty() {
                                ui.label(RichText::new("Retirada na padaria").color(CINZA));
                            } else {
                                ui.label(
                                    RichText::new(format!(
                                        "Entregar em: {}",
                                        e.endereco.trim().replace('\n', ", ")
                                    ))
                                    .color(AZUL),
                                );
                            }
                        });
                        ui.add_space(2.0);
                        ui.separator();
                        // Rodapé: valores numa linha; recebimento e ações na de baixo.
                        let falta = arred(e.valor - e.sinal);
                        ui.horizontal_wrapped(|ui| {
                            if e.valor <= 0.004 {
                                ui.label("Valor: a combinar");
                                if e.sinal > 0.004 {
                                    ui.label(
                                        RichText::new(format!("Já pago: {}", brl(e.sinal))).color(CINZA),
                                    );
                                }
                            } else {
                                ui.label(RichText::new(format!("Valor: {}", brl(e.valor))).strong());
                                if e.taxa_entrega > 0.004 {
                                    ui.label(
                                        RichText::new(format!("(entrega {})", brl(e.taxa_entrega)))
                                            .color(CINZA),
                                    );
                                }
                                ui.label(
                                    RichText::new(format!("Já pago: {}", brl(e.sinal))).color(CINZA),
                                );
                                if falta > 0.004 {
                                    ui.label(
                                        RichText::new(format!("Falta: {}", brl(falta)))
                                            .color(VERMELHO)
                                            .strong(),
                                    );
                                } else {
                                    ui.label(RichText::new("Pago").color(VERDE).strong());
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if e.valor > 0.004 && falta > 0.004 {
                                ui.menu_button(
                                    RichText::new(format!("Receber {}", brl(falta)))
                                        .strong()
                                        .color(VERDE),
                                    |ui| {
                                        ui.label(RichText::new("Pago com:").color(CINZA));
                                        for f in Pagamento::RECEBER {
                                            if ui.button(f.nome()).clicked() {
                                                receber = Some((e.id, f));
                                                ui.close_menu();
                                            }
                                        }
                                    },
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if botao_confirmar(
                                    ui,
                                    confirmando,
                                    format!("encomenda-{}", e.id),
                                    "Excluir",
                                    if e.sinal > 0.004 {
                                        "Excluir? O valor pago sai do relatório"
                                    } else {
                                        "Excluir mesmo?"
                                    },
                                    false,
                                ) {
                                    excluir = Some(e.id);
                                }
                                if ui.button("Editar").clicked() {
                                    editar = Some(e.id);
                                }
                                if ui
                                    .add(botao_cor("PDF", AZUL))
                                    .on_hover_text("Gerar o PDF desta encomenda para o cliente")
                                    .clicked()
                                {
                                    gerar_pdf = Some(e.id);
                                }
                                let tem_tel = telefone_whatsapp(&e.telefone).is_some();
                                if ui
                                    .add(botao_cor(
                                        "WhatsApp",
                                        if tem_tel { VERDE_WHATS } else { CINZA },
                                    ))
                                    .on_hover_text(if tem_tel {
                                        "Abrir a conversa com o cliente com o resumo da encomenda já escrito"
                                    } else {
                                        "Telefone sem DDD: o clique copia a mensagem para colar no WhatsApp"
                                    })
                                    .clicked()
                                {
                                    whats = Some(e.id);
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        for s in situacoes {
            self.auditar("Encomenda", s);
        }
        if let Some(id) = excluir {
            if let Some(e) = self.dados.encomendas.iter().find(|e| e.id == id).cloned() {
                self.auditar(
                    "Encomenda",
                    format!(
                        "Excluiu a encomenda nº {id} de {} ({}, entrega {}, total {}, pago {})",
                        e.cliente,
                        e.resumo(),
                        data_br(e.entrega),
                        brl(e.valor),
                        brl(e.sinal)
                    ),
                );
            }
            self.dados.excluir_encomenda(id);
            if self.enc_editando == Some(id) {
                self.enc_editando = None;
                self.form_enc = FormEncomenda::nova();
            }
            if self.enc_recente == Some(id) {
                self.enc_recente = None;
            }
            self.avisar(format!("Encomenda nº {id} excluída."), true);
            mudou = true;
        }
        if mudou {
            self.salvar();
        }
        if let Some(id) = editar {
            self.editar_encomenda(id);
        }
        if let Some((id, forma)) = receber {
            self.receber_encomenda(id, forma);
        }
        if let Some(id) = gerar_pdf {
            self.pdf_encomenda(id);
        }
        if let Some(id) = whats {
            self.whatsapp_encomenda(ui.ctx(), id);
        }
    }
}
