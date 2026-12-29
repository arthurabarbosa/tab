//! Análise de desempenho na FACEIT, pela Data API oficial (open.faceit.com/data/v4).
//! A chave é da pessoa, fica cifrada no PC dela e só vai para a FACEIT.

use crate::{analise::Numeros, rede::baixar_com, medidor::Medicao, win};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const HOST: &str = "open.faceit.com";
const ARQ_CHAVE: &str = "faceit.chave";
const ARQ_DADOS: &str = "faceit.json";
const ARQ_ELO: &str = "faceit-elo.json";
const ARQ_FOTO: &str = "faceit-foto.img";
/// Detalhes buscados por vez. O que faltar vem na próxima atualização.
const DETALHES: usize = 60;
/// Para outro jogador basta o bastante para comparar.
const DETALHES_RIVAL: usize = 20;

pub fn chave() -> Option<String> {
    win::ler_segredo(ARQ_CHAVE)
}

pub fn guardar_chave(c: &str) -> Result<(), String> {
    let c = c.trim();
    // Vai num cabeçalho: nada de quebra de linha nem espaço no meio.
    if !c.is_empty() && !c.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Essa chave tem caracteres estranhos. Copie de novo.".into());
    }
    win::guardar_segredo(ARQ_CHAVE, c)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Partida {
    pub id: String,
    /// Fim da partida, em segundos.
    pub fim: u64,
    pub mapa: String,
    /// "5v5", como a FACEIT escreve. Vazio em dados antigos.
    pub modo: String,
    pub venceu: bool,
    /// (meu time, outro time)
    pub placar: (u32, u32),
    pub rounds: f32,
    pub mata: f32,
    pub morre: f32,
    pub assiste: f32,
    pub hs: f32,
    pub adr: Option<f32>,
    pub duplas: f32,
    pub triplas: f32,
    pub quadras: f32,
    pub aces: f32,
    /// Vem de outra consulta, uma por partida, e depois fica guardado.
    pub detalhe: Option<Detalhe>,
}

/// Todos os números que a FACEIT dá para uma partida, com os nomes dela.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Detalhe {
    pub eu: BTreeMap<String, f32>,
    /// Média dos outros nove
    pub sala: BTreeMap<String, f32>,
    /// Lugar na sala por ADR (ou por mortes, se não houver ADR)
    pub posicao: u32,
    /// Os dois times. Vazio em partidas lidas por versões antigas do tab.
    pub times: Vec<Time>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Time {
    pub nome: String,
    pub meu: bool,
    pub placar: u32,
    /// Rounds no primeiro tempo, no segundo e na prorrogação
    pub metades: (u32, u32, u32),
    pub jogadores: Vec<Jogador>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jogador {
    pub id: String,
    pub nick: String,
    pub eu: bool,
    pub n: Numeros,
    pub hs: f32,
    pub mvps: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Perfil {
    pub id: String,
    pub nick: String,
    pub foto: String,
    pub nivel: u32,
    pub elo: u32,
    pub partidas_total: u32,
    pub partidas: Vec<Partida>,
    pub lido: u64,
}

/// A API manda números ora como texto, ora como número.
fn num(v: &Value) -> Option<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|n| n as f32),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|n: &f32| n.is_finite())
}

