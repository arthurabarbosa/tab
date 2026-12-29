//! O que as partidas da FACEIT dizem sobre quem joga, e o que treinar primeiro.
//!
//! Com poucas partidas a análise não se cala: mostra o sinal e diz quanto ele vale
//! (`Certeza`). Metas saem do próprio jogador (como ele joga quando ganha) e da média dos
//! outros nove da sala, nunca de um número genérico tirado da internet.

use crate::{
    faceit::{Partida, capitular},
    win,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resumo {
    pub n: usize,
    pub vitorias: f32,
    pub rating: f32,
    pub kd: f32,
    pub kr: f32,
    /// Mortes por round
    pub dr: f32,
    pub adr: Option<f32>,
    pub hs: f32,
    /// Rounds com 2 ou mais abates, a cada 10 rounds
    pub multi: f32,
    pub assist: f32,
}

// ----------------------------------------------------------------- rating

/// Os dois jeitos de resumir uma partida num número. Nenhum tem fórmula pública e a API da
/// FACEIT não entrega o dela: aqui são estimativas, com 1.00 na média.
pub const MODELOS: [&str; 2] = ["FACEIT", "HLTV 3.0"];
static MODELO: AtomicU8 = AtomicU8::new(1);

pub fn usar_modelo(i: u8) {
    MODELO.store(i.min(1), Relaxed);
}

/// Os números de um jogador numa partida, do jeito que os ratings precisam.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Numeros {
    pub rounds: f32,
    pub mata: f32,
    pub morre: f32,
    pub assiste: f32,
    /// Zero quando a FACEIT não informou
    pub adr: f32,
    pub duplas: f32,
    pub triplas: f32,
    pub quadras: f32,
    pub aces: f32,
    /// Primeiros duelos: ganhos e disputados
    pub abre: (f32, f32),
    pub x1: (f32, f32),
    pub x2: (f32, f32),
}

impl Numeros {
    /// Dos nomes que a FACEIT usa.
    pub fn ler(rounds: f32, k: impl Fn(&str) -> Option<f32>) -> Numeros {
        let n = |c: &str| k(c).unwrap_or(0.0);
        Numeros {
            rounds, mata: n("Kills"), morre: n("Deaths"), assiste: n("Assists"), adr: n("ADR"), duplas: n("Double Kills"), triplas: n("Triple Kills"), quadras: n("Quadro Kills"), aces: n("Penta Kills"),
            abre: (n("Entry Wins"), n("Entry Count")), x1: (n("1v1Wins"), n("1v1Count")), x2: (n("1v2Wins"), n("1v2Count")),
        }
    }
    fn de(p: &Partida) -> Numeros {
        let d = Numeros::ler(p.rounds, |k| det(p, k));
        Numeros { mata: p.mata, morre: p.morre, assiste: p.assiste, adr: p.adr.unwrap_or(0.0), duplas: p.duplas, triplas: p.triplas, quadras: p.quadras, aces: p.aces, ..d }
    }
    /// A média de vários jogadores da mesma partida.
    pub fn media<'a>(l: impl Iterator<Item = &'a Numeros>) -> Numeros {
        let (mut s, mut n) = (Numeros::default(), 0.0f32);
        for x in l {
            n += 1.0;
            for (a, b) in [
                (&mut s.rounds, x.rounds), (&mut s.mata, x.mata), (&mut s.morre, x.morre), (&mut s.assiste, x.assiste), (&mut s.adr, x.adr), (&mut s.duplas, x.duplas), (&mut s.triplas, x.triplas), (&mut s.quadras, x.quadras), (&mut s.aces, x.aces),
                (&mut s.abre.0, x.abre.0), (&mut s.abre.1, x.abre.1), (&mut s.x1.0, x.x1.0), (&mut s.x1.1, x.x1.1), (&mut s.x2.0, x.x2.0), (&mut s.x2.1, x.x2.1),
            ] { *a += b }
        }
        let k = 1.0 / n.max(1.0);
        let d = |p: (f32, f32)| (p.0 * k, p.1 * k);
        Numeros { rounds: s.rounds * k, mata: s.mata * k, morre: s.morre * k, assiste: s.assiste * k, adr: s.adr * k, duplas: s.duplas * k, triplas: s.triplas * k, quadras: s.quadras * k, aces: s.aces * k, abre: d(s.abre), x1: d(s.x1), x2: d(s.x2) }
    }
    fn dano(&self) -> f32 {
        if self.adr > 0.0 { self.adr } else { self.mata / self.rounds.max(1.0) * 108.0 }
    }
    /// Quanto as ações mexeram na chance de ganhar o round, em média por round. Um primeiro
    /// abate vale perto de 20% e um 1 contra 1, de 50%, como a HLTV descreve no Round Swing.
    fn balanco(&self) -> f32 {
        let r = self.rounds.max(1.0);
        let perde = |x: (f32, f32)| (x.1 - x.0).max(0.0);
        let resto = (self.mata - self.abre.0) - (self.morre - perde(self.abre));
        (0.10 * resto + 0.18 * (self.abre.0 - perde(self.abre)) + 0.02 * self.assiste + 0.28 * (self.x1.0 - perde(self.x1)) + 0.40 * self.x2.0 - 0.12 * perde(self.x2)) / r + 0.0006 * (self.dano() - 76.0)
    }
}

/// 0 FACEIT: só o quanto a pessoa mexeu na chance de ganhar, comparado com a sala.
/// 1 HLTV 3.0: as seis partes que a HLTV publica, contra a média de jogadores profissionais.
pub fn rating_de(modelo: u8, n: &Numeros, sala: Option<&Numeros>) -> f32 {
    let r = n.rounds.max(1.0);
    if n.mata + n.morre <= 0.0 { return 0.0 }
    if modelo == 0 {
        return (1.0 + 7.5 * (n.balanco() - sala.map_or(0.0, |s| s.balanco()))).clamp(0.05, 3.0);
    }
    let multi = n.duplas + n.triplas + n.quadras + n.aces;
    let uma = (n.mata - 2.0 * n.duplas - 3.0 * n.triplas - 4.0 * n.quadras - 5.0 * n.aces).max(0.0);
    let (com_abate, viveu) = (((uma + multi) / r).min(1.0), (1.0 - n.morre / r).clamp(0.0, 1.0));
    // KAST estimado: rounds com abate, assistência ou sobrevivência.
    let kast = 1.0 - (1.0 - com_abate) * (1.0 - viveu) * (1.0 - (n.assiste / r).min(0.9) * 0.85);
    let partes = [
        (0.20, n.mata / r / 0.68), (0.17, n.dano() / 76.0), (0.15, viveu / 0.335), (0.15, kast / 0.71),
        (0.11, (multi / r / 0.17).min(2.6)), (0.22, 1.0 + 9.0 * n.balanco()),
    ];
    partes.iter().map(|p| p.0 * p.1).sum::<f32>().clamp(0.05, 3.0)
}

pub fn rating(p: &Partida) -> f32 {
    let sala = p.detalhe.as_ref().map(|d| Numeros::ler(p.rounds, |k| d.sala.get(k).copied()));
    rating_de(MODELO.load(Relaxed), &Numeros::de(p), sala.as_ref().filter(|s| s.mata > 0.0))
}

// ------------------------------------------------------------- estatística

/// Chance de uma diferença não ser sorte, a partir de quantos desvios ela tem.
fn certeza_de(z: f32) -> f32 {
    1.0 / (1.0 + (-1.702 * z).exp())
}

