//! Miras do CS2: lê todos os formatos de código, converte os antigos e escreve no atual.
//!
//! Em 23/09/2026 a Valve passou a medir a mira em pixels e deixou de aceitar os códigos
//! `CSGO-...` antigos. O desenho dos bytes está documentado em
//! github.com/akiver/csgo-sharecode (doc/code_layout.md).

const ALFABETO: &[u8; 57] = b"ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";

#[derive(Clone, Debug, PartialEq)]
pub struct Mira {
    pub estilo: u8,
    pub comprimento: u8,
    pub espessura: u8,
    pub vao: i16,
    pub ponto: bool,
    pub em_t: bool,
    pub recuo: bool,
    /// 0 sem contorno, 1 inteiro, 2 metade
    pub contorno: u8,
    pub cor: [u8; 4],
    pub cor_contorno: [u8; 4],
    /// Altura de tela em que os pixels foram escolhidos; o jogo reescala a partir dela.
    pub altura: u16,
    pub limite_abertura: u8,
    pub distancia: u8,
    /// Em centésimos.
    pub alfa_dentro: u8,
    pub alfa_fora: u8,
    pub divisao: u8,
}

fn para_bytes(texto: &str, n: usize) -> Option<Vec<u8>> {
    let mut b = vec![0u8; n]; // big-endian
    for c in texto.bytes().rev() {
        let mut vai = ALFABETO.iter().position(|a| *a == c)? as u32;
        for x in b.iter_mut().rev() {
            vai += *x as u32 * 57;
            *x = vai as u8;
            vai >>= 8;
        }
        if vai != 0 {
            return None;
        }
    }
    let soma = b[1..].iter().fold(0u8, |s, x| s.wrapping_add(*x));
    (soma == b[0]).then_some(b)
}

/// Escala antiga para pixels. Confere com quem o próprio jogo converteu:
/// tamanho 2, espessura 0.5 e vão -3 viraram 4, 1 e 2 em 1080p.
fn px(v: f32, altura: u16) -> f32 {
    (v * altura as f32 / 480.0).floor()
}

/// `altura` só importa para códigos anteriores a setembro de 2026, que não a guardavam.
pub fn ler(codigo: &str, altura: u16) -> Result<Mira, &'static str> {
    const RUIM: &str = "Este código de mira não é válido. Confira se copiou inteiro.";
    let c = codigo.trim();
    if let Some(r) = c.strip_prefix("CSGO") {
        let t: String = r.chars().filter(|c| *c != '-').collect();
        if t.len() != 25 {
            return Err(RUIM);
        }
        let b = para_bytes(&t, 18).ok_or(RUIM)?;
        return match b[1] {
            1 => Ok(antiga(&b, altura)),
            3 | 4 => Ok(intermediaria(&b)),
            _ => Err("Não conheço esta versão de código de mira."),
        };
    }
    let t = c.strip_prefix("CS").filter(|t| t.len() == 44).ok_or(RUIM)?;
    let b = para_bytes(t, 32).ok_or(RUIM)?;
    if b[1] != 1 {
        return Err("Não conheço esta versão de código de mira.");
    }
    let campo = u32::from_le_bytes([b[18], b[19], b[20], b[21]]);
    Ok(Mira {
        altura: u16::from_le_bytes([b[2], b[3]]),
        estilo: b[4] & 31,
        recuo: b[4] & 32 != 0,
        ponto: b[4] & 64 != 0,
        em_t: b[4] & 128 != 0,
        cor: [b[5], b[6], b[7], b[8]],
        cor_contorno: [b[9], b[10], b[11], b[12]],
        espessura: (b[13] & 63).min(32),
        contorno: b[13] >> 6,
        vao: i16::from_le_bytes([b[14], b[15]]),
        comprimento: b[16],
        limite_abertura: b[17],
        distancia: (campo & 127) as u8,
        alfa_dentro: (campo >> 7 & 127) as u8,
        alfa_fora: (campo >> 14 & 127) as u8 + 30,
        divisao: (campo >> 21 & 127) as u8,
    })
}

