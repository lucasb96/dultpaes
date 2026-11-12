//! Tela do caixa (vendas no balcão).

use crate::modelo::*;
use crate::*;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};

impl App {
    pub fn total_carrinho(&self) -> (f64, f64, f64) {
        let sub = arred(self.carrinho.iter().map(|i| i.subtotal()).sum());
        let v = ler_num(&self.desconto_txt).unwrap_or(0.0).max(0.0);
        let desc = if self.desconto_pct {
            arred(sub * v.min(100.0) / 100.0)
        } else {
            arred(v.min(sub))
        };
        (sub, desc, arred(sub - desc))
    }

    /// Recado quando o desconto passa do limite de quem não é administrador.
    pub fn erro_desconto(&self, sub: f64, desc: f64) -> Option<String> {
        let max = self.dados.desconto_max_pct;
        if self.eh_admin() || max <= 0.0 || sub <= 0.0 {
            return None;
        }
        (desc > arred(sub * max / 100.0) + 0.004).then(|| {
            format!(
                "Desconto acima de {}% ({}) só com o administrador.",
                num_pct(max),
                brl(arred(sub * max / 100.0))
            )
        })
    }

    /// Valores do pagamento dividido como foram digitados (erro se algum não é número).
    fn partes_lidas(&self) -> Result<Vec<ParteVenda>, String> {
        let mut v = vec![];
        for (i, f) in Pagamento::TODOS.iter().enumerate() {
            let t = self.partes_txt[i].trim();
            if t.is_empty() {
                continue;
            }
            match ler_num(t).filter(|x| *x >= 0.0) {
                Some(x) if x > 0.004 => v.push(ParteVenda { forma: *f, valor: arred(x) }),
                Some(_) => {}
                None => return Err(format!("Valor inválido em {}.", f.nome())),
            }
        }
        Ok(v)
    }

