//! Quem jogou a partida: foto, selo de verificado, assinatura e o MVP.

use crate::{faceit, win};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Plano {
    #[default]
    Nenhum,
    Plus,
    Premium,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pessoa {
    pub foto: String,
    pub verificado: bool,
    pub plano: Plano,
    lido: u64,
}

const ARQ: &str = "jogadores.json";
const PASTA: &str = "fotos";
/// Foto e assinatura mudam pouco: uma semana sem perguntar de novo.
const VALE: u64 = 7 * 86400;
/// Pedidos ao mesmo tempo, para abrir rápido sem irritar a FACEIT.
const FIOS: usize = 4;

pub fn ler_pessoa(b: &[u8]) -> Option<Pessoa> {
    let v: serde_json::Value = serde_json::from_slice(b).ok()?;
    v["player_id"].as_str()?;
    let tem = |n: &str| v["memberships"].as_array().is_some_and(|m| m.iter().any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(n))));
    Some(Pessoa {
        foto: v["avatar"].as_str().unwrap_or("").into(), verificado: v["verified"].as_bool().unwrap_or(false),
        plano: if tem("premium") { Plano::Premium } else if tem("plus") { Plano::Plus } else { Plano::Nenhum },
        lido: win::agora(),
    })
}

/// A foto num círculo de `lado` pixels, em RGBA já multiplicado pelo alfa. A tela desenha sem
/// suavizar, então a redução e a borda macia são feitas aqui, no tamanho exato.
pub fn redonda(b: &[u8], lado: u32) -> Option<Vec<u8>> {
    let i = faceit::abrir_imagem(b)?.resize_to_fill(lado, lado, image::imageops::FilterType::Lanczos3).to_rgb8();
    let r = lado as f32 / 2.0;
    Some(i.enumerate_pixels().flat_map(|(x, y, p)| {
        let d = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r);
        let a = (r - d + 0.5).clamp(0.0, 1.0);
        let m = |c: u8| (c as f32 * a + 0.5) as u8;
        [m(p.0[0]), m(p.0[1]), m(p.0[2]), (a * 255.0 + 0.5) as u8]
    }).collect())
}

fn arquivo(id: &str) -> PathBuf {
    win::pasta_dados().join(PASTA).join(id)
}

/// Dados e foto de cada jogador, uma foto para cada tamanho pedido, em pixels da tela.
/// O que falhar volta sem foto; a tela mostra a inicial.
pub fn buscar(ids: Vec<String>, tamanhos: [u32; 2]) -> Vec<(String, Pessoa, Option<[Vec<u8>; 2]>)> {
    let velhas: BTreeMap<String, Pessoa> = win::ler_json(ARQ).unwrap_or_default();
    let agora = win::agora();
    let _ = std::fs::create_dir_all(win::pasta_dados().join(PASTA));
    let fila = Mutex::new(ids.into_iter().filter(|i| faceit::id_de_jogador(i)).collect::<Vec<_>>());
    let prontas = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..FIOS {
            s.spawn(|| loop {
                let Some(id) = fila.lock().unwrap().pop() else { break };
                let velha = velhas.get(&id).cloned();
                let fresca = velha.clone().filter(|p| agora.saturating_sub(p.lido) < VALE);
                let nova = fresca.or_else(|| faceit::pedir_jogador(&id).and_then(|b| ler_pessoa(&b)));
                let Some(p) = nova.or(velha.clone()) else { continue };
                let guardada = velha.is_some_and(|v| v.foto == p.foto).then(|| std::fs::read(arquivo(&id)).ok()).flatten();
                let b = guardada.or_else(|| {
                    let b = faceit::baixar_foto(&p.foto)?;
                    let _ = std::fs::write(arquivo(&id), &b);
                    Some(b)
                });
                let fotos = b.and_then(|b| Some([redonda(&b, tamanhos[0])?, redonda(&b, tamanhos[1])?]));
                prontas.lock().unwrap().push((id, p, fotos));
            });
        }
    });
    let prontas = prontas.into_inner().unwrap();
    // Só fica quem apareceu há pouco: a lista não cresce para sempre.
    let mut todas: BTreeMap<String, Pessoa> = velhas.into_iter().filter(|(_, p)| agora.saturating_sub(p.lido) < 8 * VALE).collect();
    todas.extend(prontas.iter().map(|(i, p, _)| (i.clone(), p.clone())));
    if let Ok(l) = std::fs::read_dir(win::pasta_dados().join(PASTA)) {
        l.flatten().filter(|a| !todas.contains_key(a.file_name().to_string_lossy().as_ref())).for_each(|a| { let _ = std::fs::remove_file(a.path()); });
    }
    let _ = win::gravar_json(ARQ, &todas);
    prontas
}