fn antiga(b: &[u8], altura: u16) -> Mira {
    let dec = |i: usize| b[i] as i8 as f32 / 10.0;
    let cor = match b[10] & 7 {
        0 => [255, 0, 0],
        1 => [0, 255, 0],
        2 => [255, 255, 0],
        3 => [0, 0, 255],
        4 => [0, 255, 255],
        _ => [b[4], b[5], b[6]],
    };
    Mira {
        estilo: b[13] >> 1 & 7,
        comprimento: px(b[14] as f32 / 10.0, altura).clamp(1.0, 255.0) as u8,
        espessura: px(b[12] as f32 / 10.0, altura).clamp(1.0, 32.0) as u8,
        // O zero antigo já ficava 4 unidades longe do centro.
        vao: px(dec(2) + 4.0, altura).max(0.0) as i16,
        ponto: b[13] & 16 != 0,
        em_t: b[13] & 128 != 0,
        recuo: b[8] & 128 != 0,
        // Ligado com espessura zero não aparecia.
        contorno: (b[10] & 8 != 0 && b[3] > 0) as u8,
        cor: [cor[0], cor[1], cor[2], if b[13] & 64 != 0 { b[7] } else { 200 }],
        cor_contorno: [0, 0, 0, 255],
        altura,
        limite_abertura: 255,
        distancia: b[8] & 7,
        alfa_dentro: (b[10] >> 4).min(10) * 10,
        alfa_fora: ((b[11] & 15).min(10) * 10).max(30),
        divisao: (b[11] >> 4).min(10) * 10,
    }
}

fn intermediaria(b: &[u8]) -> Mira {
    let campo = u32::from_le_bytes([b[10], b[11], b[12], b[13]]);
    Mira {
        estilo: b[2] & 15,
        recuo: b[2] & 16 != 0,
        contorno: if b[1] == 3 { b[2] >> 5 & 1 } else { (campo >> 28 & 3) as u8 },
        ponto: b[2] & 64 != 0,
        em_t: b[2] & 128 != 0,
        cor: [b[3], b[4], b[5], b[6]],
        cor_contorno: [0, 0, 0, 255],
        vao: b[7] as i16,
        comprimento: b[8],
        limite_abertura: b[9],
        distancia: (campo & 127) as u8,
        alfa_dentro: (campo >> 7 & 31) as u8 * 5,
        alfa_fora: (campo >> 12 & 15) as u8 * 5 + 30,
        divisao: (campo >> 16 & 127) as u8,
        espessura: (campo >> 23 & 31) as u8,
        altura: u16::from_le_bytes([b[14], b[15]]),
    }
}

impl Mira {
    /// Código no formato que o CS2 aceita hoje.
    pub fn codigo(&self) -> String {
        let mut b = [0u8; 32];
        b[1] = 1;
        b[2..4].copy_from_slice(&self.altura.to_le_bytes());
        b[4] = self.estilo & 31 | (self.recuo as u8) << 5 | (self.ponto as u8) << 6 | (self.em_t as u8) << 7;
        b[5..9].copy_from_slice(&self.cor);
        b[9..13].copy_from_slice(&self.cor_contorno);
        b[13] = self.espessura.min(32) | self.contorno << 6;
        b[14..16].copy_from_slice(&self.vao.to_le_bytes());
        b[16] = self.comprimento;
        b[17] = self.limite_abertura;
        let campo = (self.distancia & 127) as u32
            | (self.alfa_dentro.min(100) as u32) << 7
            | (self.alfa_fora.clamp(30, 100) - 30) as u32 * (1 << 14)
            | (self.divisao.min(100) as u32) << 21;
        b[18..22].copy_from_slice(&campo.to_le_bytes());
        b[22] = 90; // ponto da luneta no tamanho normal
        b[0] = b[1..].iter().fold(0u8, |s, x| s.wrapping_add(*x));
        let mut s = String::from("CS");
        for _ in 0..44 {
            let mut resto = 0u32;
            for x in b.iter_mut() {
                let v = resto << 8 | *x as u32;
                *x = (v / 57) as u8;
                resto = v % 57;
            }
            s.push(ALFABETO[resto as usize] as char);
        }
        s
    }

    /// As variáveis que o CS2 grava, com os nomes de hoje.
    pub fn variaveis(&self) -> Vec<(&'static str, String)> {
        let cent = |v: u8| format!("{}", v as f32 / 100.0);
        vec![
            ("cl_crosshairstyle", self.estilo.to_string()),
            ("cl_crosshair_length", self.comprimento.to_string()),
            ("cl_crosshair_thickness", self.espessura.to_string()),
            ("cl_crosshair_gap", self.vao.to_string()),
            ("cl_crosshair_screen_height", self.altura.to_string()),
            ("cl_crosshairdot", self.ponto.to_string()),
            ("cl_crosshair_t", self.em_t.to_string()),
            ("cl_crosshair_recoil", self.recuo.to_string()),
            ("cl_crosshair_drawoutline", self.contorno.to_string()),
            ("cl_crosshaircolor_r", self.cor[0].to_string()),
            ("cl_crosshaircolor_g", self.cor[1].to_string()),
            ("cl_crosshaircolor_b", self.cor[2].to_string()),
            ("cl_crosshaircolor_a", self.cor[3].to_string()),
            ("cl_crosshairoutline_r", self.cor_contorno[0].to_string()),
            ("cl_crosshairoutline_g", self.cor_contorno[1].to_string()),
            ("cl_crosshairoutline_b", self.cor_contorno[2].to_string()),
            ("cl_crosshairoutline_a", self.cor_contorno[3].to_string()),
            ("cl_crosshair_dynamic_spread_limit", self.limite_abertura.to_string()),
            ("cl_crosshair_dynamic_splitdist", self.distancia.to_string()),
            ("cl_crosshair_dynamic_splitalpha_innermod", cent(self.alfa_dentro)),
            ("cl_crosshair_dynamic_splitalpha_outermod", cent(self.alfa_fora)),
            ("cl_crosshair_dynamic_maxdist_splitratio", cent(self.divisao)),
        ]
    }

