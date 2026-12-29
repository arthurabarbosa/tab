//! Profissionais na FACEIT: o card de cada um abre a página de partidas dele no site.
//!
//! Aqui não há pedido nenhum à API: a chave da pessoa serve só para os dados dela.
//!
//! Conferido em 27/12/2026. A HLTV aponta para a conta da FACEIT no perfil do jogador (menos no
//! do sh1ro), e a Steam ligada à conta é a que o CSDB registra para ele.

use crate::faceit;

pub struct ContaPro {
    pub nome: &'static str,
    /// Nick na FACEIT
    pub nick: &'static str,
    /// Foto oficial na HLTV, já dentro do app
    foto: &'static [u8],
}

const fn c(nome: &'static str, nick: &'static str, foto: &'static [u8]) -> ContaPro {
    ContaPro { nome, nick, foto }
}

pub const CONTAS: [ContaPro; 9] = [
    c("donk", "donk666", include_bytes!("../ui/pros/donk.png")),
    c("ZywOo", "ZywOo", include_bytes!("../ui/pros/zywoo.png")),
    c("m0NESY", "m0NESY", include_bytes!("../ui/pros/m0nesy.png")),
    c("kyousuke", "CEMEN_BAKIN", include_bytes!("../ui/pros/kyousuke.png")),
    c("ropz", "ropz", include_bytes!("../ui/pros/ropz.png")),
    c("molodoy", "molodoy-", include_bytes!("../ui/pros/molodoy.png")),
    c("sh1ro", "sh1ro", include_bytes!("../ui/pros/sh1ro.png")),
    c("KSCERATO", "KSCERATO", include_bytes!("../ui/pros/kscerato.png")),
    c("w0nderful", "w0nderful", include_bytes!("../ui/pros/w0nderful.png")),
];

/// Página de partidas do jogador no site.
pub fn pagina(c: &ContaPro) -> String {
    format!("https://www.faceit.com/pt/players/{}/cs2/history", c.nick)
}

/// Reduz para `alto` pixels de altura. RGBA já multiplicado pelo alfa: o fundo é transparente,
/// e reduzir a cor sem o alfa deixaria um contorno sujo.
fn recortar(b: &[u8], alto: u32) -> Option<(Vec<u8>, u32, u32)> {
    let mut i = faceit::abrir_imagem(b)?.to_rgba32f();
    i.pixels_mut().for_each(|p| { let a = p.0[3]; p.0[..3].iter_mut().for_each(|c| *c *= a) });
    let larg = (i.width() as f32 * alto as f32 / i.height() as f32).round().max(1.0) as u32;
    let i = image::imageops::resize(&i, larg, alto, image::imageops::FilterType::Lanczos3);
    let v = i.pixels().flat_map(|p| {
        let a = p.0[3].clamp(0.0, 1.0);
        let q = |c: f32| (c.clamp(0.0, a) * 255.0 + 0.5) as u8;
        [q(p.0[0]), q(p.0[1]), q(p.0[2]), q(a)]
    }).collect();
    Some((v, larg, alto))
}

/// Uma por profissional, na ordem de `CONTAS`.
pub fn fotos(alto: u32) -> Vec<Option<(Vec<u8>, u32, u32)>> {
    CONTAS.iter().map(|c| recortar(c.foto, alto)).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn contas_sem_repetir_e_no_formato_certo() {
        for (i, c) in CONTAS.iter().enumerate() {
            assert!(faceit::nick_valido(c.nick), "{}", c.nome);
            assert!(crate::pros::PROS.iter().any(|p| p.nome == c.nome), "{} sem time", c.nome);
            assert!(CONTAS[i + 1..].iter().all(|o| o.nick != c.nick && o.foto != c.foto));
        }
        assert_eq!(pagina(&CONTAS[3]), "https://www.faceit.com/pt/players/CEMEN_BAKIN/cs2/history");
    }

    #[test]
    fn fotos_abrem_com_fundo_transparente() {
        for (c, f) in CONTAS.iter().zip(fotos(176)) {
            let (v, l, a) = f.unwrap_or_else(|| panic!("{} não abre", c.nome));
            assert_eq!((v.len(), a), ((l * a * 4) as usize, 176));
            assert!(v[3] == 0 && v.chunks_exact(4).any(|p| p[3] == 255), "{} sem transparência", c.nome);
            assert!(v.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
        }
    }
}
