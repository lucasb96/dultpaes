//! Entrada no programa (usuário e senha), primeiro acesso, recuperação da senha do
//! administrador e, em Ajustes, a lista de usuários e a opção de zerar os dados.

use crate::modelo::*;
use crate::*;
use eframe::egui::{self, Align, Layout, Margin, RichText, Sense, Vec2};

#[derive(Clone, PartialEq, Default)]
pub enum ModoLogin {
    #[default]
    Entrar,
    /// Primeiro acesso: ainda não há administrador.
    CriarAdmin,
    /// Esqueceu a senha: troca com o código de recuperação.
    Recuperar,
    /// Mostra o código de recuperação (uma vez só). Depois, entra como este usuário.
    MostrarCodigo { codigo: String, entrar_como: Option<u32> },
}

#[derive(Default)]
pub struct FormLogin {
    pub modo: ModoLogin,
    pub nome: String,
    pub login: String,
    pub senha: String,
    pub senha2: String,
    pub codigo: String,
    pub erro: Option<String>,
    pub ok: Option<String>,
    pub focar: bool,
    /// Mostra a senha digitada (em vez das bolinhas).
    pub mostrar_senha: bool,
}

#[derive(Default)]
pub struct FormUsuario {
    pub editando: Option<u32>,
    pub nome: String,
    pub login: String,
    pub senha: String,
    pub senha2: String,
    pub admin: bool,
}

// Tela de entrada: tudo em tamanho grande, para ler e clicar com folga no balcão.
const LOGIN_FONTE: f32 = 18.0;

fn rotulo(ui: &mut egui::Ui, t: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(t).color(TEXTO).size(16.0).strong());
}

fn campo(ui: &mut egui::Ui, t: &mut String, senha: bool, dica: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(t)
            .margin(Margin::symmetric(14, 11))
            .password(senha)
            .hint_text(RichText::new(dica).size(LOGIN_FONTE))
            .desired_width(f32::INFINITY)
            .font(egui::FontId::proportional(LOGIN_FONTE)),
    )
}

/// A tecla Caps Lock está ligada? (Pergunta direto ao Windows: o egui não informa.)
#[cfg(windows)]
fn caps_lock_ligado() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyState(tecla: i32) -> i16;
    }
    const VK_CAPITAL: i32 = 0x14;
    // O bit mais baixo diz se a tecla está "ligada".
    unsafe { GetKeyState(VK_CAPITAL) & 1 != 0 }
}

#[cfg(not(windows))]
fn caps_lock_ligado() -> bool {
    false
}

/// Aviso abaixo da senha quando o Caps Lock está ligado (a senha diferencia maiúsculas).
fn aviso_caps(ui: &mut egui::Ui) {
    if caps_lock_ligado() {
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(255, 243, 214))
            .stroke(egui::Stroke::new(1.0_f32, DOURADO))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Caps Lock está ligado: as letras saem em MAIÚSCULAS.")
                        .color(MARROM)
                        .strong()
                        .size(14.5),
                );
            });
    }
}

/// Texto de apoio (explicações) dentro do cartão de entrada.
fn explicacao(ui: &mut egui::Ui, t: &str) {
    ui.add(egui::Label::new(RichText::new(t).color(CINZA).size(15.0)).wrap());
}

fn titulo_login(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(26.0).strong().color(MARROM));
}

