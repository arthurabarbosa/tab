//! Leitura da máquina: as peças e o que o Windows diz delas.

use crate::win::{self, Raiz::*, Tela};

#[derive(Clone, Debug, Default)]
pub struct Maquina {
    pub cpu: String,
    pub gpu: String,
    /// Idade do driver em dias.
    pub driver_dias: Option<i64>,
    pub ram_total: u64,
    pub pentes: Vec<Pente>,
    pub windows: String,
    pub tela: Tela,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pente {
    pub mb: u32,
    pub nominal: u32,
    pub atual: u32,
}

/// Tipo 17 do SMBIOS: cada pente com a velocidade que suporta e a que está usando.
pub fn ler_pentes(b: &[u8]) -> Vec<Pente> {
    let mut v = vec![];
    let mut i = 8;
    while i + 4 <= b.len() {
        let (tipo, tam) = (b[i], b[i + 1] as usize);
        if tam < 4 || i + tam > b.len() {
            break;
        }
        let e = &b[i..i + tam];
        let w = |o: usize| if o + 2 <= tam { u16::from_le_bytes([e[o], e[o + 1]]) as u32 } else { 0 };
        let dw = |o: usize| if o + 4 <= tam { w(o) | w(o + 2) << 16 } else { 0 };
        if tipo == 17 {
            let mb = match w(0x0C) {
                0 | 0xFFFF => 0,
                0x7FFF => dw(0x1C) & 0x7FFF_FFFF,
                n if n & 0x8000 != 0 => (n & 0x7FFF) / 1024,
                n => n,
            };
            // 0xFFFF manda ler o campo estendido (DDR5 muito rápida).
            let vel = |o, ext| if w(o) == 0xFFFF { dw(ext) } else { w(o) };
            if mb > 0 {
                v.push(Pente { mb, nominal: vel(0x15, 0x54), atual: vel(0x20, 0x58) });
            }
        }
        if tipo == 127 {
            break;
        }
        // Depois da parte fixa vêm textos, fechados por dois zeros.
        i += tam;
        while i + 1 < b.len() && (b[i] != 0 || b[i + 1] != 0) {
            i += 1;
        }
        i += 2;
    }
    v
}

/// Dias desde 1970 (algoritmo civil de Howard Hinnant).
fn dias(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ae = a - era * 400;
    let da = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + ae * 365 + ae / 4 - ae / 100 + da - 719468
}

pub fn maquina() -> Maquina {
    let video = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    // A placa de verdade é a que declara mais memória; monitores virtuais não declaram nenhuma.
    let gpu = (0..12)
        .map(|i| format!("{video}\\{i:04}"))
        .filter_map(|k| Some((win::reg_texto(Maquina, &k, "DriverDesc")?, k)))
        .max_by_key(|(n, k)| {
            let fab = win::reg_texto(Maquina, k, "ProviderName").unwrap_or_default().to_lowercase();
            let virt = n.to_lowercase().contains("virtual") as i32;
            let marca = ["advanced micro", "amd", "nvidia"].iter().any(|m| fab.contains(m)) as i32;
            marca * 2 - virt * 4 + fab.contains("intel") as i32
        });
    let (gpu, k) = gpu.unwrap_or_default();
    let data = win::reg_texto(Maquina, &k, "DriverDate").and_then(|d| {
        let p: Vec<i64> = d.split('-').filter_map(|x| x.parse().ok()).collect();
        (p.len() == 3).then(|| dias(p[2], p[0], p[1]))
    });
    let nt = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = win::reg_texto(Maquina, nt, "CurrentBuildNumber").unwrap_or_default();
    // O registro ainda diz "Windows 10" no 11.
    let nome = win::reg_texto(Maquina, nt, "ProductName").unwrap_or_default();
    let nome = if build.parse::<u32>().unwrap_or(0) >= 22000 { nome.replace("Windows 10", "Windows 11") } else { nome };
    Maquina {
        cpu: win::reg_texto(Maquina, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default().trim().into(),
        driver_dias: data.map(|d| win::agora() as i64 / 86400 - d),
        gpu,
        ram_total: win::memoria().1,
        pentes: ler_pentes(&win::smbios()),
        windows: format!("{nome} · {build}"),
        tela: win::tela(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn datas() {
        assert_eq!(dias(1970, 1, 1), 0);
        assert_eq!(dias(2024, 2, 29), 19782);
        assert_eq!(dias(2026, 12, 26), 20813);
    }

    #[test]
    fn smbios_quebrado_nao_derruba() {
        assert!(ler_pentes(&[]).is_empty());
        assert!(ler_pentes(&[0; 20]).is_empty());
        let mut b = vec![0u8; 8];
        b.extend([17, 200, 0, 0]); // diz ter 200 bytes e não tem
        assert!(ler_pentes(&b).is_empty());
    }

    #[test]
    fn esta_maquina() {
        let m = maquina();
        println!("{m:#?}");
        assert!(!m.cpu.is_empty() && !m.gpu.is_empty() && m.tela.hz > 0);
        assert!(!m.pentes.is_empty());
    }
}
