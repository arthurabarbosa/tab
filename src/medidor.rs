//! FPS medido pelo próprio CS2. Ao fim de cada partida o jogo escreve no console um relatório
//! com a média e o 1% ("FPS: Avg=..., P1=..."). O tab só lê esse texto depois que o jogo
//! fecha: nada observa o jogo enquanto ele roda.

use crate::win;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Pede ao CS2 para gravar o console num arquivo. O nome da opção mudou entre versões do
/// jogo, e a que não existir é ignorada.
pub const OPCOES: &str = "-condebug -con_logfile console.log";
const LIMITE: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Medicao {
    pub quando: u64,
    pub segundos: u32,
    pub mapa: String,
    pub media: f32,
    pub p1: f32,
    pub quadros: u32,
    /// Ajustes ligados na hora, para comparar o que mudou.
    pub ajustes: Vec<String>,
    pub video: String,
}

/// "12/27 00:31:07 [VProf] ..." → segundos desde 1970, no ano dado. O log não traz o ano.
fn hora(linha: &str, ano: i64) -> Option<u64> {
    let b = linha.as_bytes();
    if b.len() < 14 || b[2] != b'/' || b[5] != b' ' || b[8] != b':' || b[11] != b':' {
        return None;
    }
    let n = |i: usize| linha.get(i..i + 2)?.parse::<i64>().ok();
    let (mes, dia, h, m, s) = (n(0)?, n(3)?, n(6)?, n(9)?, n(12)?);
    win::unix_local(ano, mes, dia, h, m, s)
}

fn numero(linha: &str, chave: &str) -> Option<f32> {
    let r = linha[linha.find(chave)? + chave.len()..].trim_start();
    let fim = r.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(r.len());
    r[..fim].trim_end_matches('.').parse().ok().filter(|n: &f32| n.is_finite() && *n > 0.0 && *n < 1e9)
}

/// Lê o console. `agora` serve de data quando a linha não traz a sua.
pub fn ler(texto: &str, agora: u64) -> Vec<Medicao> {
    let ano = win::data_local(agora).0 as i64;
    let (mut mapa, mut quadros, mut v) = (String::new(), 0u32, vec![]);
    for l in texto.lines() {
        if let Some(i) = l.find("Map: \"") {
            mapa = l[i + 6..].split('"').next().unwrap_or("").rsplit('/').next().unwrap_or("").trim_start_matches("de_").to_lowercase();
        } else if l.contains("Summary of ") {
            quadros = numero(l, "Summary of ").unwrap_or(0.0) as u32;
        } else if l.contains("Avg=") && let (Some(media), Some(p1)) = (numero(l, "Avg="), numero(l, "P1=")) && media < 100_000.0 && p1 <= media {
            let quando = hora(l, ano).map(|t| if t > agora + 86400 { hora(l, ano - 1).unwrap_or(agora) } else { t }).unwrap_or(agora);
            v.push(Medicao { quando, segundos: (quadros as f32 / media) as u32, mapa: mapa.clone(), media, p1, quadros, ..Default::default() });
            quadros = 0;
        }
    }
    // Entrar e sair do menu também gera relatório: menos de um minuto não é partida.
    v.retain(|m| m.quadros == 0 || m.segundos >= 60);
    v
}

/// Lugares onde o CS2 já gravou o console, conforme a versão.
fn arquivos(jogo: &Path) -> Vec<PathBuf> {
    ["game\\csgo\\console.log", "game\\console.log", "game\\bin\\win64\\console.log", "console.log"].iter().map(|p| jogo.join(p)).filter(|p| p.is_file()).collect()
}

fn texto_do_log(p: &Path) -> Option<(String, u64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p).ok()?;
    let m = f.metadata().ok()?;
    // Um log esquecido por meses: só o fim interessa.
    f.seek(SeekFrom::Start(m.len().saturating_sub(LIMITE))).ok()?;
    let mut b = vec![];
    f.take(LIMITE).read_to_end(&mut b).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((String::from_utf8_lossy(&b).into_owned(), t))
}