    /// Soma do pagamento dividido sem a forma `menos` (para o botão "Restante").
    fn soma_partes_sem(&self, menos: usize) -> f64 {
        arred(
            self.partes_txt
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != menos)
                .filter_map(|(_, t)| ler_num(t))
                .sum(),
        )
    }

    fn adicionar_ao_carrinho(&mut self, pid: u32, q: f64) {
        let Some(p) = self.dados.produto(pid).cloned() else {
            return;
        };
        if let Some(it) = self.carrinho.iter_mut().find(|i| i.produto_id == pid) {
            it.qtd = arred3(it.qtd + q);
        } else {
            self.carrinho.push(ItemVenda {
                produto_id: p.id,
                nome: p.nome.clone(),
                unidade: p.unidade,
                qtd: arred3(q),
                preco_unit: p.preco,
                custo_unit: None,
            });
        }
    }

    /// Clique num produto (ou Enter na busca). Produtos vendidos por quilo pedem o peso,
    /// a não ser que ele já tenha sido digitado no campo Quantidade.
    fn escolher_produto(&mut self, pid: u32) {
        let Some(unidade) = self.dados.produto(pid).map(|p| p.unidade) else {
            return;
        };
        let campo = self.qtd_txt.trim().to_string();
        let digitado = !campo.is_empty() && campo != "1";
        if unidade == Unidade::Kg {
            match ler_peso(&campo).filter(|_| digitado) {
                Some(kg) => self.adicionar_ao_carrinho(pid, kg),
                None => {
                    self.pesar = Some(pid);
                    self.peso_entrada.clear();
                    self.peso_foco = true;
                    return;
                }
            }
        } else {
            let q = ler_num(&campo).filter(|q| *q > 0.0).unwrap_or(1.0);
            self.adicionar_ao_carrinho(pid, q);
        }
        self.qtd_txt = "1".into();
    }

    pub fn finalizar_venda(&mut self) {
        if self.carrinho.is_empty() {
            self.avisar("Adicione produtos antes de finalizar.", false);
            return;
        }
        if self.somente_leitura {
            self.avisar(
                "Esta janela não grava vendas (veja o aviso no alto da tela).",
                false,
            );
            return;
        }
        let (sub, desc, total) = self.total_carrinho();
        if let Some(e) = self.erro_desconto(sub, desc) {
            self.avisar(e, false);
            return;
        }
        // Quanto vai em cada forma.
        let partes = if self.dividir {
            let partes = match self.partes_lidas() {
                Ok(p) => p,
                Err(e) => {
                    self.avisar(e, false);
                    return;
                }
            };
            let soma = arred(partes.iter().map(|p| p.valor).sum());
            if partes.is_empty() {
                self.avisar("Digite quanto foi pago em cada forma.", false);
                return;
            }
            if (soma - total).abs() > 0.004 {
                self.avisar(
                    format!(
                        "A soma das formas ({}) precisa ser igual ao total ({}).",
                        brl(soma),
                        brl(total)
                    ),
                    false,
                );
                return;
            }
            partes
        } else {
            vec![ParteVenda { forma: self.pagamento, valor: total }]
        };
        let em = |f: Pagamento| arred(partes.iter().filter(|p| p.forma == f).map(|p| p.valor).sum());
        let (dinheiro, no_fiado) = (em(Pagamento::Dinheiro), em(Pagamento::Fiado));

        // Dinheiro: o troco é sobre a parte paga em dinheiro.
        let mut recebido = total;
        if dinheiro > 0.004 {
            if let Some(r) = ler_num(&self.recebido_txt) {
                if r + 0.004 < dinheiro {
                    self.avisar("Valor recebido é menor que a parte em dinheiro.", false);
                    return;
                }
                recebido = arred(total + r - dinheiro);
            }
        }

        // Fiado: precisa do cliente e respeita o limite de crédito.
        let mut cliente_id = None;
        let mut acima_limite = String::new();
        if no_fiado > 0.004 {
            let Some(c) = self.cliente_fiado.and_then(|c| self.dados.cliente(c)).cloned() else {
                self.avisar("Escolha o cliente para vender fiado.", false);
                return;
            };
            if let Some(disp) = c.disponivel() {
                if no_fiado > disp + 0.004 {
                    if !self.eh_admin() {
                        self.avisar(
                            format!(
                                "Passa do limite de crédito de {} (limite {}, já deve {}, pode \
                                 comprar até {}). Só o administrador libera.",
                                c.nome,
                                brl(c.limite),
                                brl(c.saldo),
                                brl(disp)
                            ),
                            false,
                        );
                        return;
                    }
                    acima_limite = format!(", acima do limite de {}", brl(c.limite));
                }
            }
            cliente_id = Some(c.id);
        }

        let id = self.dados.novo_id();
        let mut itens = std::mem::take(&mut self.carrinho);
        for it in &mut itens {
            if let Some(p) = self.dados.produto_mut(it.produto_id) {
                p.baixar_estoque(it.qtd);
                // O custo do dia fica guardado: mudar o custo depois não mexe no passado.
                it.custo_unit = p.custo_conhecido();
            }
        }
        if let Some(c) = cliente_id.and_then(|c| self.dados.cliente_mut(c)) {
            c.saldo = arred(c.saldo + no_fiado);
        }
        let venda = Venda {
            id,
            quando: agora(),
            itens,
            desconto: desc,
            total,
            pagamento: partes[0].forma,
            recebido,
            cliente_id,
            cancelada: false,
            usuario_id: self.usuario,
            partes: if partes.len() > 1 { partes.clone() } else { vec![] },
        };
        let forma = match cliente_id.and_then(|c| self.dados.cliente(c)) {
            Some(c) => format!("{}, fiado para {}{acima_limite}", venda.forma_txt(), c.nome),
            None => venda.forma_txt(),
        };
        let desconto = if desc > 0.004 { format!(", desconto {}", brl(desc)) } else { String::new() };
        self.auditar(
            "Venda",
            format!(
                "Venda nº {id}: {} ({forma}{desconto}): {}",
                brl(total),
                crate::usuarios::itens_txt(&venda.itens)
            ),
        );
        let forma_curta = venda.forma_txt();
        self.dados.registrar_venda(venda);
        self.salvar();
        let troco = recebido - total;
        let msg = if dinheiro > 0.004 && troco > 0.004 {
            format!("Venda nº {id} registrada: {}. Troco: {}", brl(total), brl(troco))
        } else {
            format!("Venda nº {id} registrada: {} ({forma_curta})", brl(total))
        };
        self.avisar(msg, true);
        self.desconto_txt.clear();
        self.desconto_pct = false;
        self.recebido_txt.clear();
        self.pagamento = Pagamento::Dinheiro;
        self.dividir = false;
        self.partes_txt = Default::default();
        self.cliente_fiado = None;
        self.focar_busca = true;
    }

    /// Lista para escolher o cliente do fiado, com o quanto ele ainda pode comprar.
    fn escolher_cliente_fiado(&mut self, ui: &mut egui::Ui, valor_fiado: f64) {
        ui.horizontal(|ui| {
            ui.label("Cliente:");
            let atual = self
                .cliente_fiado
                .and_then(|c| self.dados.cliente(c))
                .map(|c| c.nome.clone())
                .unwrap_or_else(|| "Escolha…".into());
            egui::ComboBox::from_id_salt("cli_fiado")
                .selected_text(atual)
                .width(220.0)
                .show_ui(ui, |ui| {
                    for c in &self.dados.clientes {
                        let limite = match c.disponivel() {
                            Some(d) => format!(", pode {}", brl(d)),
                            None => String::new(),
                        };
                        ui.selectable_value(
                            &mut self.cliente_fiado,
                            Some(c.id),
                            format!("{}  (deve {}{limite})", c.nome, brl(c.saldo)),
                        );
                    }
                });
        });
        if self.dados.clientes.is_empty() {
            ui.label(
                RichText::new("Cadastre clientes na tela Fiado.")
                    .color(CINZA)
                    .size(12.5),
            );
        }
        if let Some(c) = self.cliente_fiado.and_then(|c| self.dados.cliente(c)) {
            if let Some(disp) = c.disponivel() {
                let passa = valor_fiado > disp + 0.004;
                ui.label(
                    RichText::new(if passa {
                        format!(
                            "Passa do limite: {} pode comprar até {} (limite {}).",
                            c.nome,
                            brl(disp),
                            brl(c.limite)
                        )
                    } else {
                        format!("Limite {}: ainda pode comprar {}.", brl(c.limite), brl(disp))
                    })
                    .color(if passa { VERMELHO } else { CINZA })
                    .size(13.0),
                );
            }
            if let Some(desde) = self.dados.devendo_desde(c.id) {
                let dias = (hoje() - desde).num_days();
                if dias > DIAS_FIADO_ATRASADO {
                    ui.label(
                        RichText::new(format!("Atenção: deve desde {} ({dias} dias).", data_br(desde)))
                            .color(VERMELHO)
                            .size(13.0),
                    );
                }
            }
        }
    }

    pub fn tela_caixa(&mut self, ctx: &egui::Context) {
        // Se nenhum campo está selecionado e algo foi digitado (o leitor de código de
        // barras "digita" os números), manda para a busca, que então recebe a leitura.
        if self.pesar.is_none() && ctx.memory(|m| m.focused().is_none()) {
            let digitou = ctx.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if !t.trim().is_empty()))
            });
            if digitou {
                ctx.memory_mut(|m| m.request_focus(egui::Id::new("busca_caixa")));
            }
        }
        egui::SidePanel::right("carrinho")
            .exact_width(420.0)
            .resizable(false)
            .frame(painel_lateral())
            .show(ctx, |ui| self.painel_carrinho(ui));

        egui::CentralPanel::default()
            .frame(painel_central())
            .show(ctx, |ui| {
                let mut enter_busca = false;
                ui.horizontal(|ui| {
                    titulo(ui, "Produtos");
                    ui.add_space(12.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.busca).margin(MARGEM_CAMPO)
                            .id(egui::Id::new("busca_caixa"))
                            .hint_text("Buscar ou bipar código… (Enter adiciona)")
                            .desired_width(330.0),
                    );
                    if self.focar_busca {
                        r.request_focus();
                        self.focar_busca = false;
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter_busca = true;
                    }
                    if !self.busca.is_empty()
                        && ui.small_button("✖").on_hover_text("Limpar a busca").clicked()
                    {
                        self.busca.clear();
                    }
                    ui.add_space(12.0);
                    ui.label("Quantidade:");
                    ui.add(egui::TextEdit::singleline(&mut self.qtd_txt).margin(MARGEM_CAMPO).desired_width(64.0))
                        .on_hover_text(
                            "Para vender vários de uma vez, digite a quantidade e clique no \
                             produto. Produtos vendidos por quilo pedem o peso ao clicar.",
                        );
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(self.cat_filtro.is_none(), "Todos")
                        .clicked()
                    {
                        self.cat_filtro = None;
                    }
                    for c in self.dados.nomes_categorias() {
                        if ui
                            .selectable_label(self.cat_filtro.as_deref() == Some(c.as_str()), &c)
                            .clicked()
                        {
                            self.cat_filtro = Some(c);
                        }
                    }
                });
                ui.add_space(8.0);

                let busca = sem_acento(self.busca.trim());
                let lista: Vec<Produto> = self
                    .dados
                    .produtos
                    .iter()
                    .filter(|p| p.ativo)
                    // Buscando, procura em todas as categorias.
                    .filter(|p| {
                        !busca.is_empty() || self.cat_filtro.as_ref().is_none_or(|c| &p.categoria == c)
                    })
                    .filter(|p| {
                        busca.is_empty()
                            || sem_acento(&p.nome).contains(&busca)
                            || (parece_codigo(&self.busca)
                                && p.codigo.starts_with(&limpar_codigo(&self.busca)))
                    })
                    .cloned()
                    .collect();

                let mut clicado = None;
                if enter_busca {
                    if parece_codigo(&self.busca) {
                        // Código de barras (o leitor digita os números e aperta Enter).
                        let codigo = limpar_codigo(&self.busca);
                        match self.dados.produto_por_codigo(&codigo) {
                            Some(p) => {
                                clicado = Some(p.id);
                                self.cod_desconhecido = None;
                            }
                            None => {
                                self.avisar(format!("Código {codigo} não cadastrado."), false);
                                self.cod_desconhecido = Some(codigo);
                            }
                        }
                        self.busca.clear();
                        self.focar_busca = true;
                    } else if let Some(p) = lista.first() {
                        clicado = Some(p.id);
                        self.busca.clear();
                        self.focar_busca = true;
                    }
                }

                // Código bipado que não existe: oferece cadastrar.
                let mut cadastrar = None;
                if let Some(c) = self.cod_desconhecido.clone() {
                    let mut fechar = false;
                    egui::Frame::new()
                        .fill(Color32::from_rgb(253, 236, 214))
                        .stroke(Stroke::new(1.0_f32, DOURADO))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("O código {c} não está cadastrado."))
                                        .color(MARROM)
                                        .strong(),
                                );
                                if ui
                                    .add(botao_cor("Cadastrar produto", MARROM))
                                    .on_hover_text("Abre Produtos com o código já preenchido")
                                    .clicked()
                                {
                                    cadastrar = Some(c.clone());
                                }
                                if ui.small_button("×").on_hover_text("Fechar aviso").clicked() {
                                    fechar = true;
                                }
                            });
                        });
                    ui.add_space(6.0);
                    if fechar {
                        self.cod_desconhecido = None;
                    }
                }
                if let Some(c) = cadastrar {
                    self.cod_desconhecido = None;
                    self.aba = Aba::Produtos;
                    self.carregar_form_produto(None);
                    self.form_prod.codigo = c.clone();
                    self.focar_nome_prod = true;
                    self.buscar_na_internet(&c);
                }
                egui::ScrollArea::vertical()
                    .id_salt("grade")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let largura = ui.available_width();
                        // Com fotos na lista, os cartões ficam mais largos e mais altos (todos
                        // iguais), para o nome caber ao lado da foto.
                        let com_fotos = lista.iter().any(|p| self.dados.foto(p.id).is_some());
                        let w_card = if com_fotos { 190.0 } else { 156.0 };
                        let esp = 10.0;
                        let colunas = (((largura + esp) / (w_card + esp)).floor() as usize).max(1);
                        let w = (largura - esp * (colunas as f32 - 1.0)) / colunas as f32 - 0.5;
                        if lista.is_empty() {
                            ui.label(RichText::new("Nenhum produto encontrado.").color(CINZA));
                        }
                        let h = if com_fotos { 100.0 } else { 84.0 };
                        for linha in lista.chunks(colunas) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = esp;
                                for p in linha {
                                    let foto = self.fotos_tex.do_produto(ui.ctx(), &self.dados, p.id);
                                    let base = cor(self.dados.cor_categoria(&p.categoria));
                                    if cartao_produto(ui, p, Vec2::new(w, h), base, foto.as_ref()) {
                                        clicado = Some(p.id);
                                    }
                                }
                            });
                            ui.add_space(esp - 7.0);
                        }
                    });
                if let Some(id) = clicado {
                    self.escolher_produto(id);
                }
            });

        self.janela_peso(ctx);
    }

    /// Janela que pede o peso de um produto vendido por quilo.
    fn janela_peso(&mut self, ctx: &egui::Context) {
        let Some(pid) = self.pesar else {
            return;
        };
        let Some(p) = self.dados.produto(pid).cloned() else {
            self.pesar = None;
            return;
        };
        let mut adicionar: Option<f64> = None;
        let mut fechar = false;
        let modal = egui::Modal::new(egui::Id::new("janela_peso"))
            .frame(
                egui::Frame::new()
                    .fill(BRANCO)
                    .stroke(Stroke::new(1.0_f32, BORDA))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.set_width(380.0);
                titulo(ui, &p.nome);
                ui.label(RichText::new(format!("{} o quilo", brl(p.preco))).color(CINZA));
                ui.add_space(10.0);
                ui.label(RichText::new("Peso na balança").strong());
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.peso_entrada).margin(MARGEM_CAMPO)
                        .hint_text("0,000")
                        .font(FontId::proportional(28.0))
                        .desired_width(190.0),
                );
                if self.peso_foco {
                    r.request_focus();
                    self.peso_foco = false;
                }
                ui.label(
                    RichText::new("Em quilos (0,350) ou em gramas (350).")
                        .size(12.5)
                        .color(CINZA),
                );
                ui.add_space(6.0);
                let peso = ler_peso(&self.peso_entrada);
                let conta = match peso {
                    Some(kg) => format!(
                        "{} kg × {} = {}",
                        peso_txt(kg),
                        brl(p.preco),
                        brl(arred(kg * p.preco))
                    ),
                    None => " ".into(),
                };
                ui.label(RichText::new(conta).strong().size(18.0).color(MARROM));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            peso.is_some(),
                            botao_cor("Adicionar  (Enter)", VERDE).min_size(Vec2::new(190.0, 38.0)),
                        )
                        .clicked()
                    {
                        adicionar = peso;
                    }
                    if ui
                        .add(egui::Button::new("Cancelar  (Esc)").min_size(Vec2::new(140.0, 38.0)))
                        .clicked()
                    {
                        fechar = true;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && peso.is_some() {
                    adicionar = peso;
                }
            });
        if modal.should_close() {
            fechar = true;
        }
        if let Some(kg) = adicionar {
            self.adicionar_ao_carrinho(pid, kg);
            self.pesar = None;
            self.qtd_txt = "1".into();
            self.focar_busca = true;
        } else if fechar {
            self.pesar = None;
            self.focar_busca = true;
        }
    }

    fn painel_carrinho(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            titulo(ui, "Venda atual");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.carrinho.is_empty() && ui.button("Limpar").clicked() {
                    self.carrinho.clear();
                    self.desconto_txt.clear();
                    self.recebido_txt.clear();
                }
            });
        });
        ui.separator();

        let mut remover = None;
        // Fotos dos itens da venda (a coluna só aparece se algum item tem foto).
        let ctx = ui.ctx().clone();
        let com_fotos = self.carrinho.iter().any(|it| self.dados.foto(it.produto_id).is_some());
        let fotos: Vec<Option<egui::TextureHandle>> = self
            .carrinho
            .iter()
            .map(|it| self.fotos_tex.do_produto(&ctx, &self.dados, it.produto_id))
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("itens")
            // A lista de itens fica com o que sobra depois dos totais e do pagamento.
            .max_height((ui.available_height() - self.alt_rodape_caixa - 12.0).max(110.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.carrinho.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Nenhum item ainda").color(CINZA).size(16.0));
                        ui.label(
                            RichText::new("Clique nos produtos ao lado para adicionar")
                                .color(CINZA)
                                .size(13.0),
                        );
                    });
                }
                for (i, it) in self.carrinho.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if com_fotos {
                            let (quadro, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            if let Some(t) = fotos.get(i).and_then(|f| f.as_ref()) {
                                crate::fotos::desenhar_foto(ui.painter(), quadro, t, true);
                            }
                        }
                        ui.vertical(|ui| {
                            ui.set_width(if com_fotos { 126.0 } else { 165.0 });
                            ui.label(RichText::new(&it.nome).strong());
                            let linha = match it.unidade {
                                // Com a foto ao lado sobra menos largura: sem o "/kg" no fim.
                                Unidade::Kg => format!(
                                    "{} kg × {}{}",
                                    peso_txt(it.qtd),
                                    brl(it.preco_unit),
                                    if com_fotos { "" } else { "/kg" }
                                ),
                                Unidade::Un => format!(
                                    "{} × {}",
                                    qtd_txt(it.qtd, it.unidade),
                                    brl(it.preco_unit)
                                ),
                            };
                            ui.label(RichText::new(linha).color(CINZA).size(12.5));
                        });
                        let passo = if it.unidade == Unidade::Kg { 0.05 } else { 1.0 };
                        if ui.small_button(" − ").clicked() {
                            it.qtd = arred3((it.qtd - passo).max(0.0));
                            if it.qtd < 1e-6 {
                                remover = Some(i);
                            }
                        }
                        if ui.small_button(" + ").clicked() {
                            it.qtd = arred3(it.qtd + passo);
                        }
                        ui.add_space(6.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("✖").on_hover_text("Remover item").clicked() {
                                remover = Some(i);
                            }
                            ui.label(RichText::new(brl(it.subtotal())).strong());
                        });
                    });
                    ui.separator();
                }
            });
        if let Some(i) = remover {
            self.carrinho.remove(i);
        }

        let inicio_rodape = ui.cursor().top();
        let (sub, desc, total) = self.total_carrinho();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Subtotal");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(brl(sub)));
        });
        ui.horizontal(|ui| {
            ui.label("Desconto");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // R$ ou %: o botão escolhido fica escuro.
                ui.spacing_mut().item_spacing.x = 2.0;
                for (pct, rot) in [(true, "%"), (false, "R$")] {
                    let sel = self.desconto_pct == pct;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(rot).strong().color(if sel { BRANCO } else { TEXTO }),
                            )
                            .fill(if sel { MARROM } else { BOTAO })
                            .min_size(Vec2::new(34.0, 0.0)),
                        )
                        .on_hover_text(if pct {
                            "Desconto em porcentagem do subtotal"
                        } else {
                            "Desconto em reais"
                        })
                        .clicked()
                    {
                        self.desconto_pct = pct;
                    }
                }
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.desconto_txt)
                        .margin(MARGEM_CAMPO)
                        .hint_text(if self.desconto_pct { "0" } else { "0,00" })
                        .desired_width(80.0),
                );
            });
        });
        if let Some(e) = self.erro_desconto(sub, desc) {
            ui.label(RichText::new(e).color(VERMELHO).size(13.0));
        }
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(DOURADO_CLARO)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("TOTAL").size(18.0).strong().color(MARROM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(brl(total)).size(28.0).strong().color(MARROM));
                    });
                });
                if desc > 0.0 {
                    let pct = if sub > 0.0 { desc / sub * 100.0 } else { 0.0 };
                    ui.label(
                        RichText::new(format!(
                            "Desconto aplicado: {} ({}%)",
                            brl(desc),
                            num_pct(pct)
                        ))
                        .size(12.5)
                        .color(MARROM_CLARO),
                    );
                }
            });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Forma de pagamento").strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let txt = if self.dividir { "Uma forma só" } else { "Dividir em mais formas" };
                if ui
                    .add(
                        egui::Label::new(RichText::new(txt).color(AZUL).size(14.0))
                            .sense(Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Ex.: parte em dinheiro e o resto no Pix")
                    .clicked()
                {
                    self.dividir = !self.dividir;
                    self.partes_txt = Default::default();
                    if self.dividir {
                        // Começa com a forma escolhida valendo o total.
                        if let Some(i) = Pagamento::TODOS.iter().position(|f| *f == self.pagamento) {
                            self.partes_txt[i] = num_campo(total);
                        }
                    }
                }
            });
        });
        if self.dividir {
            self.pagamento_dividido(ui, total);
        } else {
            self.pagamento_simples(ui, total);
        }
        ui.add_space(8.0);
        let fin = egui::Button::new(
            RichText::new("Finalizar venda  (F2)")
                .size(18.0)
                .strong()
                .color(BRANCO),
        )
        .fill(VERDE)
        .min_size(Vec2::new(ui.available_width(), 46.0));
        if ui.add_enabled(!self.carrinho.is_empty(), fin).clicked() {
            self.finalizar_venda();
        }
        let alt = ui.cursor().top() - inicio_rodape;
        if (alt - self.alt_rodape_caixa).abs() > 1.0 {
            self.alt_rodape_caixa = alt;
            ui.ctx().request_repaint();
        }
    }

    /// Pagamento numa forma só: os cinco botões e o que cada forma pede.
    fn pagamento_simples(&mut self, ui: &mut egui::Ui, total: f64) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Pouca folga lateral: os cinco botões cabem sem empurrar a borda do painel.
            ui.spacing_mut().button_padding.x = 4.0;
            let w = ((ui.available_width() - 24.0) / 5.0).floor();
            for p in Pagamento::TODOS {
                let sel = self.pagamento == p;
                let b = egui::Button::new(
                    RichText::new(p.nome())
                        .color(if sel { BRANCO } else { TEXTO })
                        .strong(),
                )
                .fill(if sel { MARROM } else { BOTAO });
                if ui.add_sized([w, 36.0], b).clicked() {
                    self.pagamento = p;
                }
            }
        });
        ui.add_space(4.0);
        match self.pagamento {
            Pagamento::Dinheiro => {
                ui.horizontal(|ui| {
                    ui.label("Valor recebido:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.recebido_txt).margin(MARGEM_CAMPO)
                            .hint_text("0,00")
                            .desired_width(90.0),
                    );
                    if let Some(r) = ler_num(&self.recebido_txt) {
                        let troco = r - total;
                        if troco >= -0.004 {
                            ui.label(
                                RichText::new(format!("Troco: {}", brl(troco)))
                                    .strong()
                                    .color(VERDE)
                                    .size(17.0),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("Faltam {}", brl(-troco))).color(VERMELHO),
                            );
                        }
                    }
                });
            }
            Pagamento::Fiado => self.escolher_cliente_fiado(ui, total),
            _ => {
                ui.label(
                    RichText::new("Confirme o pagamento na maquininha / Pix antes de finalizar.")
                        .color(CINZA)
                        .size(12.5),
                );
            }
        }
    }

    /// Pagamento dividido: um valor para cada forma, que somados dão o total.
    fn pagamento_dividido(&mut self, ui: &mut egui::Ui, total: f64) {
        let mut restante = None;
        // Duas formas por linha, para caber no painel.
        let meia = (ui.available_width() - 10.0) / 2.0;
        for linha in Pagamento::TODOS.chunks(2).enumerate() {
            let (n, formas) = linha;
            ui.horizontal(|ui| {
                for (k, f) in formas.iter().enumerate() {
                    let i = n * 2 + k;
                    ui.allocate_ui_with_layout(
                        Vec2::new(meia, 32.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.spacing_mut().button_padding.x = 6.0;
                            // Nome da forma alinhado à esquerda, sempre da mesma largura.
                            let (r, _) = ui.allocate_exact_size(Vec2::new(58.0, 28.0), Sense::hover());
                            ui.painter().text(
                                r.left_center(),
                                Align2::LEFT_CENTER,
                                f.nome(),
                                FontId::proportional(15.0),
                                TEXTO,
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.partes_txt[i])
                                    .margin(MARGEM_CAMPO)
                                    .hint_text("0,00")
                                    .desired_width((meia - 58.0 - 50.0 - 8.0 - 16.0).clamp(44.0, 80.0)),
                            );
                            if ui
                                .small_button("resto")
                                .on_hover_text("Preencher com o que falta para o total")
                                .clicked()
                            {
                                restante = Some(i);
                            }
                        },
                    );
                }
            });
        }
        if let Some(i) = restante {
            let falta = arred(total - self.soma_partes_sem(i)).max(0.0);
            self.partes_txt[i] = num_campo(falta);
        }
        let soma = self.soma_partes_sem(usize::MAX);
        let dif = arred(total - soma);
        let (txt, cor_txt) = if dif.abs() <= 0.004 {
            (format!("Soma {}: confere com o total.", brl(soma)), VERDE)
        } else if dif > 0.0 {
            (format!("Soma {}: falta {}.", brl(soma), brl(dif)), VERMELHO)
        } else {
            (format!("Soma {}: passou {}.", brl(soma), brl(-dif)), VERMELHO)
        };
        ui.label(RichText::new(txt).color(cor_txt).strong().size(14.0));
        let em = |f: Pagamento| {
            Pagamento::TODOS
                .iter()
                .position(|x| *x == f)
                .and_then(|i| ler_num(&self.partes_txt[i]))
                .unwrap_or(0.0)
        };
        let (dinheiro, fiado) = (em(Pagamento::Dinheiro), em(Pagamento::Fiado));
        if dinheiro > 0.004 {
            ui.horizontal(|ui| {
                ui.label("Recebido em dinheiro:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.recebido_txt)
                        .margin(MARGEM_CAMPO)
                        .hint_text("0,00")
                        .desired_width(90.0),
                );
                if let Some(r) = ler_num(&self.recebido_txt) {
                    let troco = r - dinheiro;
                    if troco >= -0.004 {
                        ui.label(
                            RichText::new(format!("Troco: {}", brl(troco)))
                                .strong()
                                .color(VERDE)
                                .size(17.0),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("Faltam {}", brl(-troco))).color(VERMELHO),
                        );
                    }
                }
            });
        }
        if fiado > 0.004 {
            self.escolher_cliente_fiado(ui, fiado);
        }
    }
}

