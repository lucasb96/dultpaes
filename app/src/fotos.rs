//! Fotos dos produtos (opcionais): preparar a imagem escolhida, guardar as texturas
//! para desenhar e o campo "Foto" do cadastro.
//!
//! A foto é reduzida e gravada em JPEG no banco (tabela `produto_fotos`), para entrar
//! nas cópias de segurança sem ocupar muito espaço.

use crate::modelo::*;
use crate::*;
use eframe::egui::{self, Rect, RichText, Sense, TextureHandle, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// Maior lado da foto guardada, em pixels (o bastante para o caixa e para a ampliação).
pub const LADO_FOTO: u32 = 320;
const QUALIDADE_JPEG: u8 = 85;
/// Arquivos maiores que isto não são abertos (uma foto de celular tem de 2 a 10 MB).
const MAX_ARQUIVO: u64 = 40 * 1024 * 1024;
/// Quantas fotos são abertas por quadro (para a tela não engasgar ao abrir o caixa).
const FOTOS_POR_QUADRO: u32 = 6;

/// Abre a imagem escolhida (JPG, PNG, WebP ou BMP), desvira fotos de celular, reduz
/// para caber em `LADO_FOTO` e devolve em JPEG. Fundo transparente vira branco.
pub fn preparar_foto(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use image::ImageDecoder;
    const ERRO: &str = "Não consegui abrir a imagem. Use uma foto JPG, PNG, WebP ou BMP.";
    let leitor = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ERRO.to_string())?;
    let mut dec = leitor.into_decoder().map_err(|_| ERRO.to_string())?;
    // Celulares gravam a foto "deitada" e anotam como girar.
    let giro = dec
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec).map_err(|_| ERRO.to_string())?;
    img.apply_orientation(giro);
    if img.width() == 0 || img.height() == 0 {
        return Err(ERRO.to_string());
    }
    if img.width() > LADO_FOTO || img.height() > LADO_FOTO {
        img = img.resize(LADO_FOTO, LADO_FOTO, image::imageops::FilterType::CatmullRom);
    }
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (saida, p) in rgb.pixels_mut().zip(rgba.pixels()) {
        let a = p[3] as u32;
        for c in 0..3 {
            saida[c] = ((p[c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, QUALIDADE_JPEG)
        .encode_image(&rgb)
        .map_err(|e| format!("Não consegui preparar a foto ({e})."))?;
    Ok(jpeg)
}

fn abrir_textura(ctx: &egui::Context, nome: String, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let tam = [img.width() as usize, img.height() as usize];
    let cor = egui::ColorImage::from_rgba_unmultiplied(tam, img.as_raw());
    Some(ctx.load_texture(nome, cor, egui::TextureOptions::LINEAR))
}

/// Fotos já abertas para desenhar. Cada uma vale enquanto os dados da foto forem os mesmos
/// (trocar a foto, restaurar uma cópia ou zerar os dados refaz sozinho).
#[derive(Default)]
pub struct CacheFotos {
    produtos: HashMap<u32, (Arc<Vec<u8>>, Option<TextureHandle>)>,
    previa: Option<(Arc<Vec<u8>>, Option<TextureHandle>)>,
    quadro: u64,
    abertas_no_quadro: u32,
}

impl CacheFotos {
    fn pode_abrir(&mut self, ctx: &egui::Context) -> bool {
        let q = ctx.cumulative_pass_nr();
        if q != self.quadro {
            self.quadro = q;
            self.abertas_no_quadro = 0;
        }
        if self.abertas_no_quadro >= FOTOS_POR_QUADRO {
            ctx.request_repaint();
            return false;
        }
        self.abertas_no_quadro += 1;
        true
    }

    /// Foto de um produto, pronta para desenhar (None se ele não tem foto).
    pub fn do_produto(&mut self, ctx: &egui::Context, dados: &Dados, id: u32) -> Option<TextureHandle> {
        let Some(bytes) = dados.foto(id) else {
            self.produtos.remove(&id);
            return None;
        };
        if let Some((b, t)) = self.produtos.get(&id) {
            if Arc::ptr_eq(b, bytes) {
                return t.clone();
            }
        }
        if !self.pode_abrir(ctx) {
            return None;
        }
        let t = abrir_textura(ctx, format!("foto-{id}"), bytes);
        self.produtos.insert(id, (bytes.clone(), t.clone()));
        t
    }

    /// Foto que está no formulário (ainda não salva).
    pub fn da_previa(&mut self, ctx: &egui::Context, bytes: &Arc<Vec<u8>>) -> Option<TextureHandle> {
        if let Some((b, t)) = &self.previa {
            if Arc::ptr_eq(b, bytes) {
                return t.clone();
            }
        }
        let t = abrir_textura(ctx, "foto-previa".into(), bytes);
        self.previa = Some((bytes.clone(), t.clone()));
        t
    }
}

/// Desenha a foto num quadro de cantos arredondados.
/// `cobrir`: preenche o quadro todo, cortando as sobras (miniaturas);
/// senão, mostra a foto inteira sobre fundo branco.
pub fn desenhar_foto(p: &egui::Painter, quadro: Rect, tex: &TextureHandle, cobrir: bool) {
    let raio = CornerRadius::same(8);
    let t = tex.size_vec2();
    if t.x < 1.0 || t.y < 1.0 {
        return;
    }
    if cobrir {
        // Parte da foto (em UV) com a mesma proporção do quadro, pelo centro.
        let prop = (quadro.width() / quadro.height()) / (t.x / t.y);
        let (lu, lv) = if prop < 1.0 { (prop, 1.0) } else { (1.0, 1.0 / prop) };
        let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), Vec2::new(lu, lv));
        p.add(
            egui::epaint::RectShape::filled(quadro, raio, Color32::WHITE).with_texture(tex.id(), uv),
        );
    } else {
        p.rect_filled(quadro, raio, BRANCO);
        let k = (quadro.width() / t.x).min(quadro.height() / t.y);
        let dentro = Rect::from_center_size(quadro.center(), t * k);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.add(
            egui::epaint::RectShape::filled(dentro, CornerRadius::same(6), Color32::WHITE)
                .with_texture(tex.id(), uv),
        );
    }
    p.rect_stroke(quadro, raio, Stroke::new(1.0_f32, BORDA), egui::StrokeKind::Inside);
}

impl App {
    /// Campo "Foto" do cadastro de produto: a prévia e os botões de escolher e tirar.
    /// A foto só é gravada (ou tirada) quando a pessoa clica em Salvar.
    pub fn campo_foto(&mut self, ui: &mut egui::Ui) {
        let tex = self
            .form_prod
            .foto
            .clone()
            .and_then(|b| self.fotos_tex.da_previa(ui.ctx(), &b));
        let tem = self.form_prod.foto.is_some();
        let (mut escolher, mut tirar, mut buscar) = (false, false, false);
        // Produto já cadastrado, com código de barras e sem foto: dá para procurar a foto
        // no Open Food Facts (no produto novo, a busca do nome já traz a foto).
        let codigo = limpar_codigo(&self.form_prod.codigo);
        let pode_buscar = !tem
            && !self.demo
            && self.prod_sel.is_some()
            && self.consulta.is_none()
            && crate::nfe::gtin_valido(&codigo);
        ui.horizontal(|ui| {
            let (quadro, _) = ui.allocate_exact_size(Vec2::splat(84.0), Sense::hover());
            match &tex {
                Some(t) => desenhar_foto(ui.painter(), quadro, t, false),
                None => {
                    ui.painter().rect_filled(quadro, CornerRadius::same(8), CREME);
                    ui.painter().rect_stroke(
                        quadro,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, BORDA),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        quadro.center(),
                        Align2::CENTER_CENTER,
                        "sem foto",
                        FontId::proportional(13.0),
                        CINZA,
                    );
                }
            }
            ui.vertical(|ui| {
                ui.label(RichText::new("Foto (opcional)").strong());
                if ui
                    .button(if tem { "Trocar foto…" } else { "Escolher foto…" })
                    .on_hover_text("Uma foto JPG, PNG, WebP ou BMP. Ela aparece no caixa.")
                    .clicked()
                {
                    escolher = true;
                }
                if tem && ui.button("Tirar a foto").clicked() {
                    tirar = true;
                }
                if pode_buscar
                    && ui
                        .button("Buscar foto na internet")
                        .on_hover_text(
                            "Procura a foto deste código de barras no Open Food Facts                              (base gratuita de produtos alimentícios)",
                        )
                        .clicked()
                {
                    buscar = true;
                }
                if self.form_prod.foto_mudou {
                    ui.label(
                        RichText::new("Clique em Salvar para gravar.")
                            .color(MARROM_CLARO)
                            .size(12.5),
                    );
                }
            });
        });
        if escolher {
            self.escolher_foto();
        }
        if buscar {
            self.buscar_na_internet(&codigo);
        }
        if tirar {
            self.form_prod.foto = None;
            self.form_prod.foto_mudou = true;
        }
    }

    fn escolher_foto(&mut self) {
        if self.demo {
            return;
        }
        let Some(arq) = rfd::FileDialog::new()
            .set_title("Escolha a foto do produto")
            .add_filter("Fotos (JPG, PNG, WebP, BMP)", &["jpg", "jpeg", "png", "webp", "bmp"])
            .pick_file()
        else {
            return;
        };
        if std::fs::metadata(&arq).is_ok_and(|m| m.len() > MAX_ARQUIVO) {
            self.avisar("Essa imagem é grande demais (mais de 40 MB). Escolha outra.", false);
            return;
        }
        let bytes = match std::fs::read(&arq) {
            Ok(b) => b,
            Err(e) => {
                self.avisar(format!("Não deu para abrir o arquivo: {e}"), false);
                return;
            }
        };
        match preparar_foto(&bytes) {
            Ok(jpeg) => {
                self.form_prod.foto = Some(Arc::new(jpeg));
                self.form_prod.foto_mudou = true;
            }
            Err(e) => self.avisar(e, false),
        }
    }
}