/// Chance de a primeira taxa ser mesmo menor que a segunda: (vitórias, partidas) de cada lado.
/// Poucas partidas dão perto de 0,5, por mais feia que pareça a porcentagem.
pub fn pior_taxa(a: (f32, f32), b: (f32, f32)) -> f32 {
    if a.1 < 1.0 || b.1 < 1.0 { return 0.5 }
    let (p, q) = ((a.0 + 2.0) / (a.1 + 4.0), (b.0 + 2.0) / (b.1 + 4.0));
    certeza_de((q - p) / (p * (1.0 - p) / (a.1 + 4.0) + q * (1.0 - q) / (b.1 + 4.0)).sqrt())
}

/// O mesmo para médias, como o rating.
pub fn pior_media(a: &[f32], b: &[f32]) -> f32 {
    if a.len() < 3 || b.len() < 3 { return 0.5 }
    let m = |l: &[f32]| l.iter().sum::<f32>() / l.len() as f32;
    let e = desvio(a).powi(2) / (a.len() - 1) as f32 + desvio(b).powi(2) / (b.len() - 1) as f32;
    certeza_de((m(b) - m(a)) / e.sqrt().max(0.01))
}

fn ganhas(l: &[&Partida]) -> (f32, f32) {
    (l.iter().filter(|p| p.venceu).count() as f32, l.len() as f32)
}

pub fn apertada(p: &Partida) -> bool {
    p.placar.0.abs_diff(p.placar.1) <= 3
}

/// Média por round de um número do detalhe, só nas partidas que o têm.
pub fn por_round(l: &[Partida], k: &str) -> Option<f32> {
    let (a, b) = l.iter().filter_map(|p| Some((det(p, k)?, p.rounds))).fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
    (b > 0.0).then(|| a / b)
}

pub fn resumir<'a>(l: impl IntoIterator<Item = &'a Partida>) -> Resumo {
    let l: Vec<_> = l.into_iter().collect();
    if l.is_empty() {
        return Resumo::default();
    }
    let soma = |f: &dyn Fn(&Partida) -> f32| l.iter().map(|p| f(p)).sum::<f32>();
    let (n, rounds, mata) = (l.len() as f32, soma(&|p| p.rounds).max(1.0), soma(&|p| p.mata));
    // Média por round pesa pela duração: 24 rounds valem mais que 13.
    let (dano, com) = l.iter().filter_map(|p| Some((p.adr? * p.rounds, p.rounds))).fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
    Resumo {
        n: l.len(),
        vitorias: 100.0 * soma(&|p| p.venceu as u8 as f32) / n,
        rating: soma(&|p| rating(p) * p.rounds) / rounds,
        kd: mata / soma(&|p| p.morre).max(1.0),
        kr: mata / rounds,
        dr: soma(&|p| p.morre) / rounds,
        adr: (com > 0.0).then(|| dano / com),
        hs: if mata > 0.0 { soma(&|p| p.hs * p.mata) / mata } else { 0.0 },
        multi: 10.0 * soma(&|p| p.duplas + p.triplas + p.quadras + p.aces) / rounds,
        assist: soma(&|p| p.assiste) / rounds,
    }
}

pub fn agrupar<K: PartialEq>(l: &[Partida], chave: impl Fn(&Partida) -> K) -> Vec<(K, Resumo)> {
    let mut g: Vec<(K, Vec<&Partida>)> = vec![];
    for p in l {
        let k = chave(p);
        match g.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1.push(p),
            None => g.push((k, vec![p])),
        }
    }
    let mut g: Vec<_> = g.into_iter().map(|(k, v)| (k, resumir(v))).collect();
    g.sort_by(|a, b| b.1.n.cmp(&a.1.n));
    g
}

/// Ordem da partida na jogatina e resultado da anterior. Mais de duas horas entre o fim de
/// uma e o fim da outra começa outra jogatina.
fn contexto(l: &[Partida]) -> Vec<(usize, Option<bool>)> {
    let mut r = vec![(1, None); l.len()];
    for i in (0..l.len().saturating_sub(1)).rev() {
        if l[i].fim.saturating_sub(l[i + 1].fim) < 2 * 3600 {
            r[i] = (r[i + 1].0 + 1, Some(l[i + 1].venceu));
        }
    }
    r
}

// ------------------------------------------------------------- comparação

/// Uma medida do jogador ao lado da mesma medida nos outros nove da sala.
#[derive(Clone, Debug, PartialEq)]
pub struct Contra {
    pub nome: &'static str,
    pub eu: f32,
    pub sala: f32,
    pub casas: usize,
    pub sufixo: &'static str,
    /// Menos é melhor (mortes por round)
    pub inverso: bool,
}

impl Contra {
    /// Quanto melhor que a sala, em fração. Negativo é pior.
    pub fn folga(&self) -> f32 {
        let d = self.eu / self.sala.max(0.001) - 1.0;
        if self.inverso { -d } else { d }
    }
}

fn media(v: impl Iterator<Item = f32>) -> Option<f32> {
    let (s, n) = v.fold((0.0, 0), |a, x| (a.0 + x, a.1 + 1));
    (n > 0).then(|| s / n as f32)
}

/// Só as partidas com detalhe. Cada par vem da mesma partida, então a comparação é justa.
pub fn contra_a_sala(l: &[Partida]) -> Vec<Contra> {
    let d: Vec<_> = l.iter().filter_map(|p| Some((p, p.detalhe.as_ref()?))).collect();
    let mut r = vec![];
    if d.is_empty() {
        return r;
    }
    let rounds: f32 = d.iter().map(|x| x.0.rounds).sum::<f32>().max(1.0);
    // Campo somado na partida e dividido pelos rounds (vezes `por`).
    let mut por_round = |nome, campo: &str, por: f32, casas, sufixo, inverso| {
        let c: Vec<_> = d.iter().filter_map(|(_, x)| Some((*x.eu.get(campo)?, *x.sala.get(campo)?))).collect();
        if c.len() == d.len() || c.len() >= 5 {
            let r2 = if c.len() == d.len() { rounds } else { rounds * c.len() as f32 / d.len() as f32 };
            let (eu, sala) = c.iter().fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
            if sala > 0.0 {
                r.push(Contra { nome, eu: eu * por / r2, sala: sala * por / r2, casas, sufixo, inverso });
            }
        }
    };
    por_round("Abates por round", "Kills", 1.0, 2, "", false);
    por_round("Mortes por round", "Deaths", 1.0, 2, "", true);
    por_round("Assistências por round", "Assists", 1.0, 2, "", false);
    por_round("Dano de granada por round", "Utility Damage", 1.0, 1, "", false);
    por_round("Inimigos cegados por round", "Enemies Flashed", 1.0, 2, "", false);
    por_round("Primeiros abates a cada 10 rounds", "First Kills", 10.0, 1, "", false);
    for (nome, campo, casas, sufixo) in [("ADR", "ADR", 0, ""), ("Headshot", "Headshots %", 0, "%")] {
        if let (Some(eu), Some(sala)) = (media(d.iter().filter_map(|x| x.1.eu.get(campo).copied())), media(d.iter().filter_map(|x| x.1.sala.get(campo).copied())))
            && sala > 0.0
        {
            r.insert(r.len().min(1), Contra { nome, eu, sala, casas, sufixo, inverso: false });
        }
    }
    r
}

/// Vencidos e disputados, somando os detalhes de cada partida.
fn duelos(l: &[Partida], ganhos: &[&str], total: &[&str]) -> Option<(f32, f32)> {
    let soma = |nomes: &[&str]| l.iter().filter_map(|p| p.detalhe.as_ref()).filter_map(|d| nomes.iter().find_map(|n| d.eu.get(*n))).sum::<f32>();
    let t = soma(total);
    (t > 0.0).then(|| (soma(ganhos), t))
}

pub fn entradas(l: &[Partida]) -> Option<(f32, f32)> {
    duelos(l, &["Entry Wins"], &["Entry Count"])
}
pub fn um_contra_um(l: &[Partida]) -> Option<(f32, f32)> {
    duelos(l, &["1v1Wins", "1v1 Wins"], &["1v1Count", "1v1 Count"])
}