pub fn esquecer() {
    let _ = std::fs::remove_file(win::pasta_dados().join(ARQ));
    let _ = std::fs::remove_dir_all(win::pasta_dados().join(PASTA));
}

// -------------------------------------------------------------------- mvp

/// Um jogador na disputa: (rating, venceu, ADR).
pub type Nota = (f32, bool, f32);

/// Quem foi o MVP: o maior rating, como aparece na tela, com duas casas. No empate, quem está
/// no time que venceu; se ainda empatar, quem causou mais dano.
pub fn mvp(l: &[Nota]) -> Option<usize> {
    let chave = |n: &Nota| [(n.0 * 100.0).round(), n.1 as u8 as f32, n.2];
    let maior = |a: &Nota, b: &Nota| chave(a).iter().zip(chave(b)).map(|(a, b)| a.total_cmp(&b)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal);
    (l.len() > 1).then(|| l.iter().enumerate().max_by(|a, b| maior(a.1, b.1)).map(|x| x.0))?
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mvp_e_o_maior_rating() {
        assert_eq!(mvp(&[(1.10, true, 80.0), (1.59, false, 90.0), (1.48, true, 126.0)]), Some(1));
        // Empate na tela (1.50 e 1.50): vence quem ganhou a partida, mesmo por trás nas casas escondidas.
        assert_eq!(mvp(&[(1.504, false, 120.0), (1.0, true, 90.0), (1.499, true, 70.0)]), Some(2));
        assert_eq!(mvp(&[(1.5, true, 70.0), (1.5, true, 90.0)]), Some(1));
        assert_eq!((mvp(&[]), mvp(&[(1.0, true, 1.0)])), (None, None));
    }

    #[test]
    fn foto_redonda_tem_borda_suave() {
        let f = redonda(include_bytes!("../ui/tab.png"), 76).unwrap();
        assert_eq!(f.len(), 76 * 76 * 4);
        let alfa = |x: usize, y: usize| f[(y * 76 + x) * 4 + 3];
        assert_eq!((alfa(0, 0), alfa(38, 38)), (0, 255));
        assert!((0..76).any(|x| (20..235).contains(&alfa(x, 4))), "a borda precisa de meio-tom");
        assert!(f.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "cor acima do alfa");
        assert!(redonda(b"nada", 76).is_none());
    }

    #[test]
    fn assinatura_e_selo() {
        let p = |j: &str| ler_pessoa(j.as_bytes()).map(|p| (p.plano, p.verificado, p.foto));
        assert_eq!(p(r#"{"player_id":"x","avatar":"https://a","memberships":["premium","super_match_token"],"verified":true}"#), Some((Plano::Premium, true, "https://a".into())));
        assert_eq!(p(r#"{"player_id":"x","memberships":["free","plus"]}"#), Some((Plano::Plus, false, String::new())));
        assert_eq!(p(r#"{"player_id":"x","memberships":["free"]}"#).unwrap().0, Plano::Nenhum);
        assert!(p("{}").is_none() && p("<html>").is_none());
    }
}
