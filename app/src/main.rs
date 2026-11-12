#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod banco;
mod caixa;
mod calendario;
mod categorias;
mod encomendas;
mod fotos;
mod icone_desenho;
mod agenda;
mod auditoria;
mod modelo;
mod nfe;
mod perdas;
mod relatorio;
mod telas;
mod usuarios;

use chrono::{Datelike, Duration, NaiveDate, Timelike};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke,
    Vec2,
};
use modelo::*;
use std::path::PathBuf;
use std::sync::Arc;

// ---------- Cores ----------
pub const CREME: Color32 = Color32::from_rgb(250, 245, 236);
pub const BRANCO: Color32 = Color32::from_rgb(255, 255, 255);
pub const MARROM: Color32 = Color32::from_rgb(105, 62, 30);
pub const MARROM_CLARO: Color32 = Color32::from_rgb(150, 105, 70);
pub const DOURADO: Color32 = Color32::from_rgb(232, 168, 60);
pub const DOURADO_CLARO: Color32 = Color32::from_rgb(252, 230, 190);
pub const BORDA: Color32 = Color32::from_rgb(230, 218, 200);
pub const TEXTO: Color32 = Color32::from_rgb(55, 40, 30);
pub const CINZA: Color32 = Color32::from_rgb(130, 118, 108);
pub const VERDE: Color32 = Color32::from_rgb(46, 140, 87);
pub const VERMELHO: Color32 = Color32::from_rgb(190, 58, 45);
pub const AZUL: Color32 = Color32::from_rgb(52, 110, 170);
pub const BOTAO: Color32 = Color32::from_rgb(240, 230, 214);
pub const VERDE_WHATS: Color32 = Color32::from_rgb(28, 140, 84);

/// Folga interna dos campos de texto (o padrão do egui deixa o texto colado na borda).
pub const MARGEM_CAMPO: Margin = Margin::symmetric(8, 5);

pub fn cor(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn dia_semana(d: NaiveDate) -> &'static str {
    [
        "segunda-feira",
        "terça-feira",
        "quarta-feira",
        "quinta-feira",
        "sexta-feira",
        "sábado",
        "domingo",
    ][d.weekday().num_days_from_monday() as usize]
}