// ------------------------------------------------------------ o que treinar

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Certeza {
    Sinal,
    Provavel,
    Firme,
}

impl Certeza {
    pub fn nome(self) -> &'static str {
        match self { Certeza::Sinal => "primeiro sinal", Certeza::Provavel => "provável", Certeza::Firme => "bem sustentado" }
    }
    fn de(n: usize) -> Certeza {
        match n { 0..=5 => Certeza::Sinal, 6..=19 => Certeza::Provavel, _ => Certeza::Firme }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ponto {
    /// Para acompanhar no treino: ver `treino::medir`
    pub id: String,
    /// De onde sai e aonde quer chegar. Iguais quando o ponto não tem número.
    pub de: f32,
    pub ate: f32,
    pub titulo: String,
    /// O número que sustenta a frase
    pub prova: String,
    pub dica: &'static str,
    pub meta: String,
    pub certeza: Certeza,
    /// Quanto isso custa: ordena a lista
    pub peso: f32,
}

fn v(x: f32, casas: usize) -> String {
    format!("{x:.casas$}")
}
fn partidas(n: usize) -> String {
    format!("{n} {}", if n == 1 { "partida" } else { "partidas" })
}

pub fn desvio(l: &[f32]) -> f32 {
    let m = l.iter().sum::<f32>() / l.len().max(1) as f32;
    (l.iter().map(|x| (x - m).powi(2)).sum::<f32>() / l.len().max(1) as f32).sqrt()
}

/// Fraquezas de um conjunto de partidas, da que mais custa para a que menos custa.
/// `tudo` completa o que faltar ao trecho, como uma derrota para comparar.
pub fn melhorar(l: &[Partida], tudo: &[Partida]) -> Vec<Ponto> {
    let mut r: Vec<Ponto> = vec![];
    if l.len() < 3 {
        return r;
    }
    let n = l.len();
    let g = resumir(l);
    let separa = |v: bool| {
        let a: Vec<_> = l.iter().filter(|p| p.venceu == v).collect();
        if a.len() >= 2 { a } else { tudo.iter().filter(|p| p.venceu == v).collect() }
    };
    let (vit, der) = (separa(true), separa(false));
    let (gv, gd) = (resumir(vit.iter().copied()), resumir(der.iter().copied()));
    let par = vit.len().min(der.len());

    // Sobreviver: a diferença mais comum entre ganhar e perder
    if par >= 2 && gd.dr > gv.dr * 1.06 {
        r.push(Ponto {
            id: "mortes".into(), de: g.dr, ate: (gv.dr).min(g.dr * 0.95),
            titulo: "Morrer menos quando o jogo aperta".into(),
            prova: format!("Você morre {} vez por round nas derrotas e {} nas vitórias.", v(gd.dr, 2), v(gv.dr, 2)),
            dica: "Depois de matar, troque de posição antes de abrir de novo. Em desvantagem numérica, espere um companheiro em vez de buscar o próximo duelo sozinho.",
            meta: format!("Ficar em até {} mortes por round, o que você já faz quando ganha.", v(gv.dr, 2)),
            certeza: Certeza::de(par * 2), peso: (gd.dr / gv.dr - 1.0) * 3.0,
        });
    }
    // Regularidade
    let notas: Vec<f32> = l.iter().map(rating).collect();
    let (dp, apagadas) = (desvio(&notas), l.iter().filter(|p| p.mata < p.morre).count());
    if dp > 0.27 || apagadas * 4 >= n {
        let pior = l.iter().min_by(|a, b| rating(a).total_cmp(&rating(b))).unwrap();
        r.push(Ponto {
            id: "oscila".into(), de: dp, ate: (dp * 0.75).max(0.18),
            titulo: "Oscilar menos de uma partida para outra".into(),
            prova: format!("Seu rating foi de {} a {}. {} com mais mortes que abates, a pior na {}.",
                v(rating(pior), 2), v(notas.iter().copied().fold(0.0, f32::max), 2), partidas(apagadas), capitular(&pior.mapa)),
            dica: "Aqueça sempre igual antes da primeira: 10 minutos de mata-mata só com AK e 5 de controle de recuo. Em dia ruim, jogue de apoio até acertar os primeiros duelos.",
            meta: "Nenhuma das próximas 5 partidas abaixo de 0.85 de rating.".into(),
            certeza: Certeza::de(n), peso: dp + apagadas as f32 / n as f32,
        });
    }
    // Headshot: contra a sala, ou contra as próprias vitórias
    let sala = contra_a_sala(l);
    let da_sala = |nome: &str| sala.iter().find(|c| c.nome == nome);
    let hs_sala = da_sala("Headshot").map(|c| c.sala);
    if hs_sala.is_some_and(|s| g.hs < s - 3.0) || (hs_sala.is_none() && g.hs < 42.0) {
        r.push(Ponto {
            id: "hs".into(), de: g.hs, ate: (g.hs + 6.0).min(hs_sala.unwrap_or(50.0).max(g.hs + 3.0)),
            titulo: "Subir a altura da mira".into(),
            prova: match hs_sala {
                Some(s) => format!("{}% dos seus abates são de cabeça. A média dos outros da sala é {}%.", v(g.hs, 0), v(s, 0)),
                None => format!("{}% dos seus abates são de cabeça.", v(g.hs, 0)),
            },
            dica: "Ande com a mira na altura da cabeça e já colada na quina de onde o inimigo sai. Se você joga muito de AWP, esse número cai naturalmente: ignore este ponto.",
            meta: format!("Chegar a {}% nas próximas 10 partidas.", v((g.hs + 6.0).min(hs_sala.unwrap_or(50.0).max(g.hs + 3.0)), 0)),
            certeza: Certeza::de(n), peso: (hs_sala.unwrap_or(46.0) - g.hs).max(3.0) / 30.0,
        });
    }
    // Dano nas derrotas
    if let (Some(a), Some(b)) = (gv.adr, gd.adr) && par >= 2 && b < a * 0.9 {
        r.push(Ponto {
            id: "dano".into(), de: b, ate: (a + b) / 2.0,
            titulo: "Causar dano mesmo perdendo".into(),
            prova: format!("Sua ADR cai de {} nas vitórias para {} nas derrotas.", v(a, 0), v(b, 0)),
            dica: "Em round fraco de compra, jogue para trocar: granada antes de abrir e dois jogadores no mesmo ângulo. Dano que não mata também decide o round seguinte.",
            meta: format!("ADR acima de {} também quando o time estiver atrás.", v((a + b) / 2.0, 0)),
            certeza: Certeza::de(par * 2), peso: (a / b - 1.0) * 2.0,
        });
    }
    // Utilitárias, comparadas com a sala
    if let Some(c) = da_sala("Dano de granada por round") && c.folga() < -0.12 {
        r.push(Ponto {
            id: "granada".into(), de: c.eu, ate: c.sala,
            titulo: "Usar mais granada".into(),
            prova: format!("Suas granadas causam {} de dano por round. A média da sala é {}.", v(c.eu, 1), v(c.sala, 1)),
            dica: "Decore uma HE e uma molotov por bomb no mapa que você mais joga e use em todo round comprado. Terminar o round com granada no bolso é dinheiro parado.",
            meta: format!("Passar de {} por round.", v(c.sala, 1)),
            certeza: Certeza::de(n), peso: -c.folga() * 0.8,
        });
    }
    if let Some(c) = da_sala("Inimigos cegados por round") && c.folga() < -0.15 {
        r.push(Ponto {
            id: "cega".into(), de: c.eu, ate: c.sala,
            titulo: "Cegar antes de entrar".into(),
            prova: format!("Você cega {} inimigos por round. A média da sala é {}.", v(c.eu, 2), v(c.sala, 2)),
            dica: "Aprenda duas flashes que estouram por cima da parede em cada entrada e avise o time antes de jogar.",
            meta: format!("Chegar a {} por round.", v(c.sala, 2)),
            certeza: Certeza::de(n), peso: -c.folga() * 0.6,
        });
    }
    // Primeiro duelo
    if let Some((w, t)) = entradas(l) && t >= 6.0 && w / t < 0.5 {
        r.push(Ponto {
            id: "abre".into(), de: 100.0 * w / t, ate: 50.0,
            titulo: "Escolher melhor o primeiro duelo".into(),
            prova: format!("Você venceu {} de {} primeiros duelos ({}%).", v(w, 0), v(t, 0), v(100.0 * w / t, 0)),
            dica: "Só abra com flash do time ou com informação. Sem isso, segure o ângulo e deixe o inimigo vir.",
            meta: "Vencer pelo menos metade dos primeiros duelos.".into(),
            certeza: Certeza::de(t as usize / 2), peso: 0.5 - w / t + 0.2,
        });
    }
    if let Some((w, t)) = um_contra_um(l) && t >= 4.0 && w / t < 0.5 {
        r.push(Ponto {
            id: "x1".into(), de: 100.0 * w / t, ate: 50.0,
            titulo: "Fechar o 1 contra 1".into(),
            prova: format!("Você venceu {} de {}.", v(w, 0), v(t, 0)),
            dica: "Use o tempo a seu favor: quem precisa agir é quem não tem o objetivo. Pare de correr, ouça e force o outro a aparecer.",
            meta: "Ganhar metade das próximas 10 situações de 1 contra 1.".into(),
            certeza: Certeza::de(t as usize), peso: 0.5 - w / t + 0.1,
        });
    }
    // Mapas: só quando a diferença não é efeito de jogar mais um que os outros
    let ms = mapas(l);
    if let Some(x) = ms.iter().filter(|m| m.veto == Veto::Vete).max_by(|a, b| a.certeza.total_cmp(&b.certeza)) {
        let resto = resumir(l.iter().filter(|p| p.mapa != x.mapa));
        r.push(Ponto {
            id: format!("mapa:{}", x.mapa), de: x.r.vitorias, ate: 50.0f32.max(x.r.vitorias + 15.0),
            titulo: format!("Acertar a {}", capitular(&x.mapa)),
            prova: format!("{}% de vitória e rating de {} em {}. Nos outros mapas, {}% e {}.", v(x.r.vitorias, 0), v(x.r.rating, 2), partidas(x.r.n), v(resto.vitorias, 0), v(resto.rating, 2)),
            dica: "Reveja uma derrota nesse mapa e anote onde você morreu primeiro em cada round. Se um lugar se repetir três vezes, é dele que você precisa cuidar.",
            meta: format!("Vencer 3 das próximas 5 na {}, ou vetar o mapa por um tempo.", capitular(&x.mapa)),
            certeza: Certeza::de(x.r.n), peso: (resto.vitorias - x.r.vitorias) / 100.0 + 0.1,
        });
    }
    if let Some(x) = ms.first().filter(|m| n >= 12 && m.r.n * 3 >= n * 2) {
        r.push(Ponto {
            id: "leque".into(), de: 0.0, ate: 0.0,
            titulo: "Abrir o leque de mapas".into(),
            prova: format!("{} das suas {} foram na {}.", x.r.n, partidas(n), capitular(&x.mapa)),
            dica: "Quem só joga um mapa perde o veto. Escolha um segundo mapa e jogue nele uma vez por dia.",
            meta: "Ter dois mapas com 8 partidas ou mais.".into(),
            certeza: Certeza::Firme, peso: 0.12,
        });
    }
    // Jogos apertados
    let (perto, folgados): (Vec<&Partida>, Vec<&Partida>) = l.iter().partition(|p| apertada(p));
    let (ap, longe) = (resumir(perto.iter().copied()), resumir(folgados.iter().copied()));
    if ap.n >= 3 && ap.vitorias < 50.0 && pior_taxa(ganhas(&perto), ganhas(&folgados)) >= 0.85 {
        r.push(Ponto {
            id: "apertado".into(), de: ap.vitorias, ate: 50.0f32.max(ap.vitorias + 10.0),
            titulo: "Decidir jogo apertado".into(),
            prova: format!("{}% de vitória quando a diferença é de até 3 rounds, contra {}% nos outros.", v(ap.vitorias, 0), v(longe.vitorias, 0)),
            dica: "Nos últimos rounds, combine a compra e uma jogada simples que o time já conhece. Guarde uma pausa para quando perder dois seguidos.",
            meta: "Ganhar metade das próximas decididas por até 3 rounds.".into(),
            certeza: Certeza::de(ap.n), peso: (longe.vitorias - ap.vitorias) / 130.0,
        });
    }
    // Cansaço e cabeça quente
    let c = contexto(l);
    let ordem = |f: &dyn Fn(usize) -> bool| resumir(l.iter().zip(&c).filter(|x| f(x.1.0)).map(|x| x.0));
    let (cedo, tarde) = (ordem(&|o| o <= 2), ordem(&|o| o >= 3));
    let notas_de = |f: &dyn Fn(&(usize, Option<bool>)) -> bool| l.iter().zip(&c).filter(|x| f(x.1)).map(|x| rating(x.0)).collect::<Vec<_>>();
    if tarde.rating < cedo.rating - 0.08 && pior_media(&notas_de(&|o| o.0 >= 3), &notas_de(&|o| o.0 <= 2)) >= 0.8 {
        r.push(Ponto {
            id: "cansaco".into(), de: 0.0, ate: 0.0,
            titulo: "Parar antes de cansar".into(),
            prova: format!("Rating de {} nas duas primeiras da jogatina e {} da terceira em diante.", v(cedo.rating, 2), v(tarde.rating, 2)),
            dica: "Levante por 10 minutos depois da segunda partida. Se perder duas seguidas, encerre o dia.",
            meta: "No máximo 3 partidas seguidas.".into(),
            certeza: Certeza::de(tarde.n), peso: cedo.rating - tarde.rating,
        });
    }
    let apos = |v: bool| resumir(l.iter().zip(&c).filter(|x| x.1.1 == Some(v)).map(|x| x.0));
    let (dv, dd) = (apos(true), apos(false));
    if dd.rating < g.rating - 0.1 && (dv.n == 0 || dd.rating < dv.rating) && pior_media(&notas_de(&|o| o.1 == Some(false)), &notas_de(&|o| o.1 != Some(false))) >= 0.8 {
        r.push(Ponto {
            id: "emenda".into(), de: 0.0, ate: 0.0,
            titulo: "Não emendar depois de perder".into(),
            prova: format!("Rating de {} logo depois de uma derrota, contra {} no geral.", v(dd.rating, 2), v(g.rating, 2)),
            dica: "Espere 15 minutos antes de procurar outra. Use o tempo para ver um round que você perdeu.",
            meta: "Uma pausa depois de cada derrota nesta semana.".into(),
            certeza: Certeza::de(dd.n), peso: g.rating - dd.rating,
        });
    }
    // Queda recente
    let resto = &tudo[n.min(tudo.len())..];
    if resto.len() >= 5 {
        let o = resumir(resto);
        if g.rating < o.rating * 0.93 {
            r.push(Ponto {
            id: "forma".into(), de: g.rating, ate: o.rating,
                titulo: "Recuperar sua forma".into(),
                prova: format!("Rating de {} nestas {}, contra {} nas {} anteriores.", v(g.rating, 2), partidas(n), v(o.rating, 2), o.n),
                dica: "Volte ao básico por três dias: um mapa só, a arma que você domina e aquecimento antes da primeira.",
                meta: format!("Voltar a {} de rating.", v(o.rating, 2)),
                certeza: Certeza::de(n), peso: o.rating / g.rating.max(0.1) - 1.0,
            });
        }
    }
    r.sort_by(|a, b| b.peso.total_cmp(&a.peso));
    r
}

/// O que já funciona. Mesma régua das fraquezas.
pub fn fortes(l: &[Partida]) -> Vec<(String, String)> {
    let mut r: Vec<(f32, String, String)> = vec![];
    if l.len() < 3 {
        return vec![];
    }
    let g = resumir(l);
    if g.rating >= 1.1 {
        r.push((g.rating - 0.6, "Você puxa o time".into(), format!("Rating de {} em {}. A média é 1.00.", v(g.rating, 2), partidas(g.n))));
    }
    for c in contra_a_sala(l).iter().filter(|c| c.folga() > 0.1) {
        r.push((c.folga(), format!("{} acima da sala", c.nome), format!("{}{s}, contra {}{s} dos outros nove.", v(c.eu, c.casas), v(c.sala, c.casas), s = c.sufixo)));
    }
    let perdidas = resumir(l.iter().filter(|p| !p.venceu));
    if perdidas.n >= 2 && perdidas.rating >= 1.0 {
        r.push((0.35, "Joga bem até quando perde".into(), format!("Rating de {} nas {} derrotas. O resultado não veio, mas você apareceu.", v(perdidas.rating, 2), perdidas.n)));
    }
    if let Some((m, x)) = mapas(l).into_iter().filter(|m| m.veto == Veto::Jogue).max_by(|a, b| a.ajustada.total_cmp(&b.ajustada)).map(|m| (m.mapa, m.r)) {
        r.push((0.3 + (x.vitorias - 50.0) / 150.0, format!("{} rende para você", capitular(&m)), format!("{}% de vitória e rating {} em {}.", v(x.vitorias, 0), v(x.rating, 2), partidas(x.n))));
    }
    let perto = resumir(l.iter().filter(|p| apertada(p)));
    if perto.n >= 3 && perto.vitorias >= 60.0 {
        r.push((0.3, "Fecha jogo apertado".into(), format!("{}% de vitória em {} decididas por até 3 rounds.", v(perto.vitorias, 0), partidas(perto.n))));
    }
    if let Some((w, t)) = entradas(l).filter(|e| e.1 >= 6.0 && e.0 / e.1 >= 0.55) {
        r.push((0.3, "Abre bem o round".into(), format!("Venceu {} de {} primeiros duelos.", v(w, 0), v(t, 0))));
    }
    if g.multi >= 2.0 {
        r.push((g.multi / 10.0, "Mata em sequência".into(), format!("{} rounds com dois abates ou mais a cada 10.", v(g.multi, 1))));
    }
    r.sort_by(|a, b| b.0.total_cmp(&a.0));
    r.into_iter().take(4).map(|x| (x.1, x.2)).collect()
}

// ----------------------------------------------------------------- recortes

pub const PERIODOS: [&str; 4] = ["Madrugada", "Manhã", "Tarde", "Noite"];

#[derive(Clone, Debug, Default)]
pub struct Recortes {
    pub ordem: Vec<(String, Resumo)>,
    pub depois: Vec<(String, Resumo)>,
    pub horas: Vec<(String, Resumo)>,
    pub semana: Vec<(String, Resumo)>,
    pub placar: Vec<(String, Resumo)>,
}

pub fn recortar(l: &[Partida]) -> Recortes {
    let c = contexto(l);
    let por = |nomes: &[&str], qual: &dyn Fn(usize) -> Option<usize>| -> Vec<(String, Resumo)> {
        nomes.iter().enumerate()
            .map(|(k, n)| (n.to_string(), resumir(l.iter().enumerate().filter(|(i, _)| qual(*i) == Some(k)).map(|x| x.1))))
            .filter(|x| x.1.n > 0).collect()
    };
    Recortes {
        ordem: por(&["1ª do dia", "2ª", "3ª em diante"], &|i| Some(c[i].0.min(3) - 1)),
        depois: por(&["Depois de vencer", "Depois de perder"], &|i| c[i].1.map(|v| !v as usize)),
        horas: por(&PERIODOS, &|i| Some(win::data_local(l[i].fim).3 as usize / 6)),
        semana: por(&["Segunda a quinta", "Sexta a domingo"], &|i| {
            // 1970 começou numa quinta. O deslocamento de fuso já vem de data_local.
            let (a, m, d, ..) = win::data_local(l[i].fim);
            let dia = win::unix_local(a as i64, m as i64, d as i64, 12, 0, 0)? / 86400;
            Some(((dia + 3) % 7 >= 4) as usize)
        }),
        placar: por(&["Decididas por até 3 rounds", "Com folga"], &|i| Some((l[i].placar.0.abs_diff(l[i].placar.1) > 3) as usize)),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recordes {
    pub melhor: Option<usize>,
    pub mais_mortes: Option<usize>,
    pub mais_dano: Option<usize>,
    pub sequencia: usize,
    pub agora: i32,
    pub aces: f32,
    pub quadras: f32,
    pub triplas: f32,
}

/// Índices apontam para `l`, da mais nova para a mais antiga.
pub fn recordes(l: &[Partida]) -> Recordes {
    let maior = |f: &dyn Fn(&Partida) -> f32| (0..l.len()).max_by(|a, b| f(&l[*a]).total_cmp(&f(&l[*b])));
    let (mut s, mut m) = (0, 0);
    for p in l {
        s = if p.venceu { s + 1 } else { 0 };
        m = m.max(s);
    }
    let agora = l.first().map_or(0, |p| {
        let n = l.iter().take_while(|x| x.venceu == p.venceu).count() as i32;
        if p.venceu { n } else { -n }
    });
    Recordes {
        melhor: maior(&rating), mais_mortes: maior(&|p| p.mata), mais_dano: maior(&|p| p.adr.unwrap_or(0.0)),
        sequencia: m, agora,
        aces: l.iter().map(|p| p.aces).sum(), quadras: l.iter().map(|p| p.quadras).sum(), triplas: l.iter().map(|p| p.triplas).sum(),
    }
}

// ------------------------------------------------------------------ mapas

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Veto {
    Jogue,
    Vete,
    /// Menos de cinco partidas: a porcentagem ainda não quer dizer nada
    Pouco,
    Nada,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoMapa {
    pub mapa: String,
    pub r: Resumo,
    /// Porcentagem de vitória puxada para a média geral enquanto há poucas partidas
    pub ajustada: f32,
    pub veto: Veto,
    /// Chance de o mapa ser mesmo pior que os outros
    pub certeza: f32,
}

/// Compara cada mapa com todos os outros juntos, descontando a quantidade de partidas. Jogar
/// muito um mapa não o torna fraco: só vira "vete" se o rating também cair nele.
pub fn mapas(l: &[Partida]) -> Vec<DoMapa> {
    let geral = resumir(l).vitorias;
    agrupar(l, |p| p.mapa.clone()).into_iter().map(|(mapa, r)| {
        let (aqui, fora): (Vec<&Partida>, Vec<&Partida>) = l.iter().partition(|p| p.mapa == mapa);
        let notas = |v: &[&Partida]| v.iter().map(|p| rating(p)).collect::<Vec<_>>();
        let (vence, joga) = (pior_taxa(ganhas(&aqui), ganhas(&fora)), pior_media(&notas(&aqui), &notas(&fora)));
        let veto = if aqui.len() < 5 { Veto::Pouco } else if fora.len() < 5 { Veto::Nada }
            else if vence >= 0.9 && joga >= 0.65 { Veto::Vete } else if vence <= 0.15 && joga <= 0.5 { Veto::Jogue } else { Veto::Nada };
        const PESO: f32 = 8.0;
        let n = r.n as f32;
        DoMapa { ajustada: (r.vitorias * n + geral * PESO) / (n + PESO), veto, certeza: vence * 0.5 + joga * 0.5, mapa, r }
    }).collect()
}

/// O que dá para concluir dos mapas, em uma ou duas frases.
pub fn leitura_dos_mapas(l: &[Partida]) -> String {
    let m = mapas(l);
    let Some(t) = m.first().filter(|_| l.len() >= 3) else { return String::new() };
    let nome = capitular(&t.mapa);
    if m.len() == 1 { return format!("Todas as partidas foram na {nome}: ainda não há com o que comparar.") }
    let resto = resumir(l.iter().filter(|p| p.mapa != t.mapa));
    let (vete, jogue): (Vec<_>, Vec<_>) = (m.iter().filter(|x| x.veto == Veto::Vete).collect(), m.iter().filter(|x| x.veto == Veto::Jogue).collect());
    if let Some(x) = vete.first() {
        return format!("{} rende menos: {} de rating contra {} nos outros, em {}.", capitular(&x.mapa), v(x.r.rating, 2), v(resumir(l.iter().filter(|p| p.mapa != x.mapa)).rating, 2), partidas(x.r.n));
    }
    if t.r.n * 5 >= l.len() * 2 && m[1..].iter().all(|x| x.veto == Veto::Pouco) {
        let igual = if (t.r.rating - resto.rating).abs() < 0.08 { format!(" Seu rating é parecido: {} nela e {} fora dela.", v(t.r.rating, 2), v(resto.rating, 2)) } else { format!(" Seu rating é {} nela e {} fora dela.", v(t.r.rating, 2), v(resto.rating, 2)) };
        return format!("{nome} tem {} das {}. Os outros têm poucas em cada, então a porcentagem deles ainda engana.{igual}", t.r.n, partidas(l.len()));
    }
    if let Some(x) = jogue.first() { return format!("{} é onde você mais rende. Nos outros não há diferença clara.", capitular(&x.mapa)) }
    "Nenhum mapa se destaca, para o bem ou para o mal.".into()
}

/// O que separa as vitórias das derrotas desta pessoa: divide as partidas pela mediana de cada
/// medida e compara quanto ela ganha dos dois lados.
pub fn pesam(l: &[Partida]) -> Vec<(String, String)> {
    if l.len() < 12 { return vec![] }
    let nomes = [
        ("K/D", "Abater mais do que morre", 2, "com K/D de {} ou mais"), ("ADR", "Dano", 0, "com ADR de {} ou mais"), ("Headshot", "Mira na cabeça", 0, "com {} ou mais de headshot"),
        ("Primeiros duelos", "Ganhar o primeiro duelo", 0, "ganhando {} ou mais dos primeiros duelos"), ("Dano de granada", "Granada", 1, "com {} ou mais de dano de granada por round"),
        ("Mortes / round", "Ficar vivo", 2, "morrendo menos de {} vez por round"), ("Rounds com 2+", "Abater em sequência", 0, "abatendo dois ou mais em {} dos rounds"), ("Cegados / round", "Cegar o inimigo", 2, "cegando {} ou mais por round"),
    ];
    let mut r: Vec<(f32, String, String)> = GERAL.iter().filter_map(|c| {
        let (_, titulo, casas, frase) = nomes.iter().find(|n| n.0 == c.0)?;
        let mut x: Vec<(f32, &Partida)> = l.iter().filter_map(|p| { let (a, b) = c.5(p)?; (b > 0.0).then(|| (c.1 * a / b, p)) }).collect();
        if x.len() < 12 { return None }
        x.sort_by(|a, b| a.0.total_cmp(&b.0));
        let meio = x[x.len() / 2].0;
        let (alto, baixo): (Vec<_>, Vec<_>) = x.iter().partition(|y| y.0 >= meio);
        let lado = |v: &[&(f32, &Partida)]| ganhas(&v.iter().map(|y| y.1).collect::<Vec<_>>());
        let (a, b) = (lado(&alto), lado(&baixo));
        let (bom, ruim) = if c.4 { (b, a) } else { (a, b) };
        if bom.1 < 4.0 || ruim.1 < 4.0 { return None }
        let certo = pior_taxa(ruim, bom);
        let pc = |t: (f32, f32)| v(100.0 * t.0 / t.1, 0);
        let corte = format!("{}{}", v(meio, *casas), c.3);
        let texto = format!("{}% de vitória {}; {}% {} disso.", pc(bom), frase.replace("{}", &corte), pc(ruim), if c.4 { "acima" } else { "abaixo" });
        (certo >= 0.85).then(|| (certo, titulo.to_string(), texto))
    }).collect();
    r.sort_by(|a, b| b.0.total_cmp(&a.0));
    r.into_iter().take(3).map(|x| (x.1, x.2)).collect()
}

pub const MEDIDAS: [&str; 6] = ["Rating", "K/D", "ADR", "HS", "Mortes / round", "Multiabates"];

pub fn medida(p: &Partida, qual: usize) -> Option<f32> {
    let r = resumir([p]);
    Some(match qual { 0 => r.rating, 1 => r.kd, 2 => p.adr?, 3 => p.hs, 4 => r.dr, _ => r.multi })
}

// ------------------------------------------------------------------ painel

/// Um card do painel: o valor, as últimas 10 e como as partidas se espalham.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrica {
    pub nome: &'static str,
    pub valor: f32,
    pub dez: Option<f32>,
    pub casas: usize,
    pub sufixo: &'static str,
    pub inverso: bool,
    /// Altura de cada coluna do histograma, de 0 a 1
    pub barras: Vec<f32>,
    /// Coluna em que a média cai
    pub alvo: usize,
    /// Onde ficam a média e as últimas 10 no eixo, de 0 a 1
    pub media_x: f32,
    pub dez_x: Option<f32>,
}

pub const COLUNAS: usize = 14;

/// Nome, multiplicador, casas, sufixo, menos é melhor, e a conta da partida em (parte, todo).
/// Somar as partes e os todos antes de dividir dá a cada partida o peso certo.
type Conta = (&'static str, f32, usize, &'static str, bool, fn(&Partida) -> Option<(f32, f32)>);

fn det(p: &Partida, k: &str) -> Option<f32> {
    p.detalhe.as_ref()?.eu.get(k).copied()
}

const KD: Conta = ("K/D", 1.0, 2, "", false, |p| Some((p.mata, p.morre)));
const HS: Conta = ("Headshot", 100.0, 1, "%", false, |p| Some((p.hs / 100.0 * p.mata, p.mata)));
const KR: Conta = ("Abates / round", 1.0, 2, "", false, |p| Some((p.mata, p.rounds)));
const ABRE: Conta = ("Primeiros duelos", 100.0, 0, "%", false, |p| Some((det(p, "Entry Wins")?, det(p, "Entry Count")?)));
const MULTI: Conta = ("Rounds com 2+", 100.0, 1, "%", false, |p| Some((p.duplas + p.triplas + p.quadras + p.aces, p.rounds)));

/// Os seis primeiros ficam à vista no painel; os outros abrem com um clique.
pub const GERAL: [Conta; 12] = [
    KD,
    ("ADR", 1.0, 1, "", false, |p| Some((p.adr? * p.rounds, p.rounds))),
    HS,
    ("Sobrevivência", 100.0, 1, "%", false, |p| Some(((p.rounds - p.morre).max(0.0), p.rounds))),
    ABRE,
    ("Dano de granada", 1.0, 1, "", false, |p| Some((det(p, "Utility Damage")?, p.rounds))),
    KR,
    ("Mortes / round", 1.0, 2, "", true, |p| Some((p.morre, p.rounds))),
    MULTI,
    ("Assistências / round", 1.0, 2, "", false, |p| Some((p.assiste, p.rounds))),
    ("MVPs / round", 1.0, 2, "", false, |p| Some((det(p, "MVPs")?, p.rounds))),
    ("Cegados / round", 1.0, 2, "", false, |p| Some((det(p, "Enemies Flashed")?, p.rounds))),
];

pub const AIM: [Conta; 12] = [
    HS,
    ("Headshots / round", 1.0, 2, "", false, |p| Some((p.hs / 100.0 * p.mata, p.rounds))),
    KR,
    ("Dano por abate", 1.0, 0, "", true, |p| Some((p.adr? * p.rounds, p.mata))),
    ABRE,
    ("Duelos / round", 1.0, 2, "", false, |p| Some((det(p, "Entry Count")?, p.rounds))),
    MULTI,
    ("Rounds com 3+", 100.0, 1, "%", false, |p| Some((p.triplas + p.quadras + p.aces, p.rounds))),
    ("1 contra 1", 100.0, 0, "%", false, |p| Some((det(p, "1v1Wins")?, det(p, "1v1Count")?))),
    ("1 contra 2", 100.0, 0, "%", false, |p| Some((det(p, "1v2Wins")?, det(p, "1v2Count")?))),
    ("Pistola / round", 1.0, 2, "", false, |p| Some((det(p, "Pistol Kills")?, p.rounds))),
    ("Abates de sniper", 100.0, 0, "%", false, |p| Some((det(p, "Sniper Kills")?, p.mata))),
];

fn juntar(l: &[Partida], c: &Conta) -> Option<f32> {
    let (a, b) = l.iter().filter_map(c.5).fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
    (b > 0.0).then(|| c.1 * a / b)
}

/// `None` onde a FACEIT não deu o dado em nenhuma partida.
pub fn metricas(l: &[Partida], contas: &[Conta]) -> Vec<(&'static str, Option<Metrica>)> {
    contas.iter().map(|c| (c.0, metrica(l, c))).collect()
}

fn metrica(l: &[Partida], c: &Conta) -> Option<Metrica> {
    let valor = juntar(l, c)?;
    let dez = (l.len() > 10).then(|| juntar(&l[..10], c)).flatten();
    let v: Vec<f32> = l.iter().filter_map(c.5).filter(|x| x.1 > 0.0).map(|x| c.1 * x.0 / x.1).collect();
    let (min, max) = v.iter().fold((f32::MAX, f32::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
    let x = |n: f32| if max - min > 1e-4 { ((n - min) / (max - min)).clamp(0.0, 1.0) } else { 0.5 };
    let coluna = |n: f32| ((x(n) * COLUNAS as f32) as usize).min(COLUNAS - 1);
    let mut barras = vec![0.0f32; COLUNAS];
    for n in &v {
        barras[coluna(*n)] += 1.0;
    }
    // Suaviza: com poucas partidas, a forma importa mais que cada coluna.
    for _ in 0..2 {
        let v = barras.clone();
        for i in 0..COLUNAS { barras[i] = v[i] * 0.5 + (v[i.saturating_sub(1)] + v[(i + 1).min(COLUNAS - 1)]) * 0.25 }
    }
    let topo = barras.iter().copied().fold(0.001, f32::max);
    barras.iter_mut().for_each(|b| *b /= topo);
    Some(Metrica { nome: c.0, valor, dez, casas: c.2, sufixo: c.3, inverso: c.4, barras, alvo: coluna(valor), media_x: x(valor), dez_x: dez.map(x) })
}

/// Rótulo do rating. 1.00 é a média da fórmula.
pub fn faixa(rating: f32) -> &'static str {
    match rating { r if r >= 1.2 => "Excelente", r if r >= 1.05 => "Bom", r if r >= 0.95 => "Na média", _ => "Abaixo da média" }
}

/// Recorte do painel. Vazio ou zero quer dizer tudo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filtro {
    pub modo: String,
    pub mapa: String,
    /// Posição em `TEMPOS`
    pub tempo: usize,
}

pub const TEMPOS: [&str; 5] = ["Todo o período", "Últimas 10", "Últimas 20", "Últimos 7 dias", "Últimos 30 dias"];

pub fn filtrar(l: &[Partida], f: &Filtro, agora: u64) -> Vec<Partida> {
    let l = l.iter().filter(|p| (f.modo.is_empty() || p.modo == f.modo) && (f.mapa.is_empty() || p.mapa == f.mapa));
    let dias = |d: u64| agora.saturating_sub(d * 86400);
    match f.tempo {
        1 => l.take(10).cloned().collect(),
        2 => l.take(20).cloned().collect(),
        3 => l.filter(|p| p.fim >= dias(7)).cloned().collect(),
        4 => l.filter(|p| p.fim >= dias(30)).cloned().collect(),
        _ => l.cloned().collect(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::faceit::{Detalhe, exemplo};

    fn p(mata: f32, morre: f32, venceu: bool) -> Partida {
        Partida { mata, morre, rounds: 20.0, adr: Some(mata * 4.5), hs: 50.0, venceu, mapa: "mirage".into(), placar: if venceu { (13, 7) } else { (7, 13) }, ..Default::default() }
    }

    #[test]
    fn painel_soma_antes_de_dividir() {
        let l = vec![Partida { mata: 20.0, morre: 10.0, rounds: 20.0, hs: 50.0, ..Default::default() }, Partida { mata: 5.0, morre: 15.0, rounds: 20.0, hs: 0.0, ..Default::default() }];
        let m = metricas(&l, &GERAL);
        assert_eq!(m.len(), 12);
        let kd = m[0].1.as_ref().unwrap();
        assert!((kd.valor - 1.0).abs() < 0.001 && kd.dez.is_none());
        assert!(kd.barras.len() == COLUNAS && kd.barras[0] == 1.0 && kd.barras[COLUNAS - 1] == 1.0 && kd.barras[COLUNAS / 2] < 0.01);
        assert!((m[2].1.as_ref().unwrap().valor - 40.0).abs() < 0.01, "headshot pesa pelos abates");
        // Sem ADR nem detalhe não se inventa número.
        assert!(m[1].1.is_none() && m[4].1.is_none() && m[5].1.is_none() && m[11].1.is_none());
        let e = exemplo(60);
        assert!(metricas(&e, &GERAL).iter().chain(&metricas(&e, &AIM)).flat_map(|m| &m.1).all(|m| m.valor.is_finite() && m.alvo < COLUNAS && m.barras.iter().all(|b| (0.0..=1.0).contains(b))));
        assert!(metricas(&[], &GERAL).iter().all(|m| m.1.is_none()));
        assert_eq!((faixa(1.33), faixa(1.1), faixa(1.0), faixa(0.8)), ("Excelente", "Bom", "Na média", "Abaixo da média"));
    }

    #[test]
    fn filtros_do_painel() {
        let l = exemplo(80);
        let f = |mapa: &str, tempo| filtrar(&l, &Filtro { mapa: mapa.into(), tempo, ..Default::default() }, l[0].fim);
        assert_eq!((f("", 0).len(), f("", 1).len(), f("", 2).len()), (80, 10, 20));
        assert!(f("nuke", 0).iter().all(|p| p.mapa == "nuke") && !f("nuke", 1).is_empty());
        assert!(f("", 3).iter().all(|p| l[0].fim - p.fim <= 7 * 86400) && f("", 3).len() < 80);
        assert!(filtrar(&l, &Filtro { modo: "nenhum".into(), ..Default::default() }, 0).is_empty());
    }

    #[test]
    fn os_dois_ratings() {
        // Números médios de um profissional: 1.00 no modelo da HLTV.
        let medio = Numeros { rounds: 1000.0, mata: 680.0, morre: 665.0, assiste: 150.0, adr: 76.0, duplas: 130.0, triplas: 34.0, quadras: 5.0, aces: 1.0, abre: (100.0, 200.0), ..Default::default() };
        let h = rating_de(1, &medio, None);
        assert!((h - 1.0).abs() < 0.05, "{h}");
        // No da FACEIT, ser igual à sala dá exatamente 1.
        assert!((rating_de(0, &medio, Some(&medio)) - 1.0).abs() < 1e-4);
        let bom = Numeros { mata: 900.0, morre: 600.0, adr: 98.0, duplas: 190.0, triplas: 60.0, abre: (130.0, 200.0), ..medio };
        for m in 0..2 {
            assert!(rating_de(m, &bom, Some(&medio)) > rating_de(m, &medio, Some(&medio)) + 0.2);
            assert_eq!(rating_de(m, &Numeros::default(), None), 0.0);
        }
        // Ganhar 1 contra 1 pesa nos dois; sala mais forte só pesa no da FACEIT.
        let frio = Numeros { x1: (20.0, 20.0), ..medio };
        assert!((0..2).all(|m| rating_de(m, &frio, None) > rating_de(m, &medio, None)));
        assert!(rating_de(0, &medio, Some(&bom)) < 1.0 && rating_de(1, &medio, Some(&bom)) == h);
        assert!(rating(&p(30.0, 10.0, true)) > rating(&p(15.0, 15.0, true)) && rating(&Partida::default()).is_finite());
    }

    #[test]
    fn jogar_mais_um_mapa_nao_o_torna_fraco() {
        // O caso real: 13 na Mirage com 8 vitórias, e 13 espalhadas em outros com 11.
        let na = |m: &str, venceu, k: f32| Partida { mapa: m.into(), ..p(k, 14.0, venceu) };
        let mut l: Vec<_> = (0..13).map(|i| na("mirage", i < 8, 18.0 + (i % 5) as f32)).collect();
        for (m, n) in [("dust2", 4), ("inferno", 3), ("nuke", 3), ("anubis", 3)] { l.extend((0..n).map(|i| na(m, !(i == 0 && m != "dust2" && m != "inferno"), 18.0 + (i * 2 % 5) as f32))) }
        let m = mapas(&l);
        assert_eq!((m[0].mapa.as_str(), m[0].veto), ("mirage", Veto::Nada));
        assert!(m[1..].iter().all(|x| x.veto == Veto::Pouco) && m[1..].iter().all(|x| x.ajustada < 90.0));
        assert!(!melhorar(&l, &l).iter().any(|x| x.id.starts_with("mapa:")));
        assert!(leitura_dos_mapas(&l).starts_with("Mirage tem 13 das 26 partidas"), "{}", leitura_dos_mapas(&l));
        // Já perder quase sempre e jogar pior nele aparece.
        let mut r: Vec<_> = (0..10).map(|i| na("vertigo", i == 0, 11.0 + (i % 3) as f32)).collect();
        r.extend((0..14).map(|i| na(["nuke", "mirage"][i % 2], i % 4 != 0, 21.0 + (i % 3) as f32)));
        assert_eq!(mapas(&r).iter().find(|x| x.mapa == "vertigo").unwrap().veto, Veto::Vete);
        assert!(melhorar(&r, &r).iter().any(|x| x.id == "mapa:vertigo"));
        assert!(pior_taxa((0.0, 1.0), (3.0, 3.0)) < 0.9, "uma derrota não condena um mapa");
    }

    #[test]
    fn poucas_partidas_ja_dao_o_que_melhorar() {
        // 10 partidas, com mais mortes nas derrotas: não pode ficar calado.
        let l: Vec<_> = (0..10).map(|i| if i % 3 == 0 { p(12.0, 17.0, false) } else { p(20.0, 12.0, true) }).collect();
        let m = melhorar(&l, &l);
        assert!(m.len() >= 3, "{m:#?}");
        assert!(m.iter().any(|x| x.titulo.contains("Morrer menos")));
        assert!(m.windows(2).all(|w| w[0].peso >= w[1].peso));
        assert!(m.iter().all(|x| !x.dica.is_empty() && !x.meta.is_empty() && !x.id.is_empty()));
        // Todo ponto com número sabe se medir de novo.
        assert!(m.iter().filter(|x| x.de != x.ate).all(|x| crate::treino::medir(&x.id, &l).is_some()), "{m:#?}");
        let bom: Vec<_> = (0..5).map(|_| p(26.0, 10.0, true)).collect();
        assert!(fortes(&bom).iter().any(|x| x.0 == "Você puxa o time"));
        assert!(melhorar(&l[..2], &l).is_empty() && melhorar(&[], &[]).is_empty() && fortes(&[]).is_empty());
    }

    #[test]
    fn compara_com_a_sala() {
        let d = |eu: &[(&str, f32)], sala: &[(&str, f32)]| {
            let m = |v: &[(&str, f32)]| v.iter().map(|x| (x.0.to_string(), x.1)).collect();
            Some(Detalhe { eu: m(eu), sala: m(sala), posicao: 2, times: vec![] })
        };
        let l: Vec<_> = (0..6).map(|i| Partida {
            detalhe: d(&[("Kills", 20.0), ("Utility Damage", 40.0), ("Entry Count", 4.0), ("Entry Wins", 1.0)], &[("Kills", 15.0), ("Utility Damage", 100.0)]),
            ..p(20.0, 14.0, i % 2 == 0)
        }).collect();
        let c = contra_a_sala(&l);
        let k = c.iter().find(|x| x.nome.starts_with("Abates")).unwrap();
        assert_eq!((k.eu, k.sala), (1.0, 0.75));
        let t: Vec<_> = melhorar(&l, &l).into_iter().map(|x| x.titulo).collect();
        assert!(t.iter().any(|x| x == "Usar mais granada") && t.iter().any(|x| x.contains("primeiro duelo")), "{t:?}");
        assert!(contra_a_sala(&[p(1.0, 1.0, true)]).is_empty());
    }

    #[test]
    fn jogatina_e_recordes() {
        let f = |fim, venceu| Partida { fim, venceu, ..Default::default() };
        let l = [f(100_000, true), f(97_000, false), f(94_000, true), f(50_000, true), f(10_000, true)];
        assert_eq!(contexto(&l)[..3], [(3, Some(false)), (2, Some(true)), (1, None)]);
        let r = recordes(&l);
        assert_eq!((r.sequencia, r.agora), (3, 1));
        assert_eq!(recordes(&[]), Recordes::default());
    }

    #[test]
    fn padroes_plantados_aparecem() {
        let l = exemplo(200);
        let t: Vec<_> = melhorar(&l, &l).into_iter().map(|x| x.titulo).collect();
        assert!(t.iter().any(|x| x.contains("Ancient")), "{t:?}");
        assert!(fortes(&l).iter().any(|x| x.0.contains("Mirage")), "{:?}", fortes(&l));
        assert!(pesam(&l).len() <= 3 && pesam(&l[..5]).is_empty());
    }

    #[test]
    #[ignore = "lê os dados desta conta"]
    fn nos_dados_de_verdade() {
        let l: Vec<Partida> = serde_json::from_value(serde_json::from_slice::<serde_json::Value>(&std::fs::read(std::env::var("APPDATA").unwrap() + "\\tab\\faceit.json").unwrap()).unwrap()["partidas"].clone()).unwrap();
        println!("{:?}\n== 10\n{:#?}\n== tudo\n{:#?}\n== fortes\n{:#?}", resumir(&l), melhorar(&l[..10], &l), melhorar(&l, &l), fortes(&l));
        println!("== mapas\n{}\n{:#?}\n== pesam\n{:#?}\n== última\n{:#?}", leitura_dos_mapas(&l), mapas(&l), pesam(&l), crate::partida::ler(&l[0], &l));
        for m in 0..2 { usar_modelo(m); println!("{}: geral {:.2}, últimas {:?}", MODELOS[m as usize], resumir(&l).rating, l[..8].iter().map(rating).collect::<Vec<_>>()); }
    }
}
