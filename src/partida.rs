//! Uma partida por dentro: o resumo em duas frases, o que foi bem e o que dava para fazer
//! melhor. Tudo sai da comparação com as outras partidas da própria pessoa e com a sala.

use crate::{
    analise::{self, resumir},
    faceit::{Partida, capitular},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leitura {
    pub resumo: String,
    pub bem: Vec<(String, String)>,
    pub melhor: Vec<(String, String)>,
}

/// Uma medida desta partida ao lado da média da pessoa e da média da sala.
#[derive(Clone, Debug, PartialEq)]
pub struct Medida {
    pub nome: &'static str,
    pub valor: f32,
    pub media: Option<f32>,
    pub sala: Option<f32>,
    pub casas: usize,
    pub sufixo: &'static str,
    pub inverso: bool,
}

impl Medida {
    /// Quanto foi melhor que a referência, em fração. Junta a própria média e a sala.
    fn folga(&self) -> f32 {
        let d = |r: f32| { let d = (self.valor - r) / r.abs().max(0.05); if self.inverso { -d } else { d } };
        match (self.media, self.sala) {
            (Some(m), Some(s)) => d(m) * 0.6 + d(s) * 0.4,
            (Some(r), None) | (None, Some(r)) => d(r),
            _ => 0.0,
        }
    }
    pub fn texto(&self, v: f32) -> String {
        format!("{v:.*}{}", self.casas, self.sufixo)
    }
}

/// `tudo` inclui a própria partida; a média é a das outras.
pub fn medidas(p: &Partida, tudo: &[Partida]) -> Vec<Medida> {
    let outras: Vec<Partida> = tudo.iter().filter(|x| x.id != p.id || x.fim != p.fim).cloned().collect();
    let (eu, g) = (resumir([p]), resumir(&outras));
    let tem = !outras.is_empty();
    let r = p.rounds.max(1.0);
    let da_sala = |k: &str, div: f32| p.detalhe.as_ref().and_then(|d| d.sala.get(k)).map(|v| v / div);
    let meu = |k: &str| p.detalhe.as_ref().and_then(|d| d.eu.get(k)).copied();
    let m = |nome, valor, media: Option<f32>, sala, casas, sufixo, inverso| Medida { nome, valor, media: media.filter(|_| tem), sala, casas, sufixo, inverso };
    let mut v = vec![m("Rating", eu.rating, Some(g.rating), None, 2, "", false)];
    if let Some(a) = eu.adr { v.push(m("ADR", a, g.adr, da_sala("ADR", 1.0), 0, "", false)) }
    v.push(m("K/D", eu.kd, Some(g.kd), da_sala("K/D Ratio", 1.0), 2, "", false));
    v.push(m("Mortes / round", eu.dr, Some(g.dr), da_sala("Deaths", r), 2, "", true));
    v.push(m("Headshot", eu.hs, Some(g.hs), da_sala("Headshots %", 1.0), 0, "%", false));
    if let Some(x) = meu("Utility Damage") { v.push(m("Granada / round", x / r, analise::por_round(&outras, "Utility Damage"), da_sala("Utility Damage", r), 1, "", false)) }
    if let Some(x) = meu("Enemies Flashed") { v.push(m("Cegados / round", x / r, analise::por_round(&outras, "Enemies Flashed"), da_sala("Enemies Flashed", r), 2, "", false)) }
    v
}

/// Onde fica o normal da pessoa no raio-x, do centro até a borda.
pub const MEIO: f32 = 0.55;

/// Uma ponta do raio-x. `valor` vazio: a partida não teve o que medir ali.
#[derive(Clone, Debug, PartialEq)]
pub struct Eixo {
    pub nome: &'static str,
    pub ponta: f32,
    pub valor: String,
    pub normal: String,
}

/// Seis pontos desta partida contra o normal da pessoa: no meio do caminho, igual; perto da
/// borda, bem acima; perto do centro, bem abaixo.
pub fn raio_x(p: &Partida, tudo: &[Partida]) -> Vec<Eixo> {
    let ms = medidas(p, tudo);
    let outras: Vec<&Partida> = tudo.iter().filter(|x| x.id != p.id || x.fim != p.fim).collect();
    let da = |x: &Partida, ks: &[&str]| x.detalhe.as_ref().map(|d| ks.iter().filter_map(|k| d.eu.get(*k)).sum::<f32>()).unwrap_or(0.0);
    let ponta = |r: f32| (MEIO * r).clamp(0.12, 0.94);
    let medida = |nome, qual: &str| {
        let m = ms.iter().find(|m| m.nome == qual);
        let r = m.and_then(|m| { let base = m.media.or(m.sala)?; Some(if m.inverso { base / m.valor.max(0.05) } else { m.valor / base.max(0.05) }) });
        Eixo { nome, ponta: ponta(r.unwrap_or(1.0)), valor: m.filter(|_| r.is_some()).map_or(String::new(), |m| m.texto(m.valor)), normal: m.and_then(|m| Some(m.texto(m.media.or(m.sala)?))).unwrap_or_default() }
    };
    // Taxa de poucas tentativas é puxada para o normal: 0 de 1 não é o mesmo que 0 de 6.
    let taxa = |nome, ganhos: &[&str], total: &[&str]| {
        let (g, t) = (da(p, ganhos), da(p, total));
        let (sg, st) = outras.iter().fold((0.0, 0.0), |a, x| (a.0 + da(x, ganhos), a.1 + da(x, total)));
        let base = ((sg + 1.0) / (st + 2.0)).clamp(0.1, 0.9);
        let r = (g + 2.0 * base) / (t + 2.0) / base;
        Eixo { nome, ponta: ponta(if t > 0.0 { r } else { 1.0 }), valor: if t > 0.0 { format!("{g:.0} de {t:.0}") } else { String::new() }, normal: if st > 0.0 { format!("{:.0}%", sg / st * 100.0) } else { String::new() } }
    };
    vec![
        medida("Dano", "ADR"), medida("Vivo", "Mortes / round"), medida("Headshot", "Headshot"),
        taxa("1º duelo", &["Entry Wins"], &["Entry Count"]), medida("Granada", "Granada / round"), taxa("Fim de round", &["1v1Wins", "1v2Wins"], &["1v1Count", "1v2Count"]),
    ]
}

pub fn ler(p: &Partida, tudo: &[Partida]) -> Leitura {
    let ms = medidas(p, tudo);
    let acha = |n: &str| ms.iter().find(|m| m.nome == n);
    let meu = |k: &str| p.detalhe.as_ref().and_then(|d| d.eu.get(k)).copied();
    let (a, b) = p.placar;
    let dif = a.abs_diff(b);
    let nota = analise::rating(p);

    // Resumo
    let como = match (p.venceu, dif) {
        (true, 0..=3) => "Vitória apertada", (true, 9..) => "Vitória folgada", (true, _) => "Vitória",
        (false, 0..=3) => "Derrota no detalhe", (false, 9..) => "Derrota pesada", (false, _) => "Derrota",
    };
    let mut resumo = format!("{como} na {}, {a} a {b}.", capitular(&p.mapa));
    if let Some(t) = p.detalhe.as_ref().and_then(|d| d.times.iter().find(|t| t.meu)).filter(|t| t.metades.0 + t.metades.1 > 0)
        && let Some(o) = p.detalhe.as_ref().and_then(|d| d.times.iter().find(|t| !t.meu))
    {
        let ((m1, _, _), (o1, _, _)) = (t.metades, o.metades);
        resumo += &match (m1 > o1, p.venceu) {
            (true, true) => format!(" Seu time abriu vantagem no primeiro tempo ({m1} a {o1}) e segurou."),
            (false, true) if m1 < o1 => format!(" Seu time virou depois de perder o primeiro tempo por {o1} a {m1}."),
            (true, false) => format!(" O primeiro tempo foi seu ({m1} a {o1}); o jogo escapou no segundo."),
            (false, false) if m1 < o1 => format!(" O primeiro tempo já foi deles ({o1} a {m1})."),
            _ => format!(" O primeiro tempo ficou empatado em {m1}."),
        };
    }
    let atras = tudo.iter().filter(|x| analise::rating(x) > nota).count();
    let n = tudo.len();
    let lugar = p.detalhe.as_ref().map(|d| d.posicao);
    resumo += &match (atras, lugar) {
        (0, _) if n >= 5 => format!(" Foi a sua melhor partida das últimas {n}, com rating de {nota:.2}."),
        (x, _) if n >= 8 && x * 5 < n => format!(" Foi uma das suas melhores, com rating de {nota:.2}."),
        (x, _) if n >= 8 && (n - x) * 5 <= n => format!(" Foi uma das suas mais fracas, com rating de {nota:.2}."),
        _ => format!(" Você fechou com rating de {nota:.2}."),
    };
    if let Some(l) = lugar.filter(|l| *l <= 3) { resumo += &if l == 1 { " Ninguém na sala causou mais dano que você.".into() } else { format!(" {l}º em dano na sala.") } }

    // Cada assunto vira uma frase para o lado bom e uma para o lado a melhorar.
    let ref_ = |m: &Medida| match (m.media, m.sala) {
        (Some(a), Some(s)) => format!("Sua média é {} e a da sala foi {}.", m.texto(a), m.texto(s)),
        (Some(a), None) => format!("Sua média é {}.", m.texto(a)),
        (None, Some(s)) => format!("A sala fez {}.", m.texto(s)),
        _ => String::new(),
    };
    let mut bem: Vec<(f32, String, String)> = vec![];
    let mut mal: Vec<(f32, String, String)> = vec![];
    let mut por = |nome: &str, frase: &str, b: &str, r: &str, dica: &str, peso: f32| if let Some(m) = acha(nome) {
        let f = m.folga() * peso;
        if m.folga() > 0.0 { bem.push((f, b.into(), format!("{}. {}", frase.replace("{}", &m.texto(m.valor)), ref_(m)))) } else { mal.push((-f, r.into(), format!("{}. {} {dica}", frase.replace("{}", &m.texto(m.valor)), ref_(m)))) }
    };
    por("ADR", "ADR de {}", "Dano alto", "Faltou dano", "Granada antes de abrir e tiro em quem o time já feriu também contam.", 1.2);
    por("Mortes / round", "{} mortes por round", "Ficou vivo", "Morreu demais", "Depois de um abate, mude de posição antes de abrir de novo.", 1.2);
    por("Headshot", "{} de headshot", "Mira na cabeça", "Mira baixa", "Ande com a mira na altura da cabeça, já colada na quina.", 0.7);
    por("Granada / round", "{} de dano de granada por round", "Granadas renderam", "Granada rendeu pouco", "Uma HE no lugar em que eles se juntam já muda esse número.", 0.35);
    por("Cegados / round", "{} cegados por round", "Cegou bem", "Cegou pouco", "Avise o time e solte uma flash por entrada.", 0.35);

    if let (Some(t), Some(g)) = (meu("Entry Count").filter(|t| *t >= 3.0), meu("Entry Wins")) {
        let texto = format!("Você venceu {g:.0} de {t:.0} primeiros duelos.");
        if g / t >= 0.6 { bem.push((0.3 + g * 0.04, "Abriu o round".into(), texto.clone())) }
        if g / t < 0.4 { mal.push((0.25 + (t - g) * 0.05, "Primeiro duelo custou caro".into(), format!("{texto} Só abra com flash do time ou com informação."))) }
    }
    let (x1, x2) = (meu("1v1Count").unwrap_or(0.0) + meu("1v2Count").unwrap_or(0.0), meu("1v1Wins").unwrap_or(0.0) + meu("1v2Wins").unwrap_or(0.0));
    if x2 >= 1.0 { bem.push((0.25 + x2 * 0.12, "Decidiu sozinho".into(), format!("Ganhou {x2:.0} de {x1:.0} rounds em que ficou por último."))) }
    if x1 >= 2.0 && x2 == 0.0 { mal.push((0.2 + x1 * 0.06, "Fim de round escapou".into(), format!("Ficou por último em {x1:.0} rounds e não fechou nenhum. Use o tempo: quem precisa agir é quem não tem o objetivo."))) }
    let multi = p.triplas + p.quadras + p.aces;
    if multi >= 2.0 { bem.push((0.2 + multi * 0.08, "Rounds seus".into(), format!("{multi:.0} rounds com três abates ou mais."))) }
    if !p.venceu && dif <= 3 { mal.push((0.22, "Decidida por poucos rounds".into(), "Um round de economia bem jogado vira um placar assim. Combine a compra nos três últimos.".into())) }

    let corta = |mut v: Vec<(f32, String, String)>, piso: f32, n: usize| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Sempre sobra um ponto para olhar, mas diferença pequena é dita como pequena.
        let guarda = v.first().cloned().map(|x| (x.0, "Só um detalhe".to_string(), x.2));
        let r: Vec<_> = v.into_iter().filter(|x| x.0 >= piso).take(n).collect();
        if r.is_empty() { guarda.into_iter().collect() } else { r }.into_iter().map(|x| (x.1, x.2.trim().to_string())).collect::<Vec<_>>()
    };
    Leitura { resumo, bem: corta(bem, 0.06, 3), melhor: corta(mal, 0.06, 3) }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::faceit::exemplo;

    #[test]
    fn raio_x_tem_seis_pontas_dentro_da_borda() {
        let l = exemplo(40);
        for p in &l {
            let e = raio_x(p, &l);
            assert!(e.len() == 6 && e.iter().all(|x| (0.12..=1.0).contains(&x.ponta) && !x.valor.contains("NaN")), "{e:?}");
        }
        // Sozinha e sem detalhe, tudo fica no normal em vez de inventar.
        let so = Partida { detalhe: None, adr: None, ..l[0].clone() };
        assert!(raio_x(&so, std::slice::from_ref(&so)).iter().filter(|x| x.valor.is_empty()).all(|x| x.ponta == MEIO));
    }

    #[test]
    fn toda_partida_tem_leitura() {
        let l = exemplo(60);
        for p in &l {
            let r = ler(p, &l);
            assert!(r.resumo.contains(&capitular(&p.mapa)) && r.resumo.contains(&format!("{} a {}", p.placar.0, p.placar.1)), "{r:?}");
            assert!(r.bem.len() + r.melhor.len() > 0 && r.bem.len() <= 3 && r.melhor.len() <= 3);
            assert!(r.bem.iter().chain(&r.melhor).all(|x| !x.0.is_empty() && !x.1.contains("NaN") && !x.1.contains("inf ")));
        }
        // Sem detalhe e sem histórico também não quebra.
        let so = Partida { detalhe: None, adr: None, ..l[0].clone() };
        assert!(!ler(&so, std::slice::from_ref(&so)).resumo.is_empty());
    }

    #[test]
    fn derrota_com_muita_morte_aponta_a_morte() {
        let bom = |i: u64| Partida { id: i.to_string(), fim: i, mapa: "nuke".into(), rounds: 22.0, mata: 18.0, morre: 13.0, hs: 50.0, adr: Some(85.0), venceu: true, placar: (13, 9), ..Default::default() };
        let mut l: Vec<_> = (0..9).map(bom).collect();
        l.push(Partida { id: "ruim".into(), fim: 99, morre: 20.0, mata: 17.0, venceu: false, placar: (9, 13), ..bom(99) });
        let r = ler(&l[9], &l);
        assert_eq!(r.melhor[0].0, "Morreu demais");
        assert!(r.resumo.starts_with("Derrota na Nuke, 9 a 13.") && r.resumo.contains("mais fracas"));
    }
}