pub fn data_br(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Aba {
    Caixa,
    Produtos,
    Encomendas,
    Fiado,
    Relatorio,
    Ajustes,
    Auditoria,
}

#[derive(Default)]
pub struct FormProduto {
    pub nome: String,
    pub categoria: String,
    pub kg: bool,
    pub preco: String,
    pub custo: String,
    pub codigo: String,
    pub controla: bool,
    pub estoque: String,
    pub minimo: String,
    /// Foto no formulário (só vai para o produto ao salvar).
    pub foto: Option<Arc<Vec<u8>>>,
    /// A foto do formulário é diferente da que está gravada.
    pub foto_mudou: bool,
}

impl FormProduto {
    pub fn novo(categoria: String) -> Self {
        FormProduto {
            categoria,
            controla: true,
            ..Default::default()
        }
    }
}

/// Um item da encomenda enquanto é digitado (quantidade e preço ainda como texto).
#[derive(Default, Clone)]
pub struct FormItemEnc {
    pub produto_id: Option<u32>,
    pub nome: String,
    pub unidade: Unidade,
    pub qtd: String,
    pub preco: String,
}

#[derive(Default)]
pub struct FormEncomenda {
    pub cliente: String,
    pub telefone: String,
    /// Observações.
    pub descricao: String,
    pub data: String,
    pub hora: String,
    pub endereco: String,
    pub itens: Vec<FormItemEnc>,
    pub taxa: String,
    pub sinal: String,
    pub forma_sinal: Pagamento,
    // Para acrescentar itens
    pub busca: String,
    pub manual_nome: String,
    pub manual_qtd: String,
    pub manual_preco: String,
    pub focar_manual: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FiltroEnc {
    Abertas,
    Hoje,
    Todas,
    Agenda,
}

pub struct App {
    pub dados: Dados,
    pub demo: bool,
    /// Quando não dá para gravar com segurança (dados ilegíveis ou outra janela aberta).
    pub somente_leitura: bool,
    /// Recado importante mostrado numa faixa no alto da tela.
    pub alerta: Option<String>,
    _trava: Option<std::fs::File>,
    pub aba: Aba,
    pub aviso: Option<(String, bool, f64)>,
    /// Ação de apagar/cancelar esperando o segundo clique.
    pub confirmando: Option<String>,

    // Caixa
    pub busca: String,
    pub focar_busca: bool,
    pub cat_filtro: Option<String>,
    pub qtd_txt: String,
    pub carrinho: Vec<ItemVenda>,
    pub desconto_txt: String,
    pub pagamento: Pagamento,
    pub recebido_txt: String,
    /// Desconto digitado em porcentagem (senão, em R$).
    pub desconto_pct: bool,
    /// Pagamento dividido em mais de uma forma.
    pub dividir: bool,
    /// Altura da parte de baixo do carrinho (totais e pagamento), medida no quadro anterior.
    pub alt_rodape_caixa: f32,
    /// Valor de cada forma no pagamento dividido (na ordem de Pagamento::TODOS).
    pub partes_txt: [String; 5],
    pub cliente_fiado: Option<u32>,
    pub pesar: Option<u32>,
    pub peso_entrada: String,
    pub peso_foco: bool,

    // Produtos
    pub prod_sel: Option<u32>,
    pub form_prod: FormProduto,
    pub entrada_txt: String,
    pub busca_prod: String,
    pub so_baixo: bool,
    /// Filtro de categoria na tela de produtos (None = todas).
    pub cat_prod: Option<String>,

    // Categorias (Ajustes)
    pub cat_nova: String,
    pub cat_nova_cor: [u8; 3],
    /// Renomeando: (nome atual, texto digitado).
    pub cat_renomear: Option<(String, String)>,
    /// Categoria com a paleta de cores aberta.
    pub cat_cor_aberta: Option<String>,
    /// Desconto máximo do caixa sendo digitado em Ajustes.
    pub desc_max_txt: Option<String>,
    /// Põe o cursor no nome do produto (depois de bipar um código novo).
    pub focar_nome_prod: bool,
    /// Código bipado no caixa que não está cadastrado (oferece cadastrar).
    pub cod_desconhecido: Option<String>,
    /// Nota fiscal (XML) aberta para importar.
    /// Fotos dos produtos já abertas para desenhar.
    pub fotos_tex: fotos::CacheFotos,
    pub importacao: Option<nfe::Importacao>,
    /// Busca do nome de um código no Open Food Facts em andamento.
    pub consulta: Option<nfe::Consulta>,

    // Encomendas
    pub form_enc: FormEncomenda,
    pub filtro_enc: FiltroEnc,
    pub enc_editando: Option<u32>,
    /// Encomenda recém-anotada (oferece gerar o PDF).
    pub enc_recente: Option<u32>,
    /// Último PDF de encomenda salvo.
    pub enc_pdf: Option<PathBuf>,
    /// Agenda: mostra o mês inteiro (senão, a semana).
    pub agenda_mes: bool,
    /// Agenda: dia escolhido (a semana/mês mostrados são os dele).
    pub agenda_dia: NaiveDate,

    // Perdas e sobras
    pub perdas_aberta: bool,
    pub perdas_qtd: std::collections::HashMap<u32, String>,
    pub perdas_motivo: MotivoPerda,
    pub perdas_busca: String,

    // Fiado
    pub cli_sel: Option<u32>,
    pub novo_cli_nome: String,
    pub novo_cli_tel: String,
    pub receber_txt: String,
    pub forma_receber: Pagamento,
    pub busca_cli: String,
    /// Mostra só os clientes com conta atrasada.
    pub so_atrasados: bool,
    /// Limite de crédito sendo digitado: (cliente, texto).
    pub limite_edit: Option<(u32, String)>,

    // Relatório / caixa
    pub dia: NaiveDate,
    pub mov_tipo: TipoMov,
    pub mov_valor: String,
    pub mov_obs: String,
    pub contado_txt: String,
    pub rel_modo: relatorio::ModoRel,
    pub rel_de: NaiveDate,
    pub rel_ate: NaiveDate,
    pub ultimo_export: Option<PathBuf>,
    pub abrir_cal: bool,
    /// Lista de produtos do relatório ordenada pelo lucro (senão, pelo faturamento).
    pub rel_por_lucro: bool,
    /// Só para capturas de tela: rola o relatório até esta altura.
    pub rolar: Option<f32>,

    // Usuários
    /// Quem entrou (None = mostra a tela de entrada).
    pub usuario: Option<u32>,
    pub login: usuarios::FormLogin,
    pub form_usuario: usuarios::FormUsuario,
    /// Código de recuperação recém-gerado em Ajustes (mostrado até "Já anotei").
    pub codigo_mostrar: Option<String>,
    pub zerar_tudo: bool,
    pub zerar_senha: String,
    pub zerar_texto: String,
    /// Nome, telefone e endereço da padaria como estão gravados (para a auditoria).
    pub padaria_salva: Option<(String, String, String)>,
    // Restaurar uma cópia
    pub copias_lista: Option<Vec<banco::CopiaInfo>>,
    pub copia_escolhida: Option<std::path::PathBuf>,
    pub restaurar_senha: String,
    // Auditoria (filtros)
    pub aud_de: NaiveDate,
    pub aud_ate: NaiveDate,
    pub aud_usuario: Option<u32>,
    pub aud_acao: Option<String>,
    pub aud_busca: String,

    // Captura de tela
    shot: Option<PathBuf>,
    frames: u32,
    shot_pedido: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>) -> Self {
        aplicar_tema(&cc.egui_ctx);
        let demo = shot.is_some();
        let mut alerta: Option<String> = None;
        let mut somente_leitura = false;
        let mut trava = None;
        let dados = if demo {
            telas::dados_demo()
        } else {
            match travar_uso() {
                Trava::JaAberto => {
                    somente_leitura = true;
                    alerta = Some(
                        "O DultPães já está aberto em outra janela. Esta janela só mostra os \
                         dados e não grava nada: use a outra janela."
                            .into(),
                    );
                }
                Trava::Ok(t) => trava = t,
            }
            let carga = Dados::carregar();
            somente_leitura |= carga.somente_leitura;
            if let Some(a) = carga.aviso {
                alerta = Some(match alerta {
                    Some(x) => format!("{x}\n{a}"),
                    None => a,
                });
            }
            carga.dados
        };
        let primeira_cat = dados.primeira_categoria();
        let mut app = App {
            dados,
            demo,
            somente_leitura,
            alerta,
            _trava: trava,
            aba: Aba::Caixa,
            aviso: None,
            confirmando: None,
            busca: String::new(),
            focar_busca: false,
            cat_filtro: None,
            qtd_txt: "1".into(),
            carrinho: vec![],
            desconto_txt: String::new(),
            pagamento: Pagamento::Dinheiro,
            recebido_txt: String::new(),
            desconto_pct: false,
            dividir: false,
            alt_rodape_caixa: 340.0,
            partes_txt: Default::default(),
            cliente_fiado: None,
            pesar: None,
            peso_entrada: String::new(),
            peso_foco: false,
            prod_sel: None,
            form_prod: FormProduto::novo(primeira_cat),
            entrada_txt: String::new(),
            busca_prod: String::new(),
            so_baixo: false,
            cat_prod: None,
            cat_nova: String::new(),
            cat_nova_cor: PALETA_CATEGORIAS[6],
            cat_renomear: None,
            cat_cor_aberta: None,
            desc_max_txt: None,
            focar_nome_prod: false,
            cod_desconhecido: None,
            fotos_tex: Default::default(),
            importacao: None,
            consulta: None,
            form_enc: FormEncomenda::nova(),
            filtro_enc: FiltroEnc::Abertas,
            enc_editando: None,
            enc_recente: None,
            enc_pdf: None,
            agenda_mes: false,
            agenda_dia: hoje(),
            perdas_aberta: false,
            perdas_qtd: Default::default(),
            perdas_motivo: MotivoPerda::Sobra,
            perdas_busca: String::new(),
            cli_sel: None,
            novo_cli_nome: String::new(),
            novo_cli_tel: String::new(),
            receber_txt: String::new(),
            forma_receber: Pagamento::Dinheiro,
            busca_cli: String::new(),
            so_atrasados: false,
            limite_edit: None,
            dia: hoje(),
            mov_tipo: TipoMov::Abertura,
            mov_valor: String::new(),
            mov_obs: String::new(),
            contado_txt: String::new(),
            rel_modo: relatorio::ModoRel::Dia,
            rel_de: hoje() - Duration::days(6),
            rel_ate: hoje(),
            ultimo_export: None,
            abrir_cal: false,
            rel_por_lucro: false,
            rolar: None,
            usuario: None,
            login: Default::default(),
            form_usuario: Default::default(),
            codigo_mostrar: None,
            zerar_tudo: false,
            zerar_senha: String::new(),
            zerar_texto: String::new(),
            padaria_salva: None,
            copias_lista: None,
            copia_escolhida: None,
            restaurar_senha: String::new(),
            aud_de: hoje() - Duration::days(6),
            aud_ate: hoje(),
            aud_usuario: None,
            aud_acao: None,
            aud_busca: String::new(),
            shot,
            frames: 0,
            shot_pedido: false,
        };
        if demo {
            // Uma venda em andamento para a captura mostrar o caixa em uso.
            for (nome, q) in [
                ("Pão francês", 0.450),
                ("Café com leite", 2.0),
                ("Coxinha", 1.0),
                ("Sonho de creme", 2.0),
            ] {
                if let Some(p) = app.dados.produtos.iter().find(|p| p.nome == nome).cloned() {
                    app.carrinho.push(ItemVenda {
                        produto_id: p.id,
                        nome: p.nome.clone(),
                        unidade: p.unidade,
                        qtd: q,
                        preco_unit: p.preco,
                        custo_unit: None,
                    });
                }
            }
            app.recebido_txt = "50,00".into();
            // Na demonstração já entra como administrador.
            app.usuario = app.dados.usuarios.iter().find(|u| u.admin).map(|u| u.id);
        }
        if !app.dados.tem_admin() {
            app.login.modo = usuarios::ModoLogin::CriarAdmin;
            app.login.login = "admin".into();
        }
        app.login.focar = true;
        app.padaria_salva = Some((
            app.dados.nome_padaria.clone(),
            app.dados.telefone_padaria.clone(),
            app.dados.endereco_padaria.clone(),
        ));
        if demo {
        } else if !app.somente_leitura && !Dados::pasta().join(banco::ARQUIVO).exists() {
            app.salvar();
        }
        app
    }

    pub fn salvar(&mut self) {
        if self.demo {
            return;
        }
        if self.somente_leitura {
            self.avisar(
                "Esta janela não grava alterações (veja o aviso no alto da tela).",
                false,
            );
            return;
        }
        if let Err(e) = self.dados.salvar() {
            self.avisar(format!("Não foi possível salvar: {e}"), false);
        }
    }

    pub fn avisar(&mut self, msg: impl Into<String>, ok: bool) {
        self.aviso = Some((msg.into(), ok, f64::NAN));
    }

    pub fn baixo_estoque(&self) -> usize {
        self.dados.produtos.iter().filter(|p| p.estoque_baixo()).count()
    }

    pub fn encomendas_hoje(&self) -> usize {
        let h = hoje();
        self.dados
            .encomendas
            .iter()
            .filter(|e| e.entrega == h && e.status.aberta())
            .count()
    }
}

impl FormEncomenda {
    pub fn nova() -> Self {
        FormEncomenda {
            data: data_br(hoje() + Duration::days(1)),
            hora: "09:00".into(),
            manual_qtd: "1".into(),
            ..Default::default()
        }
    }

    /// Itens como ficarão guardados; erro com a explicação quando algo não foi entendido.
    pub fn itens_lidos(&self) -> Result<Vec<ItemEncomenda>, String> {
        self.itens
            .iter()
            .map(|f| {
                let nome = f.nome.trim().to_string();
                if nome.is_empty() {
                    return Err("Há um item sem nome. Escreva o nome ou tire o item.".to_string());
                }
                let qtd = match f.unidade {
                    Unidade::Kg => ler_peso(&f.qtd),
                    Unidade::Un => ler_num(&f.qtd).filter(|q| *q > 0.0),
                }
                .ok_or_else(|| format!("Quantidade inválida em \"{nome}\"."))?;
                let preco = if f.preco.trim().is_empty() {
                    0.0
                } else {
                    ler_num(&f.preco)
                        .filter(|p| *p >= 0.0)
                        .ok_or_else(|| format!("Preço inválido em \"{nome}\"."))?
                };
                Ok(ItemEncomenda {
                    produto_id: f.produto_id,
                    nome,
                    unidade: f.unidade,
                    qtd: if f.unidade == Unidade::Kg { arred3(qtd) } else { qtd },
                    preco_unit: arred(preco),
                })
            })
            .collect()
    }

    /// Soma dos itens que já dá para entender (para mostrar enquanto se digita).
    pub fn soma_parcial(&self) -> f64 {
        arred(
            self.itens
                .iter()
                .filter_map(|f| {
                    let q = match f.unidade {
                        Unidade::Kg => ler_peso(&f.qtd),
                        Unidade::Un => ler_num(&f.qtd),
                    }?;
                    Some(q * ler_num(&f.preco).unwrap_or(0.0))
                })
                .sum(),
        )
    }

    pub fn taxa_lida(&self) -> f64 {
        arred(ler_num(&self.taxa).unwrap_or(0.0).max(0.0))
    }

    /// Acrescenta um produto do cadastro (se já estiver na lista, soma 1 unidade).
    pub fn acrescentar_produto(&mut self, p: &Produto) {
        if let Some(it) = self.itens.iter_mut().find(|i| i.produto_id == Some(p.id)) {
            if p.unidade == Unidade::Un {
                let q = ler_num(&it.qtd).unwrap_or(0.0) + 1.0;
                it.qtd = qtd_txt(q, Unidade::Un);
            }
            return;
        }
        self.itens.push(FormItemEnc {
            produto_id: Some(p.id),
            nome: p.nome.clone(),
            unidade: p.unidade,
            qtd: "1".into(),
            preco: num_campo(p.preco),
        });
    }
}

impl FormItemEnc {
    pub fn de(i: &ItemEncomenda) -> Self {
        FormItemEnc {
            produto_id: i.produto_id,
            nome: i.nome.clone(),
            unidade: i.unidade,
            qtd: qtd_txt(i.qtd, i.unidade),
            preco: num_campo(i.preco_unit),
        }
    }
}

fn aplicar_tema(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = CREME;
    v.window_fill = BRANCO;
    v.extreme_bg_color = Color32::from_rgb(254, 252, 247);
    v.faint_bg_color = Color32::from_rgb(246, 239, 228);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, MARROM);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, MARROM);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, MARROM);
    v.selection.bg_fill = DOURADO;
    v.selection.stroke = Stroke::new(1.5_f32, MARROM);
    // Seleção de texto num tom mais claro (o dourado forte escondia as letras).
    v.selection.bg_fill = Color32::from_rgb(245, 200, 120);
    v.hyperlink_color = AZUL;
    let r = CornerRadius::same(6);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDA);
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.bg_fill = BOTAO;
    v.widgets.inactive.weak_bg_fill = BOTAO;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(200, 182, 158));
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.bg_fill = DOURADO_CLARO;
    v.widgets.hovered.weak_bg_fill = DOURADO_CLARO;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, DOURADO);
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.expansion = 0.0;
    v.widgets.active.corner_radius = r;
    v.widgets.active.bg_fill = DOURADO;
    v.widgets.active.weak_bg_fill = DOURADO;
    v.widgets.open.corner_radius = r;
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.set_visuals_of(egui::Theme::Light, v);

    ctx.style_mut_of(egui::Theme::Light, |s| {
        s.spacing.item_spacing = Vec2::new(8.0, 7.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.combo_height = 320.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = false;
        // Barra de rolagem em tom claro (a cor do texto deixava uma faixa escura).
        s.spacing.scroll.foreground_color = false;
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(15.0));
        s.text_styles.insert(Button, FontId::proportional(15.0));
        s.text_styles.insert(Small, FontId::proportional(12.5));
        s.text_styles.insert(Heading, FontId::proportional(22.0));
        s.text_styles.insert(Monospace, FontId::monospace(14.0));
    });
}