    /// Remonta a mira a partir do que está gravado, para mostrar a que a pessoa usa.
    pub fn de_variaveis(ler: impl Fn(&str) -> Option<String>) -> Option<Mira> {
        let n = |k: &str| ler(k)?.parse::<f32>().ok();
        let sim = |k: &str| ler(k).is_some_and(|v| v == "true" || v == "1");
        let cor = |p: &str| Some([n(&format!("{p}_r"))? as u8, n(&format!("{p}_g"))? as u8, n(&format!("{p}_b"))? as u8, n(&format!("{p}_a"))? as u8]);
        Some(Mira {
            estilo: n("cl_crosshairstyle")? as u8,
            comprimento: n("cl_crosshair_length")? as u8,
            espessura: n("cl_crosshair_thickness")? as u8,
            vao: n("cl_crosshair_gap")? as i16,
            altura: n("cl_crosshair_screen_height")? as u16,
            ponto: sim("cl_crosshairdot"),
            em_t: sim("cl_crosshair_t"),
            recuo: sim("cl_crosshair_recoil"),
            contorno: n("cl_crosshair_drawoutline").unwrap_or(0.0) as u8,
            cor: cor("cl_crosshaircolor")?,
            cor_contorno: cor("cl_crosshairoutline").unwrap_or([0, 0, 0, 255]),
            limite_abertura: n("cl_crosshair_dynamic_spread_limit").unwrap_or(255.0) as u8,
            distancia: n("cl_crosshair_dynamic_splitdist").unwrap_or(3.0) as u8,
            alfa_dentro: (n("cl_crosshair_dynamic_splitalpha_innermod").unwrap_or(0.0) * 100.0).round() as u8,
            alfa_fora: (n("cl_crosshair_dynamic_splitalpha_outermod").unwrap_or(1.0) * 100.0).round() as u8,
            divisao: (n("cl_crosshair_dynamic_maxdist_splitratio").unwrap_or(1.0) * 100.0).round() as u8,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn codigo_atual_ida_e_volta() {
        // Exemplo publicado na documentação do formato.
        let c = "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe";
        let m = ler(c, 1080).unwrap();
        assert_eq!((m.estilo, m.ponto, m.em_t, m.contorno), (2, true, false, 0));
        assert_eq!((m.vao, m.comprimento, m.espessura, m.altura), (0, 5, 1, 768));
        assert_eq!((m.limite_abertura, m.distancia, m.alfa_dentro, m.alfa_fora, m.divisao), (181, 3, 100, 35, 0));
        assert_eq!(m.cor, [255, 0, 0, 255]);
        assert_eq!(m.codigo(), c);
    }

    #[test]
    fn codigo_antigo_vira_pixels() {
        // ropz: tamanho 2, espessura 0.5, vão -3 em 1080p. O jogo converteu para 4, 1 e 2.
        let m = ler("CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA", 1080).unwrap();
        assert_eq!((m.estilo, m.comprimento, m.espessura, m.vao), (4, 4, 1, 2));
        // donk: cor própria, tamanho 1, espessura 1.5, vão -4.
        let m = ler("CSGO-P4yuH-FPFL8-2xD9G-n4qUn-QT43L", 960).unwrap();
        assert_eq!((m.comprimento, m.espessura, m.vao, m.cor), (2, 3, 0, [0, 255, 165, 255]));
        assert_eq!(ler(&m.codigo(), 0).unwrap(), m);
    }

    #[test]
    fn recusa_lixo() {
        for c in ["", "CS", "CSGO-", "CSGO-P4yuH-FPFL8-2xD9G-n4qUn-QT43M", "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRf", "oi", "CSGO-00000-00000-00000-00000-00000", "CSé"] {
            assert!(ler(c, 1080).is_err(), "{c}");
        }
    }
}