/// Junta o que há de novo. Relatório repetido (mesmos números e quadros) não entra de novo.
pub fn juntar(todas: &mut Vec<Medicao>, novas: Vec<Medicao>, retrato: &dyn Fn() -> (Vec<String>, String)) -> usize {
    let antes = todas.len();
    for mut n in novas {
        if todas.iter().any(|m| (m.media, m.p1, m.quadros) == (n.media, n.p1, n.quadros)) {
            continue;
        }
        // O retrato é de agora: só vale para o que acabou de acontecer.
        if win::agora().saturating_sub(n.quando) < 12 * 3600 {
            (n.ajustes, n.video) = retrato();
        }
        todas.push(n);
    }
    let n = todas.len() - antes;
    todas.sort_by_key(|m| m.quando);
    let sobra = todas.len().saturating_sub(300);
    todas.drain(..sobra);
    n
}

pub fn recolher(jogo: &Path, retrato: &dyn Fn() -> (Vec<String>, String)) -> usize {
    let mut todas = abrir();
    let n = arquivos(jogo).iter().filter_map(|p| texto_do_log(p)).map(|(t, q)| juntar(&mut todas, ler(&t, q), retrato)).sum();
    if n > 0 {
        let _ = salvar(&todas);
    }
    n
}

const ARQ: &str = "medicoes.json";

pub fn abrir() -> Vec<Medicao> {
    win::ler_json(ARQ).unwrap_or_default()
}

pub fn salvar(v: &[Medicao]) -> Result<(), String> {
    win::gravar_json(ARQ, &v)
}

#[cfg(test)]
mod testes {
    use super::*;

    const LOG: &str = "12/26 22:01:10 [Client] Map: \"de_mirage\"\n12/26 22:40:03 [VProf] -- Performance report --\n\
        12/26 22:40:03 [VProf] Summary of 546846 frames and 2280 1-second intervals.  (12 frames excluded from analysis.)\n12/26 22:40:03 [VProf] FPS: Avg=239.8, P1=121.4\n\
        12/26 22:41:00 [Client] Map: \"de_nuke\"\n12/26 22:41:20 [VProf] Summary of 900 frames.  (0 frames excluded from analysis.)\n12/26 22:41:20 [VProf] FPS: Avg=300.0, P1=200.0\n";

    #[test]
    fn le_o_relatorio_do_jogo() {
        let agora = win::unix_local(2026, 12, 27, 1, 0, 0).unwrap();
        let v = ler(LOG, agora);
        assert_eq!(v.len(), 1, "sair em 3 segundos não é partida");
        assert_eq!((v[0].media, v[0].p1, v[0].mapa.as_str(), v[0].segundos), (239.8, 121.4, "mirage", 2280));
        assert_eq!(win::data_local(v[0].quando), (2026, 12, 26, 22, 40));
        // Virada de ano: dezembro lido em janeiro é do ano passado.
        let v = ler(LOG, win::unix_local(2027, 1, 2, 1, 0, 0).unwrap());
        assert_eq!(win::data_local(v[0].quando).0, 2026);
    }

    #[test]
    fn aceita_relatorio_colado_e_ignora_lixo() {
        let v = ler("FPS: Avg=436.2, P1=179.9", 1_800_000_000);
        assert_eq!((v[0].media, v[0].p1, v[0].quando), (436.2, 179.9, 1_800_000_000));
        for t in ["", "Avg=, P1=", "Avg=abc, P1=9", "Avg=0, P1=0", "P1=5", "é/é Avg=1e9, P1=2"] {
            assert!(ler(t, 1).iter().all(|m| m.media > 0.0 && m.media < 100_000.0), "{t}");
        }
    }

    #[test]
    fn nao_repete_relatorio() {
        let mut t = vec![];
        let r = || (vec!["usb".to_string()], String::new());
        assert_eq!(juntar(&mut t, ler(LOG, win::agora()), &r), 1);
        assert_eq!(juntar(&mut t, ler(LOG, win::agora()), &r), 0);
    }
}