pub fn cartao<R>(ui: &mut egui::Ui, conteudo: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(BRANCO)
        .stroke(Stroke::new(1.0_f32, BORDA))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, conteudo)
        .inner
}

pub fn painel_lateral() -> egui::Frame {
    egui::Frame::new()
        .fill(BRANCO)
        .stroke(Stroke::new(1.0_f32, BORDA))
        .inner_margin(Margin::same(16))
}

pub fn painel_central() -> egui::Frame {
    egui::Frame::new().fill(CREME).inner_margin(Margin::same(16))
}

pub fn titulo(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(20.0).strong().color(MARROM));
}

pub fn botao_cor(texto: &str, cor: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(texto.to_string()).color(BRANCO).strong()).fill(cor)
}

/// Botão para ações que apagam ou desfazem algo: o primeiro clique pergunta, o segundo faz.
/// Devolve true quando a ação foi confirmada.
pub fn botao_confirmar(
    ui: &mut egui::Ui,
    confirmando: &mut Option<String>,
    chave: String,
    texto: &str,
    pergunta: &str,
    pequeno: bool,
) -> bool {
    if confirmando.as_deref() == Some(chave.as_str()) {
        let mut feito = false;
        let mut sim = botao_cor(pergunta, VERMELHO);
        let mut nao = egui::Button::new("Não");
        if pequeno {
            sim = sim.small();
            nao = nao.small();
        }
        if ui.add(sim).clicked() {
            *confirmando = None;
            feito = true;
        }
        if ui.add(nao).clicked() {
            *confirmando = None;
        }
        feito
    } else {
        let mut b = egui::Button::new(texto);
        if pequeno {
            b = b.small();
        }
        if ui.add(b).clicked() {
            *confirmando = Some(chave);
        }
        false
    }
}

