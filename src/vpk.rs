//! Lê as capturas de mapa que já vêm com o CS2, direto do pacote do jogo instalado.
//! Só leitura, só imagens, e nada é copiado para dentro do tab.

use std::{collections::BTreeMap, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}};
use crate::quadro::Plano;

const PASTA: &str = "panorama/images/map_icons/screenshots/1080p";
/// Imagens que o próprio CS2 usa no menu de mira: 2560 por 1440, com um inimigo no centro.
const DE_MIRA: &str = "panorama/images/crosshair";
const RADARES: &str = "panorama/images/overheadmaps";
const PLANOS: &str = "resource/overviews";
const MAX: u32 = 32 * 1024 * 1024;

#[derive(Clone, Debug)]
struct Entrada {
    inicio: Vec<u8>,
    pacote: u16,
    posicao: u32,
    tamanho: u32,
}

pub struct Capturas {
    csgo: PathBuf,
    itens: BTreeMap<String, Entrada>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Imagem {
    pub largura: u32,
    pub altura: u32,
    pub rgb: Vec<u8>,
}

/// Índice do VPK (versões 1 e 2): extensão, pasta e nome, cada um terminado em zero.
fn indice(d: &[u8]) -> Option<BTreeMap<String, Entrada>> {
    let u32_em = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    if u32_em(0)? != 0x55AA_1234 {
        return None;
    }
    let mut p = if u32_em(4)? == 2 { 28 } else { 12 };
    let texto = |p: &mut usize| {
        let n = d.get(*p..)?.iter().position(|b| *b == 0)?;
        let t = &d[*p..*p + n];
        *p += n + 1;
        Some(t)
    };
    let mut r = BTreeMap::new();
    loop {
        let ext = texto(&mut p)?;
        if ext.is_empty() { return Some(r) }
        loop {
            let pasta = texto(&mut p)?;
            if pasta.is_empty() { break }
            loop {
                let nome = texto(&mut p)?;
                if nome.is_empty() { break }
                let c = d.get(p..p + 18)?;
                let u16_em = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
                let n = u16_em(4) as usize;
                let inicio = d.get(p + 18..p + 18 + n)?;
                p += 18 + n;
                let chave = std::str::from_utf8(nome).ok().filter(|_| ext == b"vtex_c" || (ext == b"txt" && pasta == PLANOS.as_bytes())).and_then(|n| {
                    if ext == b"txt" { return n.strip_prefix("de_").map(|n| format!("plano:{n}")) }
                    if pasta == PASTA.as_bytes() { n.strip_prefix("de_")?.strip_suffix("_png").map(Into::into) }
                    else if pasta == DE_MIRA.as_bytes() { Some(format!("mira:{}", n.strip_prefix("xhair_")?.strip_suffix("_png")?)) }
                    else if pasta == RADARES.as_bytes() { Some(format!("radar:{}", n.strip_prefix("de_")?.strip_suffix("_radar_psd")?)) }
                    else { None }
                });
                if let Some(chave) = chave {
                    r.insert(chave, Entrada {
                        inicio: inicio.into(), pacote: u16_em(6),
                        posicao: u32::from_le_bytes(c[8..12].try_into().ok()?), tamanho: u32::from_le_bytes(c[12..16].try_into().ok()?),
                    });
                }
            }
        }
    }
}

/// A textura do CS2 guarda um PNG inteiro logo depois do cabeçalho.
fn png(b: &[u8]) -> Option<Imagem> {
    let ini = b.windows(8).take(64 * 1024).position(|w| w == b"\x89PNG\r\n\x1a\n")?;
    let mut d = png::Decoder::new_with_limits(std::io::Cursor::new(&b[ini..]), png::Limits { bytes: 64 << 20 });
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut l = d.read_info().ok()?;
    let mut buf = vec![0; l.output_buffer_size()?];
    let i = l.next_frame(&mut buf).ok()?;
    buf.truncate(i.buffer_size());
    let rgb = match i.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        _ => return None,
    };
    Some(Imagem { largura: i.width, altura: i.height, rgb })
}

/// Descompacta um bloco LZ4. `None` se os dados não baterem com o tamanho esperado.
fn lz4(s: &[u8], tamanho: usize) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(tamanho);
    let mut i = 0;
    let mais = |i: &mut usize, mut n: usize| {
        if n == 15 { loop { let c = *s.get(*i)?; *i += 1; n += c as usize; if c != 255 { break } } }
        Some(n)
    };
    while i < s.len() {
        let t = s[i] as usize;
        i += 1;
        let n = mais(&mut i, t >> 4)?;
        o.extend_from_slice(s.get(i..i.checked_add(n)?)?);
        i += n;
        if i >= s.len() { break }
        let volta = u16::from_le_bytes([s[i], *s.get(i + 1)?]) as usize;
        i += 2;
        let n = mais(&mut i, t & 15)? + 4;
        let ini = o.len().checked_sub(volta).filter(|_| volta > 0)?;
        if o.len() + n > tamanho { return None }
        for k in ini..ini + n { o.push(o[k]) }
    }
    (o.len() == tamanho).then_some(o)
}

