//! Profissionais na FACEIT: o card de cada um abre a página de partidas dele no site.
//!
//! Aqui não há pedido nenhum à API: a chave da pessoa serve só para os dados dela.
//!
//! Conferido em 27/12/2026. A HLTV aponta para a conta da FACEIT no perfil do jogador (menos no
//! do sh1ro), e a Steam ligada à conta é a que o CSDB registra para ele.

use crate::{faceit, rede};
use std::sync::Mutex;

const HLTV: &str = "img-cdn.hltv.org";
const PASTA_DAS_FOTOS: &str = "/playerbodyshot/";

pub struct ContaPro {
    pub nome: &'static str,
    /// Nick na FACEIT
    pub nick: &'static str,
    /// Endereço da foto na HLTV, depois de `PASTA_DAS_FOTOS`. Ela nunca é gravada: vem da HLTV
    /// quando a aba abre e some quando o app fecha.
    foto: &'static str,
}

const fn c(nome: &'static str, nick: &'static str, foto: &'static str) -> ContaPro {
    ContaPro { nome, nick, foto }
}

pub const CONTAS: [ContaPro; 9] = [
    c("donk", "donk666", "xVbHhluSLk5eWQqcYL-bBY.png?ixlib=java-2.1.0&w=400&s=8e517263589f06013ef1459fe040ec82"),
    c("ZywOo", "ZywOo", "blnoWFtH8GUJZjhr8H0P4u.png?ixlib=java-2.1.0&w=400&s=dc0fe6bd817ef852f59185ccf6b6c868"),
    c("m0NESY", "m0NESY", "Xn6RSL5KIFiD6hXiBseskM.png?ixlib=java-2.1.0&w=400&s=f65656a3af86ed20f055cc25e35dc8e9"),
    c("kyousuke", "CEMEN_BAKIN", "hkLE4eILVbTT3QigB1gFqp.png?ixlib=java-2.1.0&w=400&s=3e95d87dd9b57017eddaacb6777db1a2"),
    c("ropz", "ropz", "YQ9kQQ3aop1JZQE9xJ140r.png?ixlib=java-2.1.0&w=400&s=d4c7a00036511e25b4854ba3d3af80ca"),
    c("molodoy", "molodoy-", "oPoWLYFq87cIs2cYDo8id7.png?ixlib=java-2.1.0&w=400&s=26d135bacbf9f98ff775421c3ca2bf4c"),
    c("sh1ro", "sh1ro", "KrsTmqu-PCTaMrChcomGkg.png?ixlib=java-2.1.0&w=400&s=967fd451428681f693675db991bdf6c2"),
    c("KSCERATO", "KSCERATO", "z0vT0V815B0MdeeKhcf44Y.png?ixlib=java-2.1.0&w=400&s=32afd770ba5023b0eefc0712e029065a"),
    c("w0nderful", "w0nderful", "OepRRBoc68iVojIfgK3JIA.png?ixlib=java-2.1.0&w=400&s=99dcc1115ffec1ed275a5cf4eacca825"),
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

/// Uma por profissional, na ordem de `CONTAS`. Sem internet, ou se a HLTV recusar, fica sem foto.
pub fn fotos(alto: u32) -> Vec<Option<(Vec<u8>, u32, u32)>> {
    let fila = Mutex::new(CONTAS.iter().enumerate());
    let prontas = Mutex::new(vec![None; CONTAS.len()]);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| loop {
                let Some((i, c)) = fila.lock().unwrap().next() else { break };
                let foto = rede::baixar_com(HLTV, &format!("{PASTA_DAS_FOTOS}{}", c.foto), "").ok().and_then(|b| recortar(&b, alto));
                prontas.lock().unwrap()[i] = foto;
            });
        }
    });
    prontas.into_inner().unwrap()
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
    fn foto_mantem_o_fundo_transparente() {
        let i = image::RgbaImage::from_fn(40, 60, |x, _| image::Rgba([200, 90, 30, if x < 20 { 0 } else { 255 }]));
        let mut b = std::io::Cursor::new(vec![]);
        i.write_to(&mut b, image::ImageFormat::Png).unwrap();
        let (v, l, a) = recortar(b.get_ref(), 30).unwrap();
        assert_eq!((v.len(), l, a, v[3], v[(l as usize - 1) * 4 + 3]), (20 * 30 * 4, 20, 30, 0, 255));
        assert!(v.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
        assert!(recortar(b"<html>", 30).is_none());
    }

    #[test]
    #[ignore = "usa a internet"]
    fn hltv_entrega_as_fotos() {
        for (c, f) in CONTAS.iter().zip(fotos(176)) { println!("{}: {:?}", c.nome, f.as_ref().map(|f| (f.1, f.2))); assert!(f.is_some(), "{}", c.nome) }
    }
}