/// Botões lado a lado para escolher a forma de pagamento (sem "Fiado").
pub fn escolher_forma(ui: &mut egui::Ui, forma: &mut Pagamento) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for f in Pagamento::RECEBER {
            let sel = *forma == f;
            let b = egui::Button::new(
                RichText::new(f.nome())
                    .color(if sel { BRANCO } else { TEXTO })
                    .size(13.5),
            )
            .fill(if sel { MARROM } else { BOTAO });
            if ui.add(b).clicked() {
                *forma = f;
            }
        }
    });
}

/// Selo arredondado e clicável (avisos da barra superior).
pub fn selo(ui: &mut egui::Ui, texto: &str, cor_texto: Color32, fundo: Color32) -> egui::Response {
    // Desenhado à mão: um Frame aqui esticaria até a altura toda da barra.
    let galley = ui.painter().layout_no_wrap(
        texto.to_string(),
        FontId::proportional(14.5),
        cor_texto,
    );
    let tam = galley.size() + Vec2::new(26.0, 10.0);
    let (rect, resp) = ui.allocate_exact_size(tam, Sense::click());
    let fundo = if resp.hovered() { fundo.lerp_to_gamma(Color32::BLACK, 0.12) } else { fundo };
    ui.painter().rect_filled(rect, CornerRadius::same((tam.y / 2.0) as u8), fundo);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, cor_texto);
    resp
}

/// Etiqueta pequena e arredondada (ex.: "Atrasado").
pub fn selo_pequeno(ui: &mut egui::Ui, texto: &str, cor_texto: Color32, fundo: Color32) {
    let galley =
        ui.painter().layout_no_wrap(texto.to_string(), FontId::proportional(12.5), cor_texto);
    let tam = galley.size() + Vec2::new(14.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(tam, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((tam.y / 2.0) as u8), fundo);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, cor_texto);
}

pub fn indicador(ui: &mut egui::Ui, rotulo: &str, valor: String, cor: Color32) {
    indicador_comp(ui, rotulo, valor, cor, None);
}