fn ler_partida(s: &Value) -> Option<Partida> {
    let n = |k: &str| num(&s[k]).unwrap_or(0.0);
    // Milissegundos na API; aceita segundos se um dia mudar.
    let fim = match &s["Match Finished At"] {
        Value::String(t) => t.parse::<u64>().ok()?,
        v => v.as_u64()?,
    };
    let fim = if fim > 100_000_000_000 { fim / 1000 } else { fim };
    let venceu = n("Result") == 1.0;
    let placar = s["Score"].as_str().and_then(|p| {
        let (a, b) = p.split_once('/')?;
        let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        // "Score" vem na ordem dos times da sala: o resultado diz qual é o nosso.
        Some(if venceu { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) })
    });
    let placar = placar.unwrap_or_default();
    let rounds = num(&s["Rounds"]).unwrap_or((placar.0 + placar.1) as f32);
    (n("Kills") + n("Deaths") > 0.0).then(|| Partida {
        id: s["Match Id"].as_str().unwrap_or("").into(),
        fim,
        mapa: s["Map"].as_str().unwrap_or("?").trim_start_matches("de_").to_lowercase(),
        modo: s["Game Mode"].as_str().unwrap_or("").into(),
        venceu,
        placar,
        rounds,
        mata: n("Kills"),
        morre: n("Deaths"),
        assiste: n("Assists"),
        hs: n("Headshots %"),
        adr: num(&s["ADR"]),
        duplas: n("Double Kills"),
        triplas: n("Triple Kills"),
        quadras: n("Quadro Kills"),
        aces: n("Penta Kills"),
        detalhe: None,
    })
}

pub fn ler_partidas(b: &[u8]) -> Vec<Partida> {
    let v: Value = serde_json::from_slice(b).unwrap_or_default();
    v["items"].as_array().into_iter().flatten().filter_map(|i| ler_partida(&i["stats"])).collect()
}

/// Resposta de /matches/{id}/stats: rodadas, times e jogadores.
pub fn ler_detalhe(b: &[u8], jogador: &str) -> Option<Detalhe> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let mut todos: Vec<(bool, BTreeMap<String, f32>)> = vec![];
    let rodada = v["rounds"].as_array()?.first()?;
    let mut times = vec![];
    for t in rodada["teams"].as_array()? {
        let n = |k: &str| num(&t["team_stats"][k]).unwrap_or(0.0) as u32;
        let mut time = Time { nome: t["team_stats"]["Team"].as_str().unwrap_or("").into(), placar: n("Final Score"), metades: (n("First Half Score"), n("Second Half Score"), n("Overtime score")), ..Default::default() };
        let rounds = num(&rodada["round_stats"]["Rounds"]).unwrap_or(0.0);
        for j in t["players"].as_array().into_iter().flatten() {
            let e: BTreeMap<String, f32> = j["player_stats"].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), num(v)?))).collect();
            let eu = j["player_id"].as_str() == Some(jogador);
            time.meu |= eu;
            time.jogadores.push(Jogador {
                id: j["player_id"].as_str().unwrap_or("").into(),
                nick: j["nickname"].as_str().unwrap_or("?").chars().take(30).collect(), eu, n: Numeros::ler(rounds, |k| e.get(k).copied()),
                hs: e.get("Headshots %").copied().unwrap_or(0.0), mvps: e.get("MVPs").copied().unwrap_or(0.0),
            });
            todos.push((eu, e));
        }
        times.push(time);
    }
    // O time da pessoa vem primeiro.
    times.sort_by_key(|t| !t.meu);
    let eu = todos.iter().find(|x| x.0)?.1.clone();
    let campo = if eu.contains_key("ADR") { "ADR" } else { "Kills" };
    let meu = eu.get(campo).copied().unwrap_or(0.0);
    let outros: Vec<_> = todos.into_iter().filter(|x| !x.0).map(|x| x.1).collect();
    let posicao = 1 + outros.iter().filter(|o| o.get(campo).is_some_and(|x| *x > meu)).count() as u32;
    let sala = eu.keys().filter_map(|k| {
        let l: Vec<f32> = outros.iter().filter_map(|o| o.get(k).copied()).collect();
        (!l.is_empty()).then(|| (k.clone(), l.iter().sum::<f32>() / l.len() as f32))
    }).collect();
    Some(Detalhe { eu, sala, posicao, times })
}

fn pedir(caminho: &str, chave: &str) -> Result<Vec<u8>, String> {
    baixar_com(HOST, &format!("/data/v4{caminho}"), &format!("Authorization: Bearer {chave}\r\nAccept: application/json")).map_err(|(c, m)| match c {
        0 => m,
        400 | 401 | 403 => "a FACEIT não aceitou a chave. Confira se ela é do tipo servidor e está ativa".into(),
        404 => "não achei esse jogador de CS2 na FACEIT".into(),
        429 => "a FACEIT pediu para esperar um pouco. Tente em alguns minutos".into(),
        c => format!("a FACEIT respondeu com o erro {c}"),
    })
}