fn link(ui: &mut egui::Ui, t: &str) -> bool {
    ui.add(egui::Label::new(RichText::new(t).color(AZUL).size(15.0)).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn enter(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn botao_largo(ui: &mut egui::Ui, texto: &str, cor: egui::Color32) -> bool {
    ui.add(
        egui::Button::new(RichText::new(texto).color(BRANCO).strong().size(19.0))
            .fill(cor)
            .corner_radius(egui::CornerRadius::same(10))
            .min_size(Vec2::new(ui.available_width(), 54.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

/// Itens em uma linha: "0,450 kg Pão francês, 2 Café com leite".
pub fn itens_txt(itens: &[ItemVenda]) -> String {
    itens
        .iter()
        .map(|i| match i.unidade {
            Unidade::Kg => format!("{} kg {}", qtd_txt(i.qtd, i.unidade), i.nome),
            Unidade::Un => format!("{} {}", qtd_txt(i.qtd, i.unidade), i.nome),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl App {
    /// Anota na auditoria o que o usuário atual fez.
    pub fn auditar(&mut self, acao: &str, detalhe: impl Into<String>) {
        let u = self.usuario;
        self.dados.auditar(u, acao, detalhe);
    }

    /// O usuário que entrou é administrador?
    pub fn eh_admin(&self) -> bool {
        self.usuario
            .and_then(|id| self.dados.usuario(id))
            .is_some_and(|u| u.admin)
    }

    pub fn entrar_como(&mut self, id: u32) {
        self.usuario = Some(id);
        self.login = FormLogin::default();
        self.aba = Aba::Caixa;
        self.confirmando = None;
        self.focar_busca = true;
    }

    /// Grava sem mostrar recado (para anotações da auditoria que não são uma ação da pessoa).
    pub fn salvar_quieto(&mut self) {
        if !self.demo && !self.somente_leitura {
            let _ = self.dados.salvar();
        }
    }

    /// Volta para a tela de entrada (o carrinho do caixa fica como estava).
    pub fn sair(&mut self) {
        if self.usuario.is_some() {
            self.auditar("Entrada", "Saiu do programa");
            self.salvar_quieto();
        }
        self.usuario = None;
        self.confirmando = None;
        self.form_usuario = FormUsuario::default();
        self.zerar_senha.clear();
        self.zerar_texto.clear();
        self.codigo_mostrar = None;
        // Usuário e senha em branco: quem vier depois digita os seus.
        self.login = FormLogin {
            focar: true,
            ..Default::default()
        };
        if !self.dados.tem_admin() {
            self.login.modo = ModoLogin::CriarAdmin;
            self.login.login = "admin".into();
        }
    }

    // ------------------------------------------------------------------
    // Tela de entrada
    // ------------------------------------------------------------------

    pub fn tela_login(&mut self, ctx: &egui::Context) {
        let mut acao: Option<&'static str> = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CREME))
            .show(ctx, |ui| {
                let largura = (ui.available_width() * 0.38).clamp(480.0, 600.0);
                // Altura aproximada do conteúdo, para deixar tudo no meio da tela.
                let altura = match self.login.modo {
                    ModoLogin::Entrar => 640.0,
                    ModoLogin::MostrarCodigo { .. } => 640.0,
                    _ => 860.0,
                };
                let topo = ((ui.available_height() - altura) / 2.0).max(24.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(topo);
                        ui.vertical_centered(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(96.0, 96.0), Sense::hover());
                            desenhar_pao(ui.painter(), r);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(&self.dados.nome_padaria)
                                    .size(42.0)
                                    .strong()
                                    .color(MARROM),
                            );
                            ui.label(
                                RichText::new("Caixa e Gestão").size(19.0).color(MARROM_CLARO),
                            );
                            ui.add_space(26.0);
                            egui::Frame::new()
                                .fill(BRANCO)
                                .stroke(egui::Stroke::new(1.0_f32, BORDA))
                                .corner_radius(egui::CornerRadius::same(16))
                                .shadow(egui::epaint::Shadow {
                                    offset: [0, 6],
                                    blur: 24,
                                    spread: 0,
                                    color: egui::Color32::from_black_alpha(22),
                                })
                                .inner_margin(egui::Margin::symmetric(40, 36))
                                .show(ui, |ui| {
                                    ui.set_width(largura);
                                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                        acao = self.conteudo_login(ui);
                                    });
                                });
                            ui.add_space(18.0);
                            ui.label(RichText::new("F11: tela cheia").size(13.5).color(CINZA));
                            ui.add_space(24.0);
                        });
                    });
            });
        match acao {
            Some("entrar") => {
                match self.dados.autenticar(&self.login.login, &self.login.senha) {
                    Some(id) => {
                        self.entrar_como(id);
                        self.auditar("Entrada", "Entrou no programa");
                        self.salvar_quieto();
                    }
                    None => {
                        let digitado = normalizar_login(&self.login.login);
                        self.dados.auditar(
                            None,
                            "Entrada",
                            format!("Tentativa de entrar com senha errada (usuário \"{digitado}\")"),
                        );
                        self.salvar_quieto();
                        self.login.erro = Some("Usuário ou senha incorretos.".into());
                        self.login.ok = None;
                        self.login.senha.clear();
                        self.login.focar = true;
                    }
                }
            }
            Some("criar") => self.criar_admin(),
            Some("recuperar") => self.recuperar_senha(),
            _ => {}
        }
    }

    /// Desenha o formulário do modo atual. Devolve a ação pedida.
    fn conteudo_login(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let mut acao = None;
        let focar = std::mem::take(&mut self.login.focar);
        let ocultar = !self.login.mostrar_senha;
        ui.spacing_mut().item_spacing.y = 8.0;
        match self.login.modo.clone() {
            ModoLogin::Entrar => {
                titulo_login(ui, "Entrar");
                explicacao(ui, "Digite seu usuário e senha para abrir o caixa.");
                ui.add_space(6.0);
                rotulo(ui, "Usuário");
                let r1 = campo(ui, &mut self.login.login, false, "ex.: admin");
                rotulo(ui, "Senha");
                let r2 = campo(ui, &mut self.login.senha, ocultar, "");
                aviso_caps(ui);
                ui.checkbox(
                    &mut self.login.mostrar_senha,
                    RichText::new("Mostrar senha").size(15.0),
                );
                // O Enter tem de ser lido antes de mexer no cursor (senão ele se perde).
                let enter_usuario = enter(ui, &r1);
                let enter_senha = enter(ui, &r2);
                if enter_usuario {
                    r2.request_focus();
                } else if !enter_senha
                    && (focar || ui.memory(|m| m.focused().is_none()))
                {
                    if self.login.login.trim().is_empty() {
                        r1.request_focus();
                    } else {
                        r2.request_focus();
                    }
                }
                ui.add_space(10.0);
                if botao_largo(ui, "Entrar", VERDE) || enter_senha {
                    acao = Some("entrar");
                }
                ui.add_space(4.0);
                if link(ui, "Esqueci a senha do administrador") {
                    self.login = FormLogin {
                        modo: ModoLogin::Recuperar,
                        focar: true,
                        ..Default::default()
                    };
                }
            }
            ModoLogin::CriarAdmin => {
                titulo_login(ui, "Primeiro acesso: crie o administrador");
                explicacao(
                    ui,
                    "O administrador pode tudo, inclusive cadastrar outros usuários e \
                     zerar os dados. Guarde bem a senha.",
                );
                ui.add_space(4.0);
                rotulo(ui, "Seu nome");
                let r = campo(ui, &mut self.login.nome, false, "ex.: Lucas");
                if focar {
                    r.request_focus();
                }
                rotulo(ui, "Usuário (para entrar)");
                campo(ui, &mut self.login.login, false, "admin");
                rotulo(ui, "Senha (pelo menos 4 caracteres)");
                campo(ui, &mut self.login.senha, ocultar, "");
                rotulo(ui, "Repita a senha");
                let r = campo(ui, &mut self.login.senha2, ocultar, "");
                aviso_caps(ui);
                ui.checkbox(
                    &mut self.login.mostrar_senha,
                    RichText::new("Mostrar senha").size(15.0),
                );
                ui.add_space(10.0);
                if botao_largo(ui, "Criar administrador", VERDE) || enter(ui, &r) {
                    acao = Some("criar");
                }
            }
            ModoLogin::Recuperar => {
                titulo_login(ui, "Nova senha do administrador");
                explicacao(
                    ui,
                    "Use o código de recuperação que apareceu quando o administrador \
                     foi criado.",
                );
                ui.add_space(4.0);
                rotulo(ui, "Código de recuperação");
                let r = campo(ui, &mut self.login.codigo, false, "XXXX-XXXX-XXXX");
                if focar {
                    r.request_focus();
                }
                rotulo(ui, "Usuário do administrador");
                campo(ui, &mut self.login.login, false, "admin");
                rotulo(ui, "Nova senha");
                campo(ui, &mut self.login.senha, ocultar, "");
                rotulo(ui, "Repita a nova senha");
                let r = campo(ui, &mut self.login.senha2, ocultar, "");
                aviso_caps(ui);
                ui.checkbox(
                    &mut self.login.mostrar_senha,
                    RichText::new("Mostrar senha").size(15.0),
                );
                ui.add_space(10.0);
                if botao_largo(ui, "Trocar a senha", VERDE) || enter(ui, &r) {
                    acao = Some("recuperar");
                }
                ui.add_space(4.0);
                if link(ui, "Voltar para a entrada") {
                    self.login = FormLogin {
                        focar: true,
                        ..Default::default()
                    };
                }
            }
            ModoLogin::MostrarCodigo { codigo, entrar_como } => {
                titulo_login(ui, "Código de recuperação");
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Anote este código num papel e guarde em lugar seguro. Se a senha do \
                             administrador for esquecida, ele permite criar uma nova. Ele não \
                             aparece de novo.",
                        )
                        .color(TEXTO)
                        .size(16.0),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(&codigo)
                            .monospace()
                            .size(34.0)
                            .strong()
                            .color(MARROM),
                    );
                });
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Copiar o código").size(16.0))
                            .min_size(Vec2::new(ui.available_width(), 40.0)),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(codigo.clone());
                    self.login.ok = Some("Código copiado.".into());
                }
                if botao_largo(ui, "Já anotei, continuar", VERDE) {
                    match entrar_como {
                        Some(id) => self.entrar_como(id),
                        None => {
                            self.login = FormLogin {
                                ok: Some("Senha trocada. Entre com a nova senha.".into()),
                                focar: true,
                                ..Default::default()
                            };
                        }
                    }
                }
            }
        }
        // Recados em faixa colorida, bem visíveis.
        let recado = |ui: &mut egui::Ui, t: &str, cor: egui::Color32, fundo: egui::Color32| {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(fundo)
                .stroke(egui::Stroke::new(1.0_f32, cor))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(RichText::new(t).color(cor).strong().size(15.5)).wrap(),
                    );
                });
        };
        if let Some(e) = &self.login.erro {
            recado(ui, e, VERMELHO, egui::Color32::from_rgb(253, 236, 232));
        }
        if let Some(o) = &self.login.ok {
            recado(ui, o, VERDE, egui::Color32::from_rgb(230, 245, 235));
        }
        acao
    }

    fn criar_admin(&mut self) {
        self.login.ok = None;
        if self.somente_leitura {
            self.login.erro =
                Some("Esta janela não grava nada (veja o aviso no alto). Feche-a.".into());
            return;
        }
        if self.login.senha != self.login.senha2 {
            self.login.erro = Some("As duas senhas não são iguais.".into());
            return;
        }
        let (nome, login, senha) = (
            self.login.nome.clone(),
            self.login.login.clone(),
            self.login.senha.clone(),
        );
        match self.dados.criar_usuario(&nome, &login, &senha, true) {
            Ok(id) => {
                let codigo = self.dados.novo_codigo_recuperacao();
                let quem = normalizar_login(&login);
                self.dados.auditar(
                    Some(id),
                    "Usuários",
                    format!("Primeiro acesso: criou o administrador \"{quem}\""),
                );
                self.salvar();
                self.login = FormLogin {
                    modo: ModoLogin::MostrarCodigo { codigo, entrar_como: Some(id) },
                    ..Default::default()
                };
            }
            Err(e) => self.login.erro = Some(e),
        }
    }

    fn recuperar_senha(&mut self) {
        self.login.ok = None;
        if self.somente_leitura {
            self.login.erro =
                Some("Esta janela não grava nada (veja o aviso no alto). Feche-a.".into());
            return;
        }
        if !self.dados.codigo_confere(&self.login.codigo) {
            self.login.erro = Some("Código de recuperação incorreto.".into());
            return;
        }
        let login = normalizar_login(&self.login.login);
        let Some(pos) = self
            .dados
            .usuarios
            .iter()
            .position(|u| u.ativo && u.admin && u.login == login)
        else {
            self.login.erro = Some("Não há administrador com esse usuário.".into());
            return;
        };
        if let Err(e) = senha_valida(&self.login.senha) {
            self.login.erro = Some(e);
            return;
        }
        if self.login.senha != self.login.senha2 {
            self.login.erro = Some("As duas senhas não são iguais.".into());
            return;
        }
        self.dados.usuarios[pos].senha = resumo_senha(&self.login.senha);
        let uid = self.dados.usuarios[pos].id;
        self.dados.auditar(
            Some(uid),
            "Usuários",
            format!("Trocou a senha do administrador \"{login}\" usando o código de recuperação"),
        );
        // O código usado deixa de valer; um novo é mostrado.
        let codigo = self.dados.novo_codigo_recuperacao();
        self.salvar();
        self.login = FormLogin {
            modo: ModoLogin::MostrarCodigo { codigo, entrar_como: None },
            ..Default::default()
        };
    }

    // ------------------------------------------------------------------
    // Ajustes: usuários
    // ------------------------------------------------------------------

    pub fn cartao_usuarios(&mut self, ui: &mut egui::Ui) {
        let eu = self.usuario;
        let admins = self
            .dados
            .usuarios
            .iter()
            .filter(|u| u.ativo && u.admin)
            .count();
        let mut remover = None;
        let mut editar = None;
        let mut novo_codigo = false;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Usuários").strong());
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Administrador: acessa tudo, inclusive Ajustes. Caixa: usa todo o resto \
                         do programa.",
                    )
                    .color(CINZA)
                    .size(13.0),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            egui::Grid::new("usuarios")
                .num_columns(4)
                .striped(true)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    for t in ["Nome", "Usuário", "Tipo", ""] {
                        ui.label(RichText::new(t).color(CINZA).size(13.0));
                    }
                    ui.end_row();
                    let lista: Vec<Usuario> =
                        self.dados.usuarios.iter().filter(|u| u.ativo).cloned().collect();
                    for u in lista {
                        let sou_eu = Some(u.id) == eu;
                        ui.label(if sou_eu {
                            RichText::new(format!("{} (você)", u.nome)).strong()
                        } else {
                            RichText::new(&u.nome)
                        });
                        ui.label(RichText::new(&u.login).monospace());
                        ui.label(if u.admin {
                            RichText::new("Administrador").color(MARROM).strong()
                        } else {
                            RichText::new("Caixa")
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("Editar").clicked() {
                                editar = Some(u.id);
                            }
                            let ultimo_admin = u.admin && admins <= 1;
                            if sou_eu || ultimo_admin {
                                ui.add_enabled(false, egui::Button::new("Remover").small())
                                    .on_disabled_hover_text(if sou_eu {
                                        "Você não pode remover o seu próprio usuário."
                                    } else {
                                        "É preciso ter pelo menos um administrador."
                                    });
                            } else if botao_confirmar(
                                ui,
                                &mut self.confirmando,
                                format!("usuario-{}", u.id),
                                "Remover",
                                "Remover?",
                                true,
                            ) {
                                remover = Some(u.id);
                            }
                        });
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            let f = &mut self.form_usuario;
            ui.label(
                RichText::new(if f.editando.is_some() { "Editar usuário" } else { "Novo usuário" })
                    .strong()
                    .color(MARROM),
            );
            egui::Grid::new("form_usuario")
                .num_columns(2)
                .spacing([10.0, 7.0])
                .show(ui, |ui| {
                    ui.label("Nome");
                    ui.add(egui::TextEdit::singleline(&mut f.nome).margin(MARGEM_CAMPO).desired_width(220.0));
                    ui.end_row();
                    ui.label("Usuário");
                    ui.add(
                        egui::TextEdit::singleline(&mut f.login).margin(MARGEM_CAMPO)
                            .hint_text("para entrar, ex.: maria")
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label("Senha");
                    ui.add(
                        egui::TextEdit::singleline(&mut f.senha).margin(MARGEM_CAMPO)
                            .password(true)
                            .hint_text(if f.editando.is_some() {
                                "vazio = não muda"
                            } else {
                                "pelo menos 4 caracteres"
                            })
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label("Repita a senha");
                    ui.add(
                        egui::TextEdit::singleline(&mut f.senha2).margin(MARGEM_CAMPO)
                            .password(true)
                            .desired_width(220.0),
                    );
                    ui.end_row();
                    ui.label("Tipo");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut f.admin, false, "Caixa");
                        ui.radio_value(&mut f.admin, true, "Administrador");
                    });
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                let texto = if f.editando.is_some() { "Salvar alterações" } else { "Criar usuário" };
                if ui.add(botao_cor(texto, VERDE)).clicked() {
                    editar = Some(u32::MAX); // marcador: salvar o formulário
                }
                if f.editando.is_some() && ui.button("Cancelar").clicked() {
                    *f = FormUsuario::default();
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Código de recuperação").strong().color(MARROM));
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Serve para criar uma nova senha de administrador se ela for esquecida. \
                         Se perdeu o papel com o código, gere outro (o antigo deixa de valer).",
                    )
                    .color(CINZA)
                    .size(13.0),
                )
                .wrap(),
            );
            match self.codigo_mostrar.clone() {
                Some(c) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&c).monospace().size(20.0).strong().color(MARROM));
                        if ui.button("Copiar").clicked() {
                            ui.ctx().copy_text(c.clone());
                        }
                        if ui.button("Já anotei").clicked() {
                            self.codigo_mostrar = None;
                        }
                    });
                }
                None => {
                    if botao_confirmar(
                        ui,
                        &mut self.confirmando,
                        "novo-codigo".into(),
                        "Gerar novo código",
                        "Gerar? O código antigo deixa de valer",
                        false,
                    ) {
                        novo_codigo = true;
                    }
                }
            }
        });

        if let Some(id) = remover {
            if let Some(u) = self.dados.usuarios.iter_mut().find(|u| u.id == id) {
                u.ativo = false;
                let nome = u.nome.clone();
                let login = u.login.clone();
                self.auditar("Usuários", format!("Removeu o usuário {nome} (\"{login}\")"));
                self.salvar();
                self.avisar(format!("Usuário {nome} removido."), true);
            }
            if self.form_usuario.editando == Some(id) {
                self.form_usuario = FormUsuario::default();
            }
        }
        match editar {
            Some(u32::MAX) => self.salvar_usuario(),
            Some(id) => {
                if let Some(u) = self.dados.usuario(id) {
                    self.form_usuario = FormUsuario {
                        editando: Some(id),
                        nome: u.nome.clone(),
                        login: u.login.clone(),
                        admin: u.admin,
                        ..Default::default()
                    };
                }
            }
            None => {}
        }
        if novo_codigo {
            if self.demo || self.somente_leitura {
                self.avisar("Esta janela não grava alterações.", false);
            } else {
                self.codigo_mostrar = Some(self.dados.novo_codigo_recuperacao());
                self.auditar("Usuários", "Gerou um novo código de recuperação");
                self.salvar();
            }
        }
    }

    fn salvar_usuario(&mut self) {
        let f = &self.form_usuario;
        if f.senha != f.senha2 {
            self.avisar("As duas senhas não são iguais.", false);
            return;
        }
        match f.editando {
            None => {
                let (nome, login, senha, admin) =
                    (f.nome.clone(), f.login.clone(), f.senha.clone(), f.admin);
                match self.dados.criar_usuario(&nome, &login, &senha, admin) {
                    Ok(_) => {
                        self.form_usuario = FormUsuario::default();
                        self.auditar(
                            "Usuários",
                            format!(
                                "Criou o usuário {} (\"{}\", {})",
                                nome.trim(),
                                normalizar_login(&login),
                                if admin { "administrador" } else { "caixa" }
                            ),
                        );
                        self.salvar();
                        self.avisar(format!("Usuário {} criado.", nome.trim()), true);
                    }
                    Err(e) => self.avisar(e, false),
                }
            }
            Some(id) => {
                let nome = f.nome.trim().to_string();
                let login = normalizar_login(&f.login);
                if nome.is_empty() || login.is_empty() {
                    self.avisar("Preencha o nome e o usuário.", false);
                    return;
                }
                if self
                    .dados
                    .usuarios
                    .iter()
                    .any(|u| u.ativo && u.id != id && u.login == login)
                {
                    self.avisar(format!("Já existe um usuário \"{login}\"."), false);
                    return;
                }
                if !f.senha.is_empty() {
                    if let Err(e) = senha_valida(&f.senha) {
                        self.avisar(e, false);
                        return;
                    }
                }
                let outros_admins = self
                    .dados
                    .usuarios
                    .iter()
                    .filter(|u| u.ativo && u.admin && u.id != id)
                    .count();
                if !f.admin && outros_admins == 0 {
                    self.avisar("É preciso ter pelo menos um administrador.", false);
                    return;
                }
                let senha = (!f.senha.is_empty()).then(|| resumo_senha(&f.senha));
                let admin = f.admin;
                let mut dif = vec![];
                if let Some(u) = self.dados.usuarios.iter_mut().find(|u| u.id == id) {
                    if u.nome != nome {
                        dif.push(format!("nome \"{}\" para \"{nome}\"", u.nome));
                    }
                    if u.login != login {
                        dif.push(format!("usuário \"{}\" para \"{login}\"", u.login));
                    }
                    if u.admin != admin {
                        dif.push(if admin { "virou administrador".into() } else { "virou caixa".into() });
                    }
                    if senha.is_some() {
                        dif.push("senha trocada".to_string());
                    }
                    u.nome = nome.clone();
                    u.login = login;
                    u.admin = admin;
                    if let Some(s) = senha {
                        u.senha = s;
                    }
                }
                if !dif.is_empty() {
                    self.auditar("Usuários", format!("Alterou o usuário {nome}: {}", dif.join("; ")));
                }
                self.form_usuario = FormUsuario::default();
                self.salvar();
                self.avisar(format!("Usuário {nome} atualizado."), true);
            }
        }
    }

    // ------------------------------------------------------------------
    // Ajustes: zerar os dados
    // ------------------------------------------------------------------

    pub fn cartao_zerar(&mut self, ui: &mut egui::Ui) {
        let mut zerar = false;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Zerar dados").strong().color(VERMELHO));
            ui.radio_value(
                &mut self.zerar_tudo,
                false,
                "Zerar movimento: apaga vendas, encomendas, fiado, caixa e perdas",
            );
            ui.radio_value(
                &mut self.zerar_tudo,
                true,
                "Zerar tudo: apaga também os produtos e os clientes",
            );
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Os usuários e o nome da padaria sempre ficam. Antes de zerar, o \
                         programa faz sozinho uma cópia de segurança na pasta \"copias\".",
                    )
                    .color(CINZA)
                    .size(13.0),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            egui::Grid::new("zerar")
                .num_columns(2)
                .spacing([10.0, 7.0])
                .show(ui, |ui| {
                    ui.label("Sua senha");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.zerar_senha).margin(MARGEM_CAMPO)
                            .password(true)
                            .desired_width(180.0),
                    );
                    ui.end_row();
                    ui.label("Digite ZERAR");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.zerar_texto).margin(MARGEM_CAMPO)
                            .hint_text("para confirmar")
                            .desired_width(180.0),
                    );
                    ui.end_row();
                });
            let pode = self.zerar_texto.trim().eq_ignore_ascii_case("zerar")
                && !self.zerar_senha.is_empty();
            let texto = if self.zerar_tudo { "Zerar tudo" } else { "Zerar movimento" };
            if ui
                .add_enabled(pode, botao_cor(texto, VERMELHO).min_size(Vec2::new(160.0, 32.0)))
                .clicked()
            {
                zerar = true;
            }
        });
        if zerar {
            self.zerar_dados();
        }
    }

    fn zerar_dados(&mut self) {
        let senha = std::mem::take(&mut self.zerar_senha);
        self.zerar_texto.clear();
        if self.demo || self.somente_leitura {
            self.avisar("Esta janela não grava alterações.", false);
            return;
        }
        let confere = self
            .usuario
            .and_then(|id| self.dados.usuario(id))
            .is_some_and(|u| u.admin && senha_confere(&senha, &u.senha));
        if !confere {
            self.avisar("Senha incorreta. Nada foi apagado.", false);
            return;
        }
        let copia = match self.dados.copia_seguranca() {
            Ok(p) => p,
            Err(e) => {
                self.avisar(
                    format!("Não consegui fazer a cópia de segurança ({e}). Nada foi apagado."),
                    false,
                );
                return;
            }
        };
        let tudo = self.zerar_tudo;
        if tudo {
            self.dados.zerar_tudo();
        } else {
            self.dados.zerar_movimento();
        }
        let nome_copia = copia
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        self.auditar(
            "Dados",
            format!(
                "{} (a cópia de antes ficou em copias\\{nome_copia})",
                if tudo { "Zerou tudo" } else { "Zerou o movimento" }
            ),
        );
        match self.dados.salvar_tudo_em(&Dados::pasta()) {
            Ok(()) => {
                // Limpa o que estava aberto nas telas.
                self.carrinho.clear();
                self.cliente_fiado = None;
                self.cli_sel = None;
                self.enc_editando = None;
                self.enc_recente = None;
                self.form_enc = FormEncomenda::nova();
                if tudo {
                    self.carregar_form_produto(None);
                }
                let nome = copia
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.avisar(
                    format!("Dados zerados. A cópia de antes ficou em copias\\{nome}."),
                    true,
                );
            }
            Err(e) => {
                // Não gravou: volta ao que está no banco.
                let c = Dados::carregar();
                self.dados = c.dados;
                self.avisar(format!("Não foi possível zerar ({e}). Nada foi apagado."), false);
            }
        }
    }
}