/// Indicador com uma linha de comparação embaixo (ex.: "+12% vs semana passada").
pub fn indicador_comp(
    ui: &mut egui::Ui,
    rotulo: &str,
    valor: String,
    cor: Color32,
    comp: Option<(String, Color32)>,
) {
    egui::Frame::new()
        .fill(BRANCO)
        .stroke(Stroke::new(1.0_f32, BORDA))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            // Ocupa a largura toda da coluna (os indicadores ficam do mesmo tamanho).
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(RichText::new(rotulo).color(CINZA).size(13.0)).truncate(),
                );
                ui.add(
                    egui::Label::new(RichText::new(valor).color(cor).size(23.0).strong())
                        .truncate(),
                );
                if let Some((t, c)) = comp {
                    ui.add(egui::Label::new(RichText::new(t).color(c).size(12.5)).truncate());
                }
            });
        });
}

impl eframe::App for App {
    /// No modo captura, ignora o mouse real (evita balões de dica na foto).
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if self.shot.is_some() {
            raw_input.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::PointerMoved(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseMoved(_)
                        | egui::Event::MouseWheel { .. }
                )
            });
            raw_input.events.push(egui::Event::PointerGone);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // ---- modo captura de tela ----
        if let Some(caminho) = self.shot.clone() {
            self.frames += 1;
            ctx.request_repaint();
            if self.frames >= 120 && !self.shot_pedido {
                self.shot_pedido = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let imagem = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = imagem {
                salvar_png(&img, &caminho);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.frames > 600 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
            // Ao abrir, ocupa a tela toda. O pedido na criação da janela às vezes é
            // desfeito pelo tamanho inicial; repetir nos primeiros quadros garante.
            if self.frames < 4 {
                self.frames += 1;
                // Desfaz e refaz a maximização já com a escala da tela aplicada.
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.frames != 2));
                ctx.request_repaint();
            }
            // F11: tela cheia de verdade (sem barra de título e sem barra de tarefas).
            if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                let cheia = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!cheia));
            }
        }

        // Ninguém entrou ainda (ou o usuário saiu / foi removido): tela de entrada.
        if self
            .usuario
            .and_then(|id| self.dados.usuario(id))
            .is_none_or(|u| !u.ativo)
        {
            self.usuario = None;
            self.barra_alerta(ctx);
            self.tela_login(ctx);
            self.mostrar_aviso(ctx);
            return;
        }
        if matches!(self.aba, Aba::Ajustes | Aba::Auditoria) && !self.eh_admin() {
            self.aba = Aba::Caixa;
        }

        // F2 finaliza a venda
        if self.aba == Aba::Caixa
            && self.pesar.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::F2))
        {
            self.finalizar_venda();
        }

        self.barra_topo(ctx);
        self.barra_alerta(ctx);
        self.navegacao(ctx);
        match self.aba {
            Aba::Caixa => self.tela_caixa(ctx),
            Aba::Produtos => self.tela_produtos(ctx),
            Aba::Encomendas => self.tela_encomendas(ctx),
            Aba::Fiado => self.tela_fiado(ctx),
            Aba::Relatorio => self.tela_relatorio(ctx),
            Aba::Ajustes => self.tela_ajustes(ctx),
            Aba::Auditoria => self.tela_auditoria(ctx),
        }
        if self.perdas_aberta {
            self.janela_perdas(ctx);
        }
        if self.importacao.is_some() {
            self.janela_importacao(ctx);
        }
        self.conferir_consulta(ctx);
        self.mostrar_aviso(ctx);
    }
}

fn salvar_png(img: &Arc<egui::ColorImage>, caminho: &PathBuf) {
    let [w, h] = img.size;
    let mut bytes = Vec::with_capacity(w * h * 4);
    for c in &img.pixels {
        bytes.extend_from_slice(&c.to_srgba_unmultiplied());
    }
    if let Some(pasta) = caminho.parent() {
        if !pasta.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(pasta);
        }
    }
    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
        if let Err(e) = buf.save(caminho) {
            eprintln!("Erro ao salvar captura: {e}");
        }
    }
}

