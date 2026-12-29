//! Demo de uma partida da FACEIT.
//!
//! A FACEIT só entrega o arquivo direto a apps aprovados, e fechou os pedidos novos. Então
//! o tab abre a página da partida, onde fica o botão oficial, espera o arquivo aparecer em
//! Downloads e o deixa descompactado em `replays`, pronto para o CS2.

use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const ESPERA: Duration = Duration::from_secs(15 * 60);
/// Nenhuma demo chega perto disso; protege o disco de um arquivo malfeito.
const MAXIMO: u64 = 3 << 30;

/// A FACEIT só deixa baixar demo de partida dos últimos 30 dias.
pub fn existe(fim: u64, agora: u64) -> bool {
    agora.saturating_sub(fim) < 30 * 86400
}

/// Nome da demo sem extensão: "faceit_mirage_0a1b2c3d".
pub fn nome(mapa: &str, partida: &str) -> String {
    let so = |t: &str, n: usize| t.chars().filter(char::is_ascii_alphanumeric).take(n).collect::<String>();
    // O código da FACEIT começa com "1-", igual em todas.
    format!("faceit_{}_{}", so(mapa, 16), so(partida.split_once('-').map_or(partida, |x| x.1), 8))
}

pub fn pasta(jogo: &Path) -> PathBuf {
    jogo.join("game\\csgo\\replays")
}

pub fn pronta(jogo: &Path, nome: &str) -> bool {
    pasta(jogo).join(format!("{nome}.dem")).is_file()
}

/// O que colar no console do CS2.
pub fn comando(nome: &str) -> String {
    format!("playdemo replays/{nome}")
}

/// O arquivo desta partida, se o navegador já terminou de baixar.
fn achar(downloads: &Path, partida: &str) -> Option<PathBuf> {
    std::fs::read_dir(downloads).ok()?.flatten().map(|e| e.path()).find(|p| {
        let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        // Enquanto baixa, o nome termina em .crdownload ou .part.
        n.contains(&partida.to_lowercase()) && [".dem", ".dem.gz", ".dem.zst"].iter().any(|f| n.ends_with(f))
    })
}

fn abrir(p: &Path) -> Result<Box<dyn Read>, String> {
    let f = || File::open(p).map(BufReader::new).map_err(|e| e.to_string());
    Ok(match p.extension().and_then(|e| e.to_str()) {
        Some("gz") => Box::new(flate2::read::GzDecoder::new(f()?)),
        Some("zst") => Box::new(ruzstd::decoding::StreamingDecoder::new(f()?).map_err(|e| e.to_string())?),
        _ => Box::new(f()?),
    })
}

/// Descompacta para `replays`. Só ganha o nome final depois de inteira.
fn guardar(origem: &Path, jogo: &Path, nome: &str) -> Result<(), String> {
    let pasta = pasta(jogo);
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    let (parcial, final_) = (pasta.join(format!("{nome}.parcial")), pasta.join(format!("{nome}.dem")));
    let copiar = || -> Result<(), String> {
        let mut de = abrir(origem)?.take(MAXIMO);
        let mut inicio = [0u8; 8];
        de.read_exact(&mut inicio).map_err(|_| "o arquivo da demo está vazio")?;
        // PBDEMS2 é a assinatura das demos do CS2.
        if &inicio[..7] != b"PBDEMS2" { return Err("esse arquivo não é uma demo de CS2".into()) }
        let mut para = BufWriter::new(File::create(&parcial).map_err(|e| e.to_string())?);
        para.write_all(&inicio).map_err(|e| e.to_string())?;
        std::io::copy(&mut de, &mut para).map_err(|e| e.to_string())?;
        para.flush().map_err(|e| e.to_string())
    };
    let r = copiar().and_then(|_| std::fs::rename(&parcial, &final_).map_err(|e| e.to_string()));
    if r.is_err() { let _ = std::fs::remove_file(&parcial); }
    r
}

/// Espera a demo aparecer em Downloads. O arquivo baixado continua lá.
pub fn esperar(downloads: &Path, jogo: &Path, partida: &str, nome: &str) -> Result<(), String> {
    esperar_ate(downloads, jogo, partida, nome, ESPERA, Duration::from_secs(2))
}

fn esperar_ate(downloads: &Path, jogo: &Path, partida: &str, nome: &str, prazo: Duration, passo: Duration) -> Result<(), String> {
    let inicio = Instant::now();
    let mut antes = 0;
    while inicio.elapsed() < prazo {
        if let Some(p) = achar(downloads, partida) {
            let t = p.metadata().map_or(0, |m| m.len());
            // O mesmo tamanho duas vezes seguidas: o navegador terminou.
            if t > 0 && t == antes { return guardar(&p, jogo, nome) }
            antes = t;
        }
        std::thread::sleep(passo);
    }
    Err("a demo não chegou em Downloads".into())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn demo_vale_trinta_dias() {
        assert!(existe(100 * 86400, 129 * 86400) && !existe(100 * 86400, 131 * 86400));
    }

    #[test]
    fn demo_baixada_vai_pronta_para_o_jogo() {
        let raiz = std::env::temp_dir().join(format!("tab-demo-{}", std::process::id()));
        let (baixa, jogo) = (raiz.join("Downloads"), raiz.join("jogo"));
        std::fs::create_dir_all(&baixa).unwrap();
        let id = "1-0a1b2c3d-b0d0-4471-b25c-0e7468ab1eb1";
        let n = nome("mirage", id);
        assert_eq!((n.as_str(), comando(&n)), ("faceit_mirage_0a1b2c3d", "playdemo replays/faceit_mirage_0a1b2c3d".into()));
        let corpo = [b"PBDEMS2\0".as_slice(), &[7; 5000]].concat();
        let ir = || esperar_ate(&baixa, &jogo, id, &n, Duration::from_millis(400), Duration::from_millis(5));

        // Baixando ainda, ou de outra partida: não conta.
        std::fs::write(baixa.join(format!("{id}-1-1.dem.gz.crdownload")), &corpo).unwrap();
        std::fs::write(baixa.join("1-outra-1-1.dem"), &corpo).unwrap();
        assert!(ir().is_err() && !pronta(&jogo, &n));

        let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        gz.write_all(&corpo).unwrap();
        let arq = baixa.join(format!("{id}-1-1.dem.gz"));
        std::fs::write(&arq, gz.finish().unwrap()).unwrap();
        ir().unwrap();
        assert!(pronta(&jogo, &n) && arq.exists());
        assert_eq!(std::fs::read(pasta(&jogo).join(format!("{n}.dem"))).unwrap(), corpo);

        std::fs::remove_file(&arq).unwrap();
        std::fs::remove_dir_all(pasta(&jogo)).unwrap();
        let zst = ruzstd::encoding::compress_to_vec(corpo.as_slice(), ruzstd::encoding::CompressionLevel::Fastest);
        std::fs::write(baixa.join(format!("{id}-1-1.dem.zst")), zst).unwrap();
        ir().unwrap();
        assert_eq!(std::fs::read(pasta(&jogo).join(format!("{n}.dem"))).unwrap(), corpo);

        // Coisa que não é demo não entra na pasta do jogo.
        std::fs::write(baixa.join(format!("{id}-1-1.dem.zst")), b"oi").unwrap();
        std::fs::remove_dir_all(pasta(&jogo)).unwrap();
        assert!(ir().is_err() && !pronta(&jogo, &n));
        let _ = std::fs::remove_dir_all(raiz);
    }
}
