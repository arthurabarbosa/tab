//! Treino em andamento: a pessoa escolhe um ponto a melhorar e o tab acompanha o número dele
//! nas partidas jogadas dali em diante.

use crate::{analise::{self, resumir}, faceit::Partida};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Foco {
    pub id: String,
    pub titulo: String,
    pub dica: String,
    pub meta: String,
    /// Quando começou, em segundos
    pub desde: u64,
    pub antes: f32,
    pub alvo: f32,
}

/// (casas, sufixo, menos é melhor)
pub fn unidade(id: &str) -> (usize, &'static str, bool) {
    match id {
        "mortes" => (2, " mortes por round", true),
        "oscila" => (2, " de variação", true),
        "hs" => (0, "% de headshot", false),
        "dano" => (0, " de ADR nas derrotas", false),
        "granada" => (1, " de dano de granada", false),
        "cega" => (2, " cegados por round", false),
        "abre" => (0, "% dos primeiros duelos", false),
        "x1" => (0, "% dos 1 contra 1", false),
        "forma" => (2, " de rating", false),
        _ => (0, "% de vitória", false),
    }
}

/// O número que o ponto acompanha. `None` quando ainda não há como medir.
pub fn medir(id: &str, l: &[Partida]) -> Option<f32> {
    if l.is_empty() { return None }
    let taxa = |r: Option<(f32, f32)>| r.map(|(a, b)| 100.0 * a / b);
    let vitorias = |l: Vec<&Partida>| (!l.is_empty()).then(|| resumir(l).vitorias);
    match id {
        "mortes" => Some(resumir(l).dr),
        "oscila" => (l.len() >= 3).then(|| analise::desvio(&l.iter().map(analise::rating).collect::<Vec<_>>())),
        "hs" => Some(resumir(l).hs),
        "dano" => resumir(l.iter().filter(|p| !p.venceu)).adr,
        "granada" => analise::por_round(l, "Utility Damage"),
        "cega" => analise::por_round(l, "Enemies Flashed"),
        "abre" => taxa(analise::entradas(l)),
        "x1" => taxa(analise::um_contra_um(l)),
        "apertado" => vitorias(l.iter().filter(|p| analise::apertada(p)).collect()),
        "forma" => Some(resumir(l).rating),
        _ => { let m = id.strip_prefix("mapa:")?; vitorias(l.iter().filter(|p| p.mapa == m).collect()) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Andamento {
    pub n: usize,
    /// "0.72", e o de agora com a unidade. Vazios quando o ponto não tem número.
    pub antes: String,
    pub agora: String,
    pub alvo: String,
    /// Do ponto de partida até a meta, de 0 a 1
    pub parte: f32,
    pub melhorou: bool,
    pub chegou: bool,
}

pub fn andamento(f: &Foco, l: &[Partida]) -> Andamento {
    let depois: Vec<Partida> = l.iter().filter(|p| p.fim > f.desde).cloned().collect();
    let (casas, suf, inverso) = unidade(&f.id);
    let t = |v: f32| format!("{v:.casas$}");
    let curto = |v: f32| format!("{}{}", t(v), if suf.starts_with('%') { "%" } else { "" });
    let tem = f.alvo != f.antes;
    let agora = medir(&f.id, &depois).filter(|_| tem);
    let parte = agora.map_or(0.0, |a| ((a - f.antes) / (f.alvo - f.antes)).clamp(0.0, 1.0));
    Andamento {
        n: depois.len(),
        antes: if tem { curto(f.antes) } else { String::new() },
        agora: agora.map_or(String::new(), |a| format!("{}{suf}", t(a))),
        alvo: if tem { curto(f.alvo) } else { String::new() },
        parte,
        melhorou: agora.is_some_and(|a| if inverso { a < f.antes } else { a > f.antes }),
        // Uma partida boa não é treino concluído.
        chegou: parte >= 1.0 && depois.len() >= 5,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn p(fim: u64, morre: f32) -> Partida {
        Partida { fim, rounds: 20.0, mata: 15.0, morre, venceu: true, mapa: "nuke".into(), ..Default::default() }
    }

    #[test]
    fn so_conta_o_que_veio_depois() {
        let f = Foco { id: "mortes".into(), desde: 100, antes: 0.8, alvo: 0.6, ..Default::default() };
        let l = [p(300, 14.0), p(200, 14.0), p(50, 19.0)];
        let a = andamento(&f, &l);
        assert_eq!((a.n, a.antes.as_str(), a.agora.as_str(), a.alvo.as_str()), (2, "0.80", "0.70 mortes por round", "0.60"));
        assert!((a.parte - 0.5).abs() < 0.01 && a.melhorou && !a.chegou);
        let a = andamento(&f, &l[2..]);
        assert_eq!((a.n, a.agora.as_str(), a.parte), (0, "", 0.0));
        let l: Vec<_> = (0..5).map(|i| p(200 + i, 11.0)).collect();
        assert!(andamento(&f, &l).chegou);
        // Ponto sem número: só conta as partidas.
        let a = andamento(&Foco { id: "leque".into(), desde: 100, ..Default::default() }, &l);
        assert_eq!((a.n, a.agora.as_str(), a.antes.as_str()), (5, "", ""));
        assert_eq!(medir("mapa:nuke", &l), Some(100.0));
        assert!(medir("granada", &l).is_none() && medir("nada", &l).is_none());
    }
}