// ======================================================================
// Barra superior e navegação
// ======================================================================
impl App {
    fn barra_topo(&mut self, ctx: &egui::Context) {
        let mut ir_produtos = false;
        let mut ir_encomendas = false;
        let mut sair = false;
        egui::TopBottomPanel::top("topo")
            .exact_height(58.0)
            .frame(
                egui::Frame::new()
                    .fill(MARROM)
                    .inner_margin(Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    // "logo" simples desenhado: um pão estilizado
                    let (r, _) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::hover());
                    desenhar_pao(ui.painter(), r);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(&self.dados.nome_padaria)
                                .size(21.0)
                                .strong()
                                .color(BRANCO),
                        );
                        ui.label(
                            RichText::new("Caixa • Estoque • Encomendas • Fiado")
                                .size(12.0)
                                .color(DOURADO_CLARO),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let agora = agora();
                        ui.label(
                            RichText::new(format!("{:02}:{:02}", agora.hour(), agora.minute()))
                                .size(22.0)
                                .strong()
                                .color(BRANCO),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}, {}",
                                dia_semana(agora.date()),
                                data_br(agora.date())
                            ))
                            .size(14.0)
                            .color(DOURADO_CLARO),
                        );
                        ui.add_space(16.0);
                        // Quem está usando, e o botão para sair (trocar de usuário).
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Sair").color(BRANCO).size(14.0))
                                    .fill(MARROM_CLARO)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(180, 135, 95))),
                            )
                            .on_hover_text("Sair e voltar à tela de entrada (trocar de usuário)")
                            .clicked()
                        {
                            sair = true;
                        }
                        if let Some(u) = self.usuario.and_then(|id| self.dados.usuario(id)) {
                            ui.label(
                                RichText::new(if u.admin {
                                    format!("{} (admin)", u.nome)
                                } else {
                                    u.nome.clone()
                                })
                                .size(14.0)
                                .color(BRANCO),
                            );
                        }
                        ui.add_space(16.0);
                        let n = self.encomendas_hoje();
                        if n > 0 {
                            let r = selo(
                                ui,
                                &if n == 1 {
                                    "1 encomenda para hoje".to_string()
                                } else {
                                    format!("{n} encomendas para hoje")
                                },
                                MARROM,
                                DOURADO,
                            );
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Ver as encomendas de hoje")
                                .clicked()
                            {
                                ir_encomendas = true;
                            }
                        }
                        let b = self.baixo_estoque();
                        if b > 0 {
                            if n > 0 {
                                ui.add_space(8.0);
                            }
                            let r = selo(
                                ui,
                                &if b == 1 {
                                    "1 produto com estoque baixo".to_string()
                                } else {
                                    format!("{b} produtos com estoque baixo")
                                },
                                BRANCO,
                                VERMELHO,
                            );
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Ver o que precisa repor")
                                .clicked()
                            {
                                ir_produtos = true;
                            }
                        }
                    });
                });
            });
        if ir_produtos {
            self.aba = Aba::Produtos;
            self.so_baixo = true;
            self.confirmando = None;
        }
        if ir_encomendas {
            self.aba = Aba::Encomendas;
            self.filtro_enc = FiltroEnc::Hoje;
            self.confirmando = None;
        }
        if sair {
            self.sair();
        }
    }

    /// Faixa com recados importantes (dados recuperados, programa aberto duas vezes...).
    fn barra_alerta(&mut self, ctx: &egui::Context) {
        let Some(msg) = self.alerta.clone() else {
            return;
        };
        let mut fechar = false;
        let fixo = self.somente_leitura;
        egui::TopBottomPanel::top("alerta")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(253, 228, 222))
                    .stroke(Stroke::new(1.0_f32, VERMELHO))
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Atenção:").strong().color(VERMELHO).size(16.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !fixo && ui.button("Entendi").clicked() {
                            fechar = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(msg).color(TEXTO)).wrap());
                        });
                    });
                });
            });
        if fechar {
            self.alerta = None;
        }
    }

    fn navegacao(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(LARGURA_NAV)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(243, 233, 218))
                    .inner_margin(Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                let itens = [
                    (Aba::Caixa, "Caixa", "Vendas no balcão"),
                    (Aba::Produtos, "Produtos", "Preços e estoque"),
                    (Aba::Encomendas, "Encomendas", "Bolos e pedidos"),
                    (Aba::Fiado, "Fiado", "Contas de clientes"),
                    (Aba::Relatorio, "Relatório", "Vendas, caixa, PDF e Excel"),
                    (Aba::Ajustes, "Ajustes", "Usuários, cópias, zerar"),
                    (Aba::Auditoria, "Auditoria", "Quem fez o quê, e quando"),
                ];
                let admin = self.eh_admin();
                // Ajustes é só do administrador.
                for (aba, nome, sub) in itens.into_iter().filter(|x| admin || !matches!(x.0, Aba::Ajustes | Aba::Auditoria)) {
                    let sel = self.aba == aba;
                    let (rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::click());
                    let fundo = if sel {
                        DOURADO
                    } else if resp.hovered() {
                        DOURADO_CLARO
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(8), fundo);
                    if sel {
                        let barra = egui::Rect::from_min_size(
                            rect.left_top() + Vec2::new(0.0, 10.0),
                            Vec2::new(4.0, rect.height() - 20.0),
                        );
                        ui.painter().rect_filled(barra, CornerRadius::same(2), MARROM);
                    }
                    let cor_t = if sel { MARROM } else { TEXTO };
                    desenhar_icone(
                        ui.painter(),
                        aba,
                        rect.left_center() + Vec2::new(26.0, 0.0),
                        if sel { MARROM } else { MARROM_CLARO },
                    );
                    ui.painter().text(
                        rect.left_top() + Vec2::new(48.0, 9.0),
                        Align2::LEFT_TOP,
                        nome,
                        FontId::proportional(17.0),
                        cor_t,
                    );
                    ui.painter().text(
                        rect.left_top() + Vec2::new(48.0, 31.0),
                        Align2::LEFT_TOP,
                        sub,
                        FontId::proportional(12.0),
                        if sel { MARROM } else { CINZA },
                    );
                    let badge = match aba {
                        Aba::Produtos => self.baixo_estoque(),
                        Aba::Encomendas => self.encomendas_hoje(),
                        _ => 0,
                    };
                    if badge > 0 {
                        let c = rect.right_center() - Vec2::new(18.0, 0.0);
                        ui.painter().circle_filled(
                            c,
                            11.0,
                            if aba == Aba::Produtos { VERMELHO } else { MARROM },
                        );
                        ui.painter().text(
                            c,
                            Align2::CENTER_CENTER,
                            badge.to_string(),
                            FontId::proportional(12.0),
                            BRANCO,
                        );
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.aba = aba;
                        self.confirmando = None;
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let h = hoje();
                    let vendas_hoje: f64 = self
                        .dados
                        .vendas
                        .iter()
                        .filter(|v| !v.cancelada && v.quando.date() == h)
                        .map(|v| v.total)
                        .sum();
                    ui.label(RichText::new(brl(vendas_hoje)).size(20.0).strong().color(VERDE));
                    ui.label(RichText::new("Vendido hoje").color(CINZA).size(12.5));
                });
            });
    }

    fn mostrar_aviso(&mut self, ctx: &egui::Context) {
        let t = ctx.input(|i| i.time);
        let mut apagar = false;
        if let Some((msg, ok, inicio)) = &mut self.aviso {
            if inicio.is_nan() {
                *inicio = t;
            }
            if t - *inicio > 4.0 {
                apagar = true;
            } else {
                egui::Area::new(egui::Id::new("aviso"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(LARGURA_NAV / 2.0, -24.0))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(if *ok { VERDE } else { VERMELHO })
                            .corner_radius(CornerRadius::same(10))
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 4],
                                blur: 16,
                                spread: 0,
                                color: Color32::from_black_alpha(50),
                            })
                            .inner_margin(Margin::symmetric(20, 12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(msg.as_str()).color(BRANCO).size(16.0).strong(),
                                );
                            });
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        if apagar {
            self.aviso = None;
        }
    }
}