/// Só o que cabe num endereço sem escapar.
pub fn nick_valido(n: &str) -> bool {
    !n.is_empty() && n.len() <= 30 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

/// Número da conta Steam (pasta em `userdata`) para o ID de 64 bits.
pub fn steam64(conta: &str) -> Option<u64> {
    conta.parse::<u32>().ok().filter(|c| *c != 0).map(|c| 76561197960265728 + c as u64)
}

pub fn buscar(nick: &str, conta: Option<u64>) -> Result<Perfil, String> {
    let chave = chave().ok_or("falta a chave da FACEIT")?;
    let quem = match (nick.trim(), conta) {
        ("", Some(id)) => format!("game=cs2&game_player_id={id}"),
        ("", None) => return Err("escreva seu nick da FACEIT".into()),
        (n, _) if nick_valido(n) => format!("nickname={n}"),
        _ => return Err("esse nick tem caracteres que a FACEIT não usa".into()),
    };
    // Partida encerrada não muda: o detalhe já baixado vale para sempre.
    let p = montar_perfil(&quem, &chave, 3, DETALHES, guardado())?;
    anotar_elo(p.elo);
    if let Some(b) = baixar_foto(&p.foto) {
        let _ = std::fs::write(win::pasta_dados().join(ARQ_FOTO), b);
    }
    let _ = win::gravar_json(ARQ_DADOS, &p);
    Ok(p)
}

/// Detalhe de uma partida só, para abrir a tabela dela. Fica guardado junto com o resto.
pub fn buscar_detalhe(partida: &str, jogador: &str) -> Result<Detalhe, String> {
    let chave = chave().ok_or("falta a chave da FACEIT")?;
    if !id_de_partida(partida) { return Err("essa partida não tem página na FACEIT".into()) }
    let d = ler_detalhe(&pedir(&format!("/matches/{partida}/stats"), &chave)?, jogador).ok_or("a FACEIT não tem os detalhes dessa partida")?;
    if let Some(mut p) = guardado().filter(|p| p.id == jogador) && let Some(x) = p.partidas.iter_mut().find(|x| x.id == partida) {
        x.detalhe = Some(d.clone());
        let _ = win::gravar_json(ARQ_DADOS, &p);
    }
    Ok(d)
}

pub fn id_de_jogador(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Perfil público de um jogador, como a API manda.
pub fn pedir_jogador(id: &str) -> Option<Vec<u8>> {
    pedir(&format!("/players/{id}"), &chave()?).ok()
}

pub fn id_de_partida(id: &str) -> bool {
    nick_valido(&id.replace('-', "").chars().take(30).collect::<String>()) && id.len() <= 60 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Outro jogador, para comparar. Nada dele é gravado no disco.
pub fn buscar_rival(nick: &str) -> Result<Perfil, String> {
    let chave = chave().ok_or("falta a chave da FACEIT")?;
    let nick = nick.trim();
    if !nick_valido(nick) {
        return Err("esse nick tem caracteres que a FACEIT não usa".into());
    }
    // O endereço direto exige maiúsculas iguais; a busca não.
    let v: Value = pedir(&format!("/search/players?nickname={nick}&game=cs2&offset=0&limit=10"), &chave).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let nomes: Vec<&str> = v["items"].as_array().into_iter().flatten().filter_map(|i| i["nickname"].as_str()).filter(|n| nick_valido(n)).collect();
    let certo = nomes.iter().find(|n| n.eq_ignore_ascii_case(nick)).or(nomes.first()).copied().unwrap_or(nick);
    montar_perfil(&format!("nickname={certo}"), &chave, 1, DETALHES_RIVAL, None)
}

fn montar_perfil(quem: &str, chave: &str, paginas: usize, detalhes: usize, antigo: Option<Perfil>) -> Result<Perfil, String> {
    let v: Value = serde_json::from_slice(&pedir(&format!("/players?{quem}"), chave)?).map_err(|_| "resposta da FACEIT ilegível")?;
    let jogo = &v["games"]["cs2"];
    let id = v["player_id"].as_str().filter(|i| nick_valido(i) || i.len() == 36).ok_or("resposta da FACEIT sem jogador")?.to_string();
    let mut p = Perfil {
        nick: v["nickname"].as_str().unwrap_or("").into(),
        foto: v["avatar"].as_str().unwrap_or("").into(),
        nivel: jogo["skill_level"].as_u64().unwrap_or(0) as u32,
        elo: jogo["faceit_elo"].as_u64().unwrap_or(0) as u32,
        lido: win::agora(),
        ..Default::default()
    };
    if let Ok(b) = pedir(&format!("/players/{id}/stats/cs2"), chave) {
        let v: Value = serde_json::from_slice(&b).unwrap_or_default();
        p.partidas_total = num(&v["lifetime"]["Matches"]).unwrap_or(0.0) as u32;
    }
    // A API entrega de 100 em 100 e no máximo 300 desse jeito.
    for ini in (0..paginas).map(|i| i * 100) {
        let l = match pedir(&format!("/players/{id}/games/cs2/stats?offset={ini}&limit=100"), chave) {
            Ok(b) => ler_partidas(&b),
            Err(e) if ini == 0 => return Err(e),
            Err(_) => break,
        };
        let n = l.len();
        p.partidas.extend(l);
        if n < 90 {
            break;
        }
    }
    p.id = id;
    p.partidas.sort_by(|a, b| b.fim.cmp(&a.fim));
    p.partidas.dedup_by(|a, b| a.id == b.id && a.fim == b.fim);
    let antigo = antigo.filter(|a| a.id == p.id).unwrap_or_default();
    let mut restam = detalhes;
    for x in &mut p.partidas {
        x.detalhe = antigo.partidas.iter().find(|a| a.id == x.id).and_then(|a| a.detalhe.clone());
        if x.detalhe.is_none() && restam > 0 && id_de_partida(&x.id) {
            restam -= 1;
            match pedir(&format!("/matches/{}/stats", x.id), chave) {
                Ok(b) => x.detalhe = ler_detalhe(&b, &p.id),
                // Partida antiga pode não ter detalhe. Se a FACEIT pedir calma, para por aqui.
                Err(e) if e.contains("esperar") => restam = 0,
                Err(_) => {}
            }
        }
    }
    Ok(p)
}

/// Separa o endereço da foto, só se for mesmo da FACEIT.
fn endereco_da_foto(url: &str) -> Option<(&str, String)> {
    let (host, resto) = url.strip_prefix("https://")?.split_once('/')?;
    let da_faceit = ["faceit-cdn.net", "faceit.com"].iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')));
    (da_faceit && resto.bytes().all(|b| b.is_ascii_graphic())).then(|| (host, format!("/{resto}")))
}

pub fn baixar_foto(url: &str) -> Option<Vec<u8>> {
    let (host, caminho) = endereco_da_foto(url)?;
    baixar_com(host, &caminho, "").ok().filter(|b| abrir_imagem(b).is_some())
}

pub fn abrir_imagem(b: &[u8]) -> Option<image::DynamicImage> {
    let mut l = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    (lim.max_image_width, lim.max_image_height) = (Some(4096), Some(4096));
    l.limits(lim);
    l.decode().ok()
}

/// A foto da pessoa, como veio da FACEIT.
pub fn foto() -> Option<Vec<u8>> {
    std::fs::read(win::pasta_dados().join(ARQ_FOTO)).ok()
}

pub fn guardado() -> Option<Perfil> {
    win::ler_json(ARQ_DADOS)
}

pub fn esquecer() -> Result<(), String> {
    for a in [ARQ_DADOS, ARQ_ELO, ARQ_FOTO] {
        let _ = std::fs::remove_file(win::pasta_dados().join(a));
    }
    crate::sala::esquecer();
    guardar_chave("")
}

/// A API só diz o elo de agora. O tab anota a cada leitura e monta a curva com o tempo.
fn anotar_elo(elo: u32) {
    let mut v = elos();
    if elo > 0 && v.last().is_none_or(|u| u.1 != elo) {
        v.push((win::agora(), elo));
        let _ = win::gravar_json(ARQ_ELO, &v);
    }
}

pub fn elos() -> Vec<(u64, u32)> {
    win::ler_json(ARQ_ELO).unwrap_or_default()
}

/// Elo em que começa o próximo nível.
pub fn proximo_nivel(elo: u32) -> Option<(u32, u32)> {
    [(2, 501), (3, 751), (4, 901), (5, 1051), (6, 1201), (7, 1351), (8, 1531), (9, 1751), (10, 2001)].into_iter().find(|n| elo < n.1)
}

/// Quanto do nível atual já foi, de 0 a 1.
pub fn parte_do_nivel(elo: u32) -> f32 {
    let ini = [100, 501, 751, 901, 1051, 1201, 1351, 1531, 1751, 2001];
    match proximo_nivel(elo) {
        Some((n, fim)) => {
            let base = ini[n as usize - 2];
            (elo.saturating_sub(base)) as f32 / (fim - base) as f32
        }
        None => 1.0,
    }
}

pub fn capitular(s: &str) -> String {
    if s == "dust2" {
        return "Dust II".into();
    }
    if s == "cbble" {
        return "Cobblestone".into();
    }
    let mut c = s.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// A medição do tab que corresponde a esta partida: terminou perto e, se souber o mapa, é o mesmo.
pub fn fps_de<'a>(p: &Partida, m: &'a [Medicao]) -> Option<&'a Medicao> {
    m.iter()
        .filter(|m| m.quando.abs_diff(p.fim) < 15 * 60 && (m.mapa.is_empty() || m.mapa.eq_ignore_ascii_case(&p.mapa)))
        .min_by_key(|m| m.quando.abs_diff(p.fim))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_a_resposta_da_api() {
        let j = r#"{"items":[{"stats":{"Match Id":"1-a","Map":"de_mirage","Result":"1","Score":"9 / 13","Rounds":"22","Kills":"24","Deaths":"15","Assists":"4","Headshots %":"50","ADR":"98.4","K/D Ratio":"1.6","Triple Kills":"2","Quadro Kills":"1","Penta Kills":"0","Double Kills":"4","Match Finished At":1797462593000}},
            {"stats":{"Match Id":"1-b","Map":"de_dust2","Result":"0","Score":"13 / 8","Rounds":"21","Kills":"10","Deaths":"17","Headshots %":"30","Match Finished At":"1797462000000"}},
            {"stats":{"Map":"de_nuke"}},{"nada":1}],"start":0,"end":2}"#;
        let l = ler_partidas(j.as_bytes());
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].placar, l[0].venceu, l[0].adr, l[0].duplas, l[0].fim), ((13, 9), true, Some(98.4), 4.0, 1797462593));
        assert_eq!((l[1].placar, l[1].venceu, l[1].adr, l[1].mapa.as_str()), ((8, 13), false, None, "dust2"));
        assert!(ler_partidas(b"<html>").is_empty());
    }

    #[test]
    #[ignore = "usa a internet"]
    fn chave_errada_tem_aviso_claro() {
        let e = pedir("/players?nickname=teste", "chave-que-nao-existe").unwrap_err();
        assert!(e.contains("não aceitou a chave"), "{e}");
    }

    #[test]
    fn foto_so_da_faceit() {
        assert_eq!(endereco_da_foto("https://distribution.faceit-cdn.net/images/a.jpeg"), Some(("distribution.faceit-cdn.net", "/images/a.jpeg".into())));
        for u in ["http://faceit.com/a", "https://malfaceit.com/a", "https://faceit.com.br/a", "https://exemplo.com/faceit.com", ""] {
            assert!(endereco_da_foto(u).is_none(), "{u}");
        }
        assert!(abrir_imagem(b"nada").is_none() && abrir_imagem(include_bytes!("../ui/tab.png")).is_some());
    }

    #[test]
    fn le_o_detalhe_e_a_posicao_na_sala() {
        let j = r#"{"rounds":[{"round_stats":{"Rounds":"22"},"teams":[{"team_stats":{"Team":"time_x","Final Score":"13","First Half Score":"7","Second Half Score":"6"},"players":[{"player_id":"eu","nickname":"fulano","player_stats":{"Kills":"20","ADR":"90","Utility Damage":"50","Nickname":"x"}},{"player_id":"a","player_stats":{"Kills":"10","ADR":"100","Utility Damage":"30"}}]},
            {"players":[{"player_id":"b","player_stats":{"Kills":"14","ADR":"60","Utility Damage":"70"}}]}]}]}"#;
        let d = ler_detalhe(j.as_bytes(), "eu").unwrap();
        assert_eq!((d.posicao, d.eu["Kills"], d.sala["Kills"], d.sala["Utility Damage"]), (2, 20.0, 12.0, 50.0));
        assert!(!d.eu.contains_key("Nickname"));
        let t = &d.times[0];
        assert_eq!((d.times.len(), t.meu, t.placar, t.metades, t.jogadores.len()), (2, true, 13, (7, 6, 0), 2));
        assert_eq!((t.jogadores[0].nick.as_str(), t.jogadores[0].eu, t.jogadores[0].n.mata, t.jogadores[0].n.rounds), ("fulano", true, 20.0, 22.0));
        assert!(id_de_partida("1-a1b2c3d4-7920-4335-aad8-22f578bf25d4") && !id_de_partida("a/b") && !id_de_partida("../x"));
        assert!(ler_detalhe(j.as_bytes(), "outro").is_none() && ler_detalhe(b"{}", "eu").is_none());
    }

    #[test]
    fn casa_medicao_com_partida() {
        let p = Partida { fim: 10_000, mapa: "mirage".into(), ..Default::default() };
        let m = |quando, mapa: &str| Medicao { quando, mapa: mapa.into(), ..Default::default() };
        let ms = [m(10_050, "nuke"), m(10_300, "mirage"), m(20_000, "mirage")];
        assert_eq!(fps_de(&p, &ms).unwrap().quando, 10_300);
        assert!(fps_de(&p, &ms[2..]).is_none());
    }

    #[test]
    fn chave_cifrada_no_disco() {
        guardar_chave(" abc-123 ").unwrap();
        assert_eq!(chave().as_deref(), Some("abc-123"));
        let b = std::fs::read(win::pasta_dados().join(ARQ_CHAVE)).unwrap();
        assert!(!b.windows(7).any(|w| w == b"abc-123"));
        assert!(guardar_chave("a\r\nHost: x").is_err());
        guardar_chave("").unwrap();
        assert_eq!(chave(), None);
        assert_eq!(steam64("563742274"), Some(76561198524008002));
        assert!(!nick_valido("a&b") && !nick_valido("") && nick_valido("don-k_1"));
        assert_eq!(proximo_nivel(1712), Some((9, 1751)));
        assert_eq!(proximo_nivel(2500), None);
        assert_eq!((parte_do_nivel(2500), parte_do_nivel(1751), parte_do_nivel(50)), (1.0, 0.0, 0.0));
    }
}