fn ler_plano(t: &str) -> Plano {
    let n = |k: &str| t.lines().find_map(|l| { let mut p = l.split('"').skip(1).step_by(2); (p.next()? == k).then(|| p.next()?.trim().parse::<f32>().ok())? }).filter(|v| v.is_finite());
    let par = |a: &str, b: &str| Some((n(a)?, n(b)?));
    Plano { escala: n("scale").unwrap_or(5.0).clamp(1.0, 20.0), a: par("bombA_x", "bombA_y"), b: par("bombB_x", "bombB_y") }
}

impl Capturas {
    pub fn abrir(jogo: &Path) -> Option<Capturas> {
        let csgo = jogo.join("game\\csgo");
        let itens = indice(&std::fs::read(csgo.join("pak01_dir.vpk")).ok()?)?;
        (!itens.is_empty()).then_some(Capturas { csgo, itens })
    }

    fn bytes(&self, nome: &str, ate: u32) -> Option<Vec<u8>> {
        let e = self.itens.get(nome)?;
        let mut f = std::fs::File::open(self.csgo.join(format!("pak01_{:03}.vpk", e.pacote))).ok()?;
        f.seek(SeekFrom::Start(e.posicao as u64)).ok()?;
        let mut b = e.inicio.clone();
        f.take(e.tamanho.min(ate) as u64).read_to_end(&mut b).ok()?;
        Some(b)
    }

    /// Áreas de um mapa que dá para mostrar. Algumas capturas usam outro formato e ficam de fora.
    pub fn areas(&self, mapa: &str) -> Vec<String> {
        let de_mira = format!("mira:{mapa}");
        self.itens.contains_key(&de_mira).then_some(de_mira).into_iter().chain(self.itens.keys()
            .filter(|k| *k == mapa || k.strip_prefix(mapa).and_then(|r| r.strip_prefix('_')).is_some_and(|r| r.len() == 1 && r.as_bytes()[0].is_ascii_digit()))
            .filter(|k| self.bytes(k, 8192).is_some_and(|b| b.windows(4).any(|w| w == b"\x89PNG")))
            .cloned()).collect()
    }

    /// Mapa do radar: largura, altura e RGBA.
    pub fn radar(&self, mapa: &str) -> Option<(usize, usize, Vec<u8>)> {
        let b = self.bytes(&format!("radar:{mapa}"), MAX)?;
        // Cabeçalho do recurso; os pixels, compactados, vêm logo depois dele.
        let ini = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
        let (l, a) = (1024, 1024);
        let mut p = lz4(b.get(ini..)?, l * a * 4)?;
        p.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        Some((l, a, p))
    }

    /// Escala do mapa e lugar dos bombsites, do arquivo de texto que acompanha o radar.
    pub fn plano(&self, mapa: &str) -> Plano {
        let t = self.bytes(&format!("plano:{mapa}"), 64 * 1024).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        ler_plano(&t)
    }

    pub fn imagem(&self, nome: &str) -> Option<Imagem> {
        png(&self.bytes(nome, MAX)?)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn plano_do_radar() {
        let p = ler_plano("// x\n\"de_a\"\n{\n\t\"scale\"\t\"4.4\" // y\n\t\"bombA_x\" \"0.80\"\n\"bombA_y\" \"0.16\"\n}");
        assert_eq!(p, Plano { escala: 4.4, a: Some((0.8, 0.16)), b: None });
        assert_eq!(ler_plano("").escala, 5.0);
    }

    #[test]
    fn indice_quebrado_nao_derruba() {
        assert!(indice(&[]).is_none());
        assert!(indice(&0x55AA_1234u32.to_le_bytes()).is_none());
        let mut d = 0x55AA_1234u32.to_le_bytes().to_vec();
        d.extend([1, 0, 0, 0, 0, 0, 0, 0]);
        d.extend(b"vtex_c\0pasta\0nome\0cortado");
        assert!(indice(&d).is_none());
        assert!(png(b"nada aqui").is_none() && png(b"\x89PNG\r\n\x1a\nlixo").is_none());
    }

    #[test]
    fn lz4_de_um_bloco() {
        // Três letras soltas e uma cópia de seis bytes delas mesmas.
        assert_eq!(lz4(&[0x32, b'a', b'b', b'c', 3, 0], 9).unwrap(), b"abcabcabc");
        for ruim in [&[0x32, b'a'][..], &[0x10, b'a', 9, 0], &[0xff; 12], &[0x32, b'a', b'b', b'c', 0, 0]] {
            assert!(lz4(ruim, 9).is_none());
        }
    }

    #[test]
    #[ignore = "precisa do CS2 instalado"]
    fn mapas_de_verdade() {
        let c = Capturas::abrir(&crate::cs2::localizar().unwrap().pasta).unwrap();
        for m in crate::visor::MAPAS {
            let a = c.areas(m.0);
            println!("{:10} {a:?}", m.0);
            assert!(a.iter().any(|x| x == m.1), "{} sem {}", m.0, m.1);
            let i = c.imagem(&a[0]).unwrap();
            assert!(i.largura >= 1920 && i.rgb.len() == (i.largura * i.altura * 3) as usize);
            assert_eq!(c.radar(m.0).unwrap().2.len(), 1024 * 1024 * 4);
        }
    }
}