/// Desenha um cartão de produto clicável. Retorna true se foi clicado.
fn cartao_produto(
    ui: &mut egui::Ui,
    p: &Produto,
    tam: Vec2,
    base: Color32,
    foto: Option<&egui::TextureHandle>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(tam, Sense::click());
    let fundo = if resp.is_pointer_button_down_on() {
        DOURADO
    } else if resp.hovered() {
        Color32::from_rgb(
            base.r().saturating_sub(14),
            base.g().saturating_sub(14),
            base.b().saturating_sub(14),
        )
    } else {
        base
    };
    let pint = ui.painter();
    pint.rect_filled(rect, CornerRadius::same(10), fundo);
    pint.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, BORDA),
        StrokeKind::Inside,
    );
    // A foto fica no canto de cima, à direita; o nome ocupa o resto da largura.
    let lado_foto = 68.0;
    let mut largura_nome = tam.x - 20.0;
    if let Some(t) = foto {
        let quadro = egui::Rect::from_min_size(
            rect.right_top() + Vec2::new(-lado_foto - 7.0, 7.0),
            Vec2::splat(lado_foto),
        );
        crate::fotos::desenhar_foto(pint, quadro, t, true);
        largura_nome -= lado_foto + 6.0;
    }
    // Nomes compridos são cortados com "…" para não cobrir o preço.
    let mut nome = egui::text::LayoutJob::simple(
        p.nome.clone(),
        FontId::proportional(15.0),
        TEXTO,
        largura_nome,
    );
    nome.wrap.max_rows = (((tam.y - 36.0) / 19.0).floor() as usize).max(1);
    nome.wrap.overflow_character = Some('…');
    let galley = pint.layout_job(nome);
    pint.galley(rect.left_top() + Vec2::new(10.0, 8.0), galley, TEXTO);
    pint.text(
        rect.left_bottom() + Vec2::new(10.0, -8.0),
        Align2::LEFT_BOTTOM,
        format!("{}/{}", brl(p.preco), p.unidade.sigla()),
        FontId::proportional(16.0),
        MARROM,
    );
    if p.controla_estoque {
        let cor = if p.estoque_baixo() { VERMELHO } else { CINZA };
        pint.text(
            rect.right_bottom() + Vec2::new(-8.0, -9.0),
            Align2::RIGHT_BOTTOM,
            format!("{} {}", qtd_txt(p.estoque, p.unidade), p.unidade.sigla()),
            FontId::proportional(12.0),
            cor,
        );
    }
    let dica = if p.unidade == Unidade::Kg {
        "Clique para pesar e adicionar"
    } else {
        "Clique para adicionar à venda"
    };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            // Passando o mouse: a foto inteira, maior.
            if let Some(t) = foto {
                let tam = t.size_vec2();
                let k = (220.0 / tam.x.max(tam.y)).min(1.0);
                ui.image(egui::load::SizedTexture::new(t.id(), tam * k));
                ui.label(RichText::new(&p.nome).strong());
            }
            ui.label(dica);
        })
        .clicked()
}