/// Largura do menu lateral (com espaço para os ícones).
pub const LARGURA_NAV: f32 = 232.0;

/// Ícones do menu lateral, desenhados com traços (a fonte não tem esses símbolos).
fn desenhar_icone(p: &egui::Painter, aba: Aba, c: egui::Pos2, cor: Color32) {
    let st = Stroke::new(1.8_f32, cor);
    let pt = |x: f32, y: f32| c + Vec2::new(x, y);
    let caixa = |a: (f32, f32), b: (f32, f32)| egui::Rect::from_two_pos(pt(a.0, a.1), pt(b.0, b.1));
    let r2 = CornerRadius::same(2);
    match aba {
        Aba::Caixa => {
            // Caixa registradora: visor, corpo e gaveta.
            p.rect_stroke(caixa((-6.0, -10.0), (6.0, -5.0)), r2, st, egui::StrokeKind::Middle);
            p.line_segment([pt(0.0, -5.0), pt(0.0, -2.0)], st);
            p.rect_stroke(caixa((-10.0, -2.0), (10.0, 9.0)), r2, st, egui::StrokeKind::Middle);
            p.line_segment([pt(-6.0, 3.5), pt(6.0, 3.5)], st);
        }
        Aba::Produtos => {
            // Caixa de papelão com tampa.
            p.rect_stroke(caixa((-10.0, -9.0), (10.0, -4.0)), r2, st, egui::StrokeKind::Middle);
            p.rect_stroke(caixa((-8.5, -4.0), (8.5, 9.0)), r2, st, egui::StrokeKind::Middle);
            p.line_segment([pt(-3.0, 0.5), pt(3.0, 0.5)], st);
        }
        Aba::Encomendas => {
            // Bolo com vela.
            p.rect_stroke(caixa((-10.0, 1.0), (10.0, 9.0)), r2, st, egui::StrokeKind::Middle);
            p.rect_stroke(caixa((-6.5, -5.0), (6.5, 1.0)), r2, st, egui::StrokeKind::Middle);
            p.line_segment([pt(0.0, -5.0), pt(0.0, -9.0)], st);
            p.circle_filled(pt(0.0, -11.0), 1.8, cor);
        }
        Aba::Fiado => {
            // Caderninho de contas.
            p.rect_stroke(caixa((-8.0, -10.0), (8.0, 10.0)), r2, st, egui::StrokeKind::Middle);
            p.line_segment([pt(-4.0, -10.0), pt(-4.0, 10.0)], st);
            for y in [-4.5, 0.0, 4.5] {
                p.line_segment([pt(-1.0, y), pt(5.0, y)], st);
            }
        }
        Aba::Relatorio => {
            // Gráfico de barras.
            p.line_segment([pt(-11.0, 9.5), pt(11.0, 9.5)], st);
            p.rect_filled(caixa((-9.0, 2.0), (-4.5, 8.5)), CornerRadius::same(1), cor);
            p.rect_filled(caixa((-2.25, -3.5), (2.25, 8.5)), CornerRadius::same(1), cor);
            p.rect_filled(caixa((4.5, -9.5), (9.0, 8.5)), CornerRadius::same(1), cor);
        }
        Aba::Ajustes => {
            // Engrenagem.
            p.circle_stroke(c, 6.0, st);
            p.circle_stroke(c, 2.0, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = Vec2::angled(a);
                p.line_segment([c + d * 6.0, c + d * 9.5], Stroke::new(3.0_f32, cor));
            }
        }
        Aba::Auditoria => {
            // Lupa.
            p.circle_stroke(pt(-2.0, -2.0), 6.5, st);
            p.line_segment([pt(2.8, 2.8), pt(9.0, 9.0)], Stroke::new(2.8_f32, cor));
        }
    }
}

fn desenhar_pao(p: &egui::Painter, r: egui::Rect) {
    // Desenhado para 40×40; acompanha o tamanho pedido (a tela de entrada usa maior).
    let k = r.width().min(r.height()) / 40.0;
    let c = r.center();
    p.circle_filled(c, 19.0 * k, DOURADO_CLARO);
    let corpo =
        egui::Rect::from_center_size(c + Vec2::new(0.0, 2.0 * k), Vec2::new(32.0, 18.0) * k);
    p.rect_filled(
        corpo,
        CornerRadius::same((9.0 * k).round().min(255.0) as u8),
        Color32::from_rgb(214, 140, 60),
    );
    for dx in [-8.0, 0.0, 8.0] {
        p.line_segment(
            [c + Vec2::new(dx - 3.0, 6.0) * k, c + Vec2::new(dx + 3.0, -3.0) * k],
            Stroke::new(2.0 * k, Color32::from_rgb(250, 214, 150)),
        );
    }
}