/// Uma "foto" desenhada para a demonstração (capturas de tela): um pão, bolo ou salgado
/// de mentira, com a cor e o formato pedidos.
pub fn foto_demo(cor: [u8; 3], largura: f32, altura: f32) -> Arc<Vec<u8>> {
    let n = 240u32;
    let mut img = image::RgbImage::new(n, n);
    let c = n as f32 / 2.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32, y as f32);
        // Fundo: tampo de madeira clara, um pouco mais escuro embaixo.
        let sombra = fy / n as f32 * 26.0;
        let mut px = [236.0 - sombra, 222.0 - sombra, 200.0 - sombra];
        let dx = (fx - c) / (largura * c);
        let dy = (fy - c) / (altura * c);
        let d = dx * dx + dy * dy;
        // Sombra do produto no tampo.
        let ds = dx * dx + ((fy - c - 14.0) / (altura * c)).powi(2);
        if ds < 1.1 {
            for v in &mut px {
                *v -= 22.0 * (1.1 - ds).min(1.0);
            }
        }
        if d < 1.0 {
            // Mais claro em cima à esquerda, mais escuro na borda.
            let luz = 1.12 - 0.34 * d + 0.10 * (-dx - dy);
            for (v, base) in px.iter_mut().zip(cor) {
                *v = base as f32 * luz;
            }
        }
        *p = image::Rgb(px.map(|v| v.clamp(0.0, 255.0) as u8));
    }
    let mut jpeg = Vec::new();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, QUALIDADE_JPEG)
        .encode_image(&img);
    Arc::new(jpeg)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn png(largura: u32, altura: u32, pixel: [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(largura, altura, image::Rgba(pixel));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn foto_e_reduzida_e_vira_jpeg() {
        // Foto grande e "em pé": reduz mantendo a proporção.
        let jpeg = preparar_foto(&png(1200, 2400, [200, 120, 40, 255])).unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "não é JPEG");
        let img = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (160, 320));
        assert!(jpeg.len() < 20_000, "ficou grande: {} bytes", jpeg.len());

        // Foto pequena fica do tamanho que veio; transparente vira branco.
        let jpeg = preparar_foto(&png(100, 80, [10, 10, 10, 0])).unwrap();
        let img = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert_eq!((img.width(), img.height()), (100, 80));
        assert!(img.get_pixel(50, 40).0.iter().all(|c| *c > 245));

        // JPG e BMP também abrem.
        let grande = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            800,
            600,
            image::Rgb([90, 140, 200]),
        ));
        for formato in [image::ImageFormat::Jpeg, image::ImageFormat::Bmp] {
            let mut arq = Vec::new();
            grande.write_to(&mut std::io::Cursor::new(&mut arq), formato).unwrap();
            let img = image::load_from_memory(&preparar_foto(&arq).unwrap()).unwrap();
            assert_eq!((img.width(), img.height()), (320, 240), "{formato:?}");
        }

        // O que não é imagem dá erro com explicação (e não trava).
        assert!(preparar_foto(b"isto nao e uma foto").is_err());
        assert!(preparar_foto(&[]).is_err());
    }

    #[test]
    fn foto_demo_abre() {
        let f = foto_demo([214, 150, 70], 0.8, 0.5);
        assert!(image::load_from_memory(&f).is_ok());
    }
}
