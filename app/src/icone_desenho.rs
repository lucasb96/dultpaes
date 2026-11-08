//! Desenho do ícone do programa: um pão dourado com cortes sobre um círculo creme,
//! num quadrado marrom arredondado (mesmas cores do cabeçalho do app).
//!
//! Usado em dois lugares: pelo `build.rs`, que grava o ícone dentro do padaria.exe
//! (o que aparece no Explorador de Arquivos e nos atalhos), e pela janela aberta
//! (barra de título e barra de tarefas). Só usa a biblioteca padrão do Rust.

/// Desenha o ícone com `n`×`n` pixels e devolve os bytes RGBA (sem pré-multiplicar).
pub fn desenhar(n: u32) -> Vec<u8> {
    let s = n as f32;
    // Várias amostras por pixel deixam as bordas lisas mesmo em 16×16.
    let ss = 5u32;
    let k = (ss * ss) as f32;
    let mut out = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let mut acc = [0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let u = (x as f32 + (sx as f32 + 0.5) / ss as f32) / s;
                    let v = (y as f32 + (sy as f32 + 0.5) / ss as f32) / s;
                    if let Some(c) = amostra(u, v) {
                        acc[0] += c[0] as f32;
                        acc[1] += c[1] as f32;
                        acc[2] += c[2] as f32;
                        acc[3] += 1.0;
                    }
                }
            }
            if acc[3] > 0.0 {
                let i = ((y * n + x) * 4) as usize;
                out[i] = (acc[0] / acc[3]).round() as u8;
                out[i + 1] = (acc[1] / acc[3]).round() as u8;
                out[i + 2] = (acc[2] / acc[3]).round() as u8;
                out[i + 3] = (acc[3] / k * 255.0).round() as u8;
            }
        }
    }
    out
}

const MARROM: [u8; 3] = [105, 62, 30];
const CREME: [u8; 3] = [252, 230, 190];
const MASSA: [u8; 3] = [214, 140, 60];
const BORDA: [u8; 3] = [168, 98, 38];
const CORTE: [u8; 3] = [250, 214, 150];

/// Cor num ponto (u, v) do quadrado 0..1; `None` = transparente.
fn amostra(u: f32, v: f32) -> Option<[u8; 3]> {
    if caixa_arred(u, v, 0.5, 0.5, 0.48, 0.48, 0.21) > 0.0 {
        return None;
    }
    let mut cor = MARROM;
    if ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() <= 0.39 {
        cor = CREME;
    }
    let (cx, cy) = (0.5, 0.535);
    let pao = caixa_arred(u, v, cx, cy, 0.315, 0.175, 0.165);
    if pao <= 0.0 {
        cor = if pao > -0.032 { BORDA } else { MASSA };
        for dx in [-0.15f32, 0.0, 0.15] {
            let d = dist_segmento(
                u,
                v,
                (cx + dx - 0.05, cy + 0.08),
                (cx + dx + 0.05, cy - 0.08),
            );
            if d <= 0.026 && pao < -0.04 {
                cor = CORTE;
            }
        }
    }
    Some(cor)
}

/// Distância com sinal até um retângulo de cantos arredondados (negativa = dentro).
fn caixa_arred(u: f32, v: f32, cx: f32, cy: f32, mx: f32, my: f32, r: f32) -> f32 {
    let qx = (u - cx).abs() - (mx - r);
    let qy = (v - cy).abs() - (my - r);
    let fora = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    fora + qx.max(qy).min(0.0) - r
}

fn dist_segmento(u: f32, v: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py) = (u - a.0, v - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    ((px - bx * t).powi(2) + (py - by * t).powi(2)).sqrt()
}

/// Monta um arquivo .ico com vários tamanhos (formato BMP de 32 bits com transparência).
#[allow(dead_code)] // só o build.rs usa
pub fn gerar_ico(tamanhos: &[u32]) -> Vec<u8> {
    let mut imagens = Vec::new();
    for &n in tamanhos {
        let rgba = desenhar(n);
        let linha_mascara = ((n + 31) / 32 * 4) as usize;
        let mut b = Vec::new();
        // BITMAPINFOHEADER (altura dobrada: imagem + máscara)
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(n as i32).to_le_bytes());
        b.extend_from_slice(&((n * 2) as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        let tam_img = n as usize * n as usize * 4 + linha_mascara * n as usize;
        b.extend_from_slice(&(tam_img as u32).to_le_bytes());
        b.extend_from_slice(&[0u8; 16]);
        // Pixels de baixo para cima, em BGRA.
        for y in (0..n).rev() {
            for x in 0..n {
                let i = ((y * n + x) * 4) as usize;
                b.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        // Máscara AND toda zerada: a transparência vem do canal alfa.
        b.extend(std::iter::repeat(0u8).take(linha_mascara * n as usize));
        imagens.push((n, b));
    }
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(imagens.len() as u16).to_le_bytes());
    let mut pos = 6 + 16 * imagens.len();
    for (n, b) in &imagens {
        let lado = if *n >= 256 { 0 } else { *n as u8 };
        ico.extend_from_slice(&[lado, lado, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(b.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(pos as u32).to_le_bytes());
        pos += b.len();
    }
    for (_, b) in &imagens {
        ico.extend_from_slice(b);
    }
    ico
}