/// Ícone da janela (barra de título e barra de tarefas): o mesmo desenho do padaria.exe.
fn icone() -> egui::IconData {
    let n = 128;
    egui::IconData {
        rgba: icone_desenho::desenhar(n),
        width: n,
        height: n,
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let shot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    // --aba <nome>: abre direto numa tela (útil para atalhos e capturas)
    let aba_inicial = match args
        .iter()
        .position(|a| a == "--aba")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("produtos") => Aba::Produtos,
        Some("encomendas") => Aba::Encomendas,
        Some("fiado") => Aba::Fiado,
        Some("relatorio") => Aba::Relatorio,
        Some("ajustes") => Aba::Ajustes,
        Some("auditoria") => Aba::Auditoria,
        _ => Aba::Caixa,
    };

    // --exportar-exemplo <pasta>: grava o relatório de demonstração (dia e mês) em PDF e Excel.
    if let Some(pasta) = args
        .iter()
        .position(|a| a == "--exportar-exemplo")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
    {
        let dados = telas::dados_demo();
        let h = hoje();
        let _ = std::fs::create_dir_all(&pasta);
        for (de, ate) in [(h, h), (relatorio::inicio_mes(h), relatorio::fim_mes(h))] {
            let r = relatorio::Resumo::calcular(&dados, de, ate);
            let _ = std::fs::write(pasta.join(r.nome_arquivo("pdf")), relatorio::gerar_pdf(&r, agora()));
            match relatorio::gerar_excel(&r, agora()) {
                Ok(b) => {
                    let _ = std::fs::write(pasta.join(r.nome_arquivo("xlsx")), b);
                }
                Err(e) => eprintln!("Erro no Excel: {e}"),
            }
        }
        for e in &dados.encomendas {
            let _ = std::fs::write(
                pasta.join(relatorio::nome_arquivo_encomenda(e)),
                relatorio::gerar_pdf_encomenda(
                    e,
                    &dados.nome_padaria,
                    &dados.telefone_padaria,
                    &dados.endereco_padaria,
                    agora(),
                ),
            );
        }
        return Ok(());
    }

    if shot.is_some() {
        // Vigia: se a janela não conseguir desenhar (tela bloqueada, minimizada...),
        // o programa não fica preso esperando para sempre.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(60));
            eprintln!("A captura de tela demorou demais; encerrando.");
            std::process::exit(3);
        });
    }

    let mut viewport = egui::ViewportBuilder::default()
        // A versão vem do Cargo.toml: muda sozinha a cada versão nova.
        .with_title(concat!("DultPães — Caixa e Gestão — versão ", env!("CARGO_PKG_VERSION")))
        .with_min_inner_size([1100.0, 640.0])
        .with_icon(Arc::new(icone()));
    if shot.is_none() {
        // No balcão o caixa ocupa a tela toda.
        viewport = viewport.with_maximized(true);
    } else {
        viewport = viewport.with_inner_size([1360.0, 820.0]);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "DultPães",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, shot);
            app.aba = aba_inicial;
            // --periodo dia|semana|mes|datas e --calendario: abrem o relatório já assim (capturas)
            if let Some(m) = args
                .iter()
                .position(|a| a == "--periodo")
                .and_then(|i| args.get(i + 1))
            {
                app.rel_modo = match m.as_str() {
                    "semana" => relatorio::ModoRel::Semana,
                    "mes" => relatorio::ModoRel::Mes,
                    "datas" => relatorio::ModoRel::Periodo,
                    _ => relatorio::ModoRel::Dia,
                };
            }
            app.abrir_cal = args.iter().any(|a| a == "--calendario");
            // --agenda semana|mes: abre as encomendas na agenda; --perdas: abre a janela de perdas
            if let Some(m) = args
                .iter()
                .position(|a| a == "--agenda")
                .and_then(|i| args.get(i + 1))
            {
                app.filtro_enc = FiltroEnc::Agenda;
                app.agenda_mes = m == "mes";
            }
            if args.iter().any(|a| a == "--perdas") {
                app.perdas_aberta = true;
                if let Some(p) = app.dados.produtos.iter().find(|p| p.nome == "Baguete") {
                    app.perdas_qtd.insert(p.id, "2".into());
                }
            }
            // --nfe <arquivo.xml>: abre a importação dessa nota fiscal (capturas)
            if let Some(arq) = args
                .iter()
                .position(|a| a == "--nfe")
                .and_then(|i| args.get(i + 1))
            {
                let texto = std::fs::read_to_string(arq).unwrap_or_default();
                if let Ok(nota) = nfe::ler_nfe(&texto) {
                    app.importacao = Some(app.preparar_importacao(nota));
                }
            }
            // --dividir: caixa com o pagamento dividido (capturas)
            if args.iter().any(|a| a == "--dividir") {
                app.dividir = true;
                app.partes_txt[0] = "20,00".into();
                app.partes_txt[1] = "10,00".into();
                app.partes_txt[4] = "8,61".into();
                app.recebido_txt = "50,00".into();
                app.desconto_txt = "5".into();
                app.desconto_pct = true;
                app.cliente_fiado = app.dados.clientes.first().map(|c| c.id);
            }
            // --paleta: abre a paleta de cores de uma categoria em Ajustes (capturas)
            if args.iter().any(|a| a == "--paleta") {
                app.cat_cor_aberta = app.dados.categorias.get(1).map(|c| c.nome.clone());
            }
            if args.iter().any(|a| a == "--por-lucro") {
                app.rel_por_lucro = true;
            }
            // --entrar: mostra a tela de entrada (capturas); --entrar criar: primeiro acesso
            if let Some(i) = args.iter().position(|a| a == "--entrar") {
                app.usuario = None;
                if args.get(i + 1).is_some_and(|m| m == "criar") {
                    app.login.modo = usuarios::ModoLogin::CriarAdmin;
                    app.login.login = "admin".into();
                } else {
                    app.login.login = "admin".into();
                }
            }
            app.rolar = args
                .iter()
                .position(|a| a == "--rolar")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse().ok());
            if aba_inicial == Aba::Fiado {
                app.cli_sel = app.dados.clientes.iter().find(|c| c.saldo > 0.0).map(|c| c.id);
            }
            if aba_inicial == Aba::Produtos {
                let id = app.dados.produtos.first().map(|p| p.id);
                app.carregar_form_produto(id);
            }
            if aba_inicial == Aba::Encomendas && app.demo {
                // Uma encomenda sendo anotada, para a captura mostrar o formulário em uso.
                let f = &mut app.form_enc;
                f.cliente = "Carla Souza".into();
                f.telefone = "(11) 94444-2222".into();
                f.endereco = "Rua dos Ipês, 88 — Vila Nova".into();
                for nome in ["Sonho de creme", "Pão de queijo"] {
                    if let Some(p) = app.dados.produtos.iter().find(|p| p.nome == nome) {
                        f.acrescentar_produto(p);
                    }
                }
                if let Some(it) = f.itens.first_mut() {
                    it.qtd = "12".into();
                }
                f.itens.push(FormItemEnc {
                    produto_id: None,
                    nome: "Bolo de cenoura com cobertura".into(),
                    unidade: Unidade::Un,
                    qtd: "1".into(),
                    preco: "48,00".into(),
                });
                f.descricao = "Bolo com granulado colorido.".into();
                f.taxa = "6,00".into();
                f.sinal = "50,00".into();
                f.forma_sinal = Pagamento::Pix;
                app.enc_recente = app.dados.encomendas.last().map(|e| e.id);
            }
            Ok(Box::new(app))
        }),
    )
}