/// Dados de demonstração para as capturas de tela e os testes. Nunca aparecem no app.
#[cfg(any(test, feature = "captura"))]
pub fn exemplo(n: usize) -> Vec<Partida> {
    let mapas = ["mirage", "nuke", "inferno", "ancient", "dust2", "anubis"];
    let mut s = 11u32;
    let mut rnd = || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        (s >> 16) as f32 / 65536.0
    };
    let mut fim = win::agora() / 86400 * 86400 - 40 * 3600;
    let mut v: Vec<Partida> = vec![];
    let mut dia = 0;
    while v.len() < n {
        // Uma jogatina por dia, de uma a seis partidas.
        let quantas = 1 + (rnd() * 6.0) as usize;
        let ini = fim - dia * 86400 + 20 * 3600;
        let mut hoje = vec![];
        for i in 0..quantas {
            let m = mapas[(rnd() * 6.0) as usize % 6];
            let mut c = 0.56;
            if m == "mirage" { c += 0.2 }
            if m == "ancient" { c -= 0.18 }
            if i >= 3 { c -= 0.3 }
            let venceu = rnd() < c;
            let perde = (3.0 + rnd() * 9.0) as u32;
            let rounds = (13 + perde) as f32;
            let kr = 0.66 + 0.16 * (rnd() - 0.5) + if venceu { 0.1 } else { -0.04 };
            hoje.push(Partida {
                id: format!("1-exemplo-{}-{i}", dia), fim: ini + i as u64 * 3000, mapa: m.into(), modo: "5v5".into(), venceu,
                placar: if venceu { (13, perde) } else { (perde, 13) }, rounds,
                mata: (kr * rounds).round(), morre: ((0.68 + 0.14 * (rnd() - 0.5)) * rounds).round(), assiste: (rnd() * 7.0).floor(),
                hs: 38.0 + (rnd() * 24.0).round(), adr: Some(74.0 + 26.0 * (rnd() - 0.5) + if venceu { 9.0 } else { -4.0 }),
                triplas: (rnd() * 3.0).floor(), quadras: (rnd() * 1.3).floor(), aces: (rnd() * 1.04).floor(),
                duplas: (rnd() * 6.0).floor(),
                detalhe: Some({
                    let m = |k: f32, u: f32, f: f32| [("Kills", k), ("Deaths", 15.0), ("Assists", 4.0), ("ADR", k * 4.6), ("Headshots %", 48.0), ("Utility Damage", u), ("Enemies Flashed", f), ("First Kills", 2.0), ("Entry Count", 4.0), ("Entry Wins", (u / 40.0).min(3.0).floor()), ("1v1Count", 1.0), ("1v1Wins", (f / 6.0).min(1.0).floor()), ("1v2Count", 1.0), ("1v2Wins", (u / 60.0).min(1.0).floor()), ("MVPs", (k / 6.0).floor()), ("Pistol Kills", (f / 2.0).floor()), ("Sniper Kills", (u / 20.0).floor())].map(|x| (x.0.to_string(), x.1)).into();
                    let eu: BTreeMap<String, f32> = m((kr * rounds).round(), 20.0 + rnd() * 60.0, 3.0 + rnd() * 6.0);
                    let nomes = [["exemplo", "vento", "kaiq", "brasa", "norte"], ["lince", "ozzy", "rique", "tundra", "zeno"]];
                    let times = (0..2).map(|t| {
                        let (a, b) = if venceu == (t == 0) { (13, perde) } else { (perde, 13) };
                        let meio = (a * 12 / (a + b)).min(12);
                        Time {
                            nome: if t == 0 { "time_exemplo".into() } else { "time_lince".into() }, meu: t == 0, placar: a, metades: (meio, a - meio, 0),
                            jogadores: (0..5).map(|j| {
                                let k = if t == 0 && j == 0 { (kr * rounds).round() } else { (8.0 + rnd() * 14.0).round() };
                                Jogador { nick: nomes[t][j].into(), eu: t == 0 && j == 0, hs: 30.0 + (rnd() * 35.0).round(), mvps: (rnd() * 5.0).floor(), id: format!("00000000-0000-0000-0000-0000000000{t}{j}"), n: Numeros { rounds, mata: k, morre: (rounds * (0.55 + rnd() * 0.3)).round(), assiste: (rnd() * 8.0).floor(), adr: k * 4.4 + rnd() * 14.0, duplas: (k / 6.0).floor(), triplas: (k / 14.0).floor(), ..Default::default() } }
                            }).collect(),
                        }
                    }).collect();
                    Detalhe { eu, sala: m(15.0, 62.0, 6.0), posicao: 1 + (rnd() * 7.0) as u32, times }
                }),
            });
        }
        hoje.reverse();
        v.extend(hoje);
        dia += 1;
        fim -= 0;
    }
    v.truncate(n);
    v
}
