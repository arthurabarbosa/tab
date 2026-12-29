//! Configs de jogadores profissionais e a troca segura entre a deles e a sua.
//!
//! Os valores vêm das páginas públicas do CSDB.gg, uma por jogador, com a data da última
//! revisão. São poucas de propósito: os termos do site permitem citar com link, não copiar
//! a base inteira. Para acrescentar alguém, some um item em `PROS` com página e data.

use crate::{
    cs2::{Chaves, Jogo},
    mira::{self, Mira},
    win,
};
use serde::{Deserialize, Serialize};

pub struct V {
    pub msaa: &'static str,
    pub cmaa: &'static str,
    pub sombra: &'static str,
    pub sombra_din: &'static str,
    pub textura: &'static str,
    pub filtro: &'static str,
    pub shader: &'static str,
    pub particula: &'static str,
    pub oclusao: &'static str,
    pub hdr: &'static str,
}

pub struct Pro {
    pub nome: &'static str,
    pub time: &'static str,
    pub pagina: &'static str,
    pub revisado: &'static str,
    pub dpi: u32,
    pub sens: f32,
    pub zoom: &'static str,
    pub largura: u32,
    pub altura: u16,
    pub fps_max: u32,
    pub mira: &'static str,
    /// fov, x, y, z
    pub visao: [&'static str; 4],
    pub video: V,
}

pub static PROS: &[Pro] = &[
    Pro {
        nome: "donk", time: "Spirit", pagina: "https://csdb.gg/players/donk/", revisado: "11/12/2026",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, fps_max: 600,
        mira: "CSGO-P4yuH-FPFL8-2xD9G-n4qUn-QT43L",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "ZywOo", time: "Vitality", pagina: "https://csdb.gg/players/zywoo/", revisado: "15/12/2026",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1024, altura: 768, fps_max: 400,
        mira: "CSGO-nCfX7-54ue9-aC5eV-6Womf-Q6izO",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "3", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "m0NESY", time: "Falcons", pagina: "https://csdb.gg/players/m0nesy/", revisado: "11/12/2026",
        dpi: 400, sens: 2.3, zoom: "1", largura: 1280, altura: 960, fps_max: 999,
        mira: "CSGO-kNweN-Y49Xt-wFjGv-CeNoB-JG8nM",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "KSCERATO", time: "FURIA", pagina: "https://csdb.gg/players/kscerato/", revisado: "15/12/2026",
        dpi: 800, sens: 1.337, zoom: "1", largura: 1280, altura: 960, fps_max: 1000,
        mira: "CSGO-4GcWT-LneR7-JO42z-8DjaL-PiKPJ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "FalleN", time: "FURIA", pagina: "https://csdb.gg/players/fallen/", revisado: "15/12/2026",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1280, altura: 960, fps_max: 400,
        mira: "CSGO-ssxCh-Y9LFi-B9amu-NWkZo-ObaAB",
        visao: ["60", "1", "1", "-1"],
        video: V { msaa: "0", cmaa: "1", sombra: "2", sombra_din: "1", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "molodoy", time: "FURIA", pagina: "https://csdb.gg/players/molodoy/", revisado: "13/12/2026",
        dpi: 400, sens: 1.9, zoom: "1", largura: 1280, altura: 960, fps_max: 999,
        mira: "CSGO-xmLOE-wBmUZ-tbyb8-ppBwu-ctZQM",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "2", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "NiKo", time: "Falcons", pagina: "https://csdb.gg/players/niko/", revisado: "16/12/2026",
        dpi: 800, sens: 0.8, zoom: "1", largura: 1280, altura: 960, fps_max: 400,
        mira: "CSGO-p6EjX-NnfrY-ea7EX-evBaL-HOkTL",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "ropz", time: "Vitality", pagina: "https://csdb.gg/players/ropz/", revisado: "15/12/2026",
        dpi: 400, sens: 1.77, zoom: "1", largura: 1920, altura: 1080, fps_max: 999,
        mira: "CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "yuurih", time: "FURIA", pagina: "https://csdb.gg/players/yuurih/", revisado: "13/12/2026",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-WEmz9-sFyRD-hGZOu-CqvJF-nDFFN",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "s1mple", time: "BC.Game", pagina: "https://csdb.gg/players/s1mple/", revisado: "20/12/2026",
        dpi: 400, sens: 3.09, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-Szdm6-DMpG7-tQ33i-c6YTS-o2OtQ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "sh1ro", time: "Spirit", pagina: "https://csdb.gg/players/sh1ro/", revisado: "15/12/2026",
        dpi: 800, sens: 1.04, zoom: "1", largura: 1152, altura: 864, fps_max: 500,
        mira: "CSGO-9Xqnn-EfrJy-eq2pc-M8Yxa-zqLDR",
        visao: ["68", "2.5", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "2", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "flameZ", time: "Vitality", pagina: "https://csdb.gg/players/flamez/", revisado: "15/12/2026",
        dpi: 400, sens: 3.0, zoom: "1.1", largura: 1280, altura: 960, fps_max: 505,
        mira: "CSGO-E9y7N-jVyWh-5KTv4-XP35O-BaBpF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Twistzz", time: "FaZe", pagina: "https://csdb.gg/players/twistzz/", revisado: "28/11/2026",
        dpi: 400, sens: 1.59, zoom: "1.1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-Q3Syz-WOaGL-9WTqW-9N3iJ-e64RG",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "kyousuke", time: "Falcons", pagina: "https://csdb.gg/players/kyousuke/", revisado: "10/12/2026",
        dpi: 800, sens: 1.28, zoom: "1", largura: 1280, altura: 960, fps_max: 500,
        mira: "CSGO-JV6Rw-9sfQB-UzokG-SHqBx-sbK5O",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "frozen", time: "FaZe", pagina: "https://csdb.gg/players/frozen/", revisado: "07/12/2026",
        dpi: 400, sens: 2.0, zoom: "0.8", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-fhT35-p4je7-fDqhM-U4xpR-TDhnL",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "YEKINDAR", time: "FURIA", pagina: "https://csdb.gg/players/yekindar/", revisado: "15/12/2026",
        dpi: 800, sens: 1.2, zoom: "1", largura: 1680, altura: 1050, fps_max: 999,
        mira: "CSGO-Kphz4-bsToN-r23OC-htXdD-94GSQ",
        visao: ["65", "-0.5", "1", "-2"],
        video: V { msaa: "0", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "arT", time: "Legacy", pagina: "https://csdb.gg/players/art/", revisado: "13/12/2026",
        dpi: 800, sens: 1.42, zoom: "1.2", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-MuOo2-K4qJd-Qwv6v-y4YVa-42FyB",
        visao: ["68", "2", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "3" },
    },
    Pro {
        nome: "b1t", time: "Natus Vincere", pagina: "https://csdb.gg/players/b1t/", revisado: "13/12/2026",
        dpi: 800, sens: 0.825, zoom: "1", largura: 1280, altura: 960, fps_max: 400,
        mira: "CSGO-TC3Vf-rbTcv-xm7zM-bRuiY-8Bu8O",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "3", hdr: "3" },
    },
    Pro {
        nome: "device", time: "100 Thieves", pagina: "https://csdb.gg/players/device/", revisado: "06/12/2026",
        dpi: 800, sens: 0.95, zoom: "1", largura: 1280, altura: 960, fps_max: 960,
        mira: "CSGO-3xJLZ-XJ4NS-UpanM-yfUdf-9ApEM",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Spinx", time: "MOUZ", pagina: "https://csdb.gg/players/spinx/", revisado: "02/12/2026",
        dpi: 900, sens: 1.1, zoom: "1", largura: 1280, altura: 960, fps_max: 500,
        mira: "CSGO-jnwN6-L5Z8y-Rmym4-hpi79-w4GSQ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "3", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "torzsi", time: "MOUZ", pagina: "https://csdb.gg/players/torzsi/", revisado: "05/12/2026",
        dpi: 800, sens: 1.0, zoom: "1", largura: 1280, altura: 960, fps_max: 600,
        mira: "CSGO-hP4eK-PqkTQ-jo4T7-cmpxc-ZHZML",
        visao: ["68", "2.5", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "1", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "w0nderful", time: "Natus Vincere", pagina: "https://csdb.gg/players/w0nderful/", revisado: "13/12/2026",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1280, altura: 1024, fps_max: 999,
        mira: "CSGO-PUNq8-R4pEJ-2dkAA-BFfxK-CFCEB",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "HeavyGod", time: "G2", pagina: "https://csdb.gg/players/heavygod/", revisado: "13/12/2026",
        dpi: 400, sens: 3.1, zoom: "1", largura: 1920, altura: 1080, fps_max: 0,
        mira: "CSGO-eM6M8-MLzjz-CiHLU-JHt8G-mOJvM",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Wicadia", time: "Aurora", pagina: "https://csdb.gg/players/wicadia/", revisado: "05/12/2026",
        dpi: 800, sens: 1.8, zoom: "1", largura: 1280, altura: 960, fps_max: 700,
        mira: "CSGO-WQhyz-JcvVK-Y9ptw-H56mk-37QmH",
        visao: ["68", "2.5", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "0", sombra_din: "0", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "latto", time: "Legacy", pagina: "https://csdb.gg/players/latto/", revisado: "05/12/2026",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-NqjKh-9eJXa-ZM9pA-ijCUe-NCmDA",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "xertioN", time: "MOUZ", pagina: "https://csdb.gg/players/xertion/", revisado: "13/12/2026",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1920, altura: 1080, fps_max: 500,
        mira: "CSGO-YM3TK-ZRY9b-VhAvk-qsONh-TsKjC",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "1", particula: "0", oclusao: "3", hdr: "-1" },
    },
    Pro {
        nome: "dem0n", time: "FUT", pagina: "https://csdb.gg/players/dem0n/", revisado: "15/12/2026",
        dpi: 800, sens: 0.75, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-kcrYs-2FkMx-6Y9Ks-xuCFZ-o2OtQ",
        visao: ["68", "2", "2", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "makazze", time: "Natus Vincere", pagina: "https://csdb.gg/players/makazze/", revisado: "13/12/2026",
        dpi: 800, sens: 1.28, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-M5475-f4w97-yGKTU-riOyu-YeCcO",
        visao: ["68", "2.5", "-2", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "iM", time: "Natus Vincere", pagina: "https://csdb.gg/players/im/", revisado: "13/12/2026",
        dpi: 400, sens: 2.3, zoom: "0.98", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-rsDHb-QDmGE-VikD2-dApWC-kJCEB",
        visao: ["60", "0", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "mezii", time: "Vitality", pagina: "https://csdb.gg/players/mezii/", revisado: "15/12/2026",
        dpi: 400, sens: 1.9, zoom: "1", largura: 1280, altura: 960, fps_max: 0,
        mira: "CSGO-39YYV-RFmuF-QpcOt-2zQFu-J9T8N",
        visao: ["68", "2.5", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "zont1x", time: "Spirit", pagina: "https://csdb.gg/players/zont1x/", revisado: "11/12/2026",
        dpi: 800, sens: 1.05, zoom: "1", largura: 1024, altura: 768, fps_max: 0,
        mira: "CSGO-pKvPO-X3SUS-DvcmO-zOZTS-Rx6KQ",
        visao: ["68", "2.5", "2", "-2"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "3" },
    },
];

impl Pro {
    pub fn edpi(&self) -> f32 {
        self.dpi as f32 * self.sens
    }
    pub fn formato(&self) -> &'static str {
        match self.largura * 100 / self.altura as u32 { 133 => "4:3", 125 => "5:4", 160 => "16:10", _ => "16:9" }
    }
    pub fn mira(&self) -> Mira {
        mira::ler(self.mira, self.altura).expect("código conferido nos testes")
    }
    pub fn video(&self) -> Vec<(&'static str, String)> {
        let v = &self.video;
        [
            ("msaa_samples", v.msaa), ("r_csgo_cmaa_enable", v.cmaa), ("videocfg_shadow_quality", v.sombra),
            ("videocfg_dynamic_shadows", v.sombra_din), ("videocfg_texture_detail", v.textura), ("r_texturefilteringquality", v.filtro),
            ("shaderquality", v.shader), ("videocfg_particle_detail", v.particula), ("videocfg_ao_detail", v.oclusao),
            ("videocfg_hdr_detail", v.hdr), ("videocfg_fsr_detail", "0"), ("mat_vsync", "0"),
        ]
        .map(|(k, v)| (k, v.to_string()))
        .into()
    }
    fn resolucao(&self) -> Vec<(&'static str, String)> {
        let modo = match self.formato() { "4:3" | "5:4" => "0", "16:10" => "2", _ => "1" };
        vec![("defaultres", self.largura.to_string()), ("defaultresheight", self.altura.to_string()), ("aspectratiomode", modo.into())]
    }
}

/// Quais partes da config do pro entram.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Partes {
    pub mira: bool,
    pub sens: bool,
    pub visao: bool,
    pub video: bool,
    pub resolucao: bool,
}

impl Default for Partes {
    /// O que não muda FPS nem costume de mira entra ligado; o resto é escolha.
    fn default() -> Self {
        Partes { mira: true, sens: false, visao: true, video: false, resolucao: false }
    }
}

/// Sensibilidade que dá a mesma velocidade no DPI de quem copia.
pub fn sens_para(pro: &Pro, dpi: u32) -> f32 {
    (pro.edpi() / dpi.max(1) as f32 * 1000.0).round() / 1000.0
}

const CHAVES_VIDEO: [&str; 15] = [
    "defaultres", "defaultresheight", "aspectratiomode", "msaa_samples", "r_csgo_cmaa_enable", "videocfg_shadow_quality", "videocfg_dynamic_shadows",
    "videocfg_texture_detail", "r_texturefilteringquality", "shaderquality", "videocfg_particle_detail", "videocfg_ao_detail", "videocfg_hdr_detail",
    "videocfg_fsr_detail", "mat_vsync",
];
const CHAVES_JOGADOR: [&str; 6] = ["sensitivity", "zoom_sensitivity_ratio", "viewmodel_fov", "viewmodel_offset_x", "viewmodel_offset_y", "viewmodel_offset_z"];

/// A config da pessoa, guardada antes da primeira troca. Uma por conta da Steam: devolver a de
/// uma conta na outra apagaria a config dela.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Minha {
    pub em_uso: String,
    jogador: Vec<(String, String)>,
    video: Vec<(String, String)>,
}

/// Nome usado antes de separar por conta
const ARQ: &str = "minha-config.json";

fn arquivo(j: &Jogo) -> String {
    let conta = j.conta.as_ref().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("minha-config-{conta}.json")
}

impl Minha {
    pub fn abrir(j: &Jogo) -> Option<Minha> {
        let (de, para) = (win::pasta_dados().join(ARQ), win::pasta_dados().join(arquivo(j)));
        if !para.exists() { let _ = std::fs::rename(de, &para); }
        win::ler_json(&arquivo(j))
    }
}

/// Quem muda o vídeo por fora daqui avisa, para "voltar para a minha" não trazer valor velho.
pub fn acompanhar(j: &Jogo, trocas: &[(String, String, String)]) {
    let Some(mut m) = Minha::abrir(j) else { return };
    for (k, antes, novo) in trocas {
        if let Some(x) = m.video.iter_mut().find(|x| x.0 == *k && x.1 == *antes) {
            x.1 = novo.clone();
        }
    }
    let _ = win::gravar_json(&arquivo(j), &m);
}

struct Arquivos {
    jogador: Chaves,
    video: Chaves,
    p_jogador: std::path::PathBuf,
    p_video: std::path::PathBuf,
}

fn abrir(j: &Jogo) -> Result<Arquivos, String> {
    let (Some(pj), Some(pv)) = (j.arq_jogador(), j.arq_video()) else { return Err("Abra o CS2 uma vez nesta conta antes.".into()) };
    let (Some(a), Some(v)) = (Chaves::jogador(&pj), Chaves::video(&pv)) else { return Err("Não consegui ler sua config do CS2. Abra o jogo uma vez e tente de novo.".into()) };
    Ok(Arquivos { jogador: a, video: v, p_jogador: pj, p_video: pv })
}

/// A arma fica na mão esquerda?
pub fn mao_esquerda(j: &Jogo) -> bool {
    j.arq_jogador().and_then(|p| Chaves::jogador(&p)).is_some_and(|a| a.valor("cl_prefer_lefthanded") == Some("true"))
}

/// Posição da arma em uso: fov, x, y, z.
pub fn visao_atual(j: &Jogo) -> Option<[f32; 4]> {
    let a = Chaves::jogador(&j.arq_jogador()?)?;
    let mut r = [0.0; 4];
    for (i, k) in CHAVES_JOGADOR[2..].iter().enumerate() {
        r[i] = a.valor(k)?.parse().ok()?;
    }
    Some(r)
}

/// Sensibilidade em uso no CS2.
pub fn sens_atual(j: &Jogo) -> Option<f32> {
    Chaves::jogador(&j.arq_jogador()?)?.valor("sensitivity")?.parse().ok().filter(|s: &f32| s.is_finite() && *s > 0.0)
}

pub fn mira_atual(j: &Jogo) -> Option<Mira> {
    let a = Chaves::jogador(&j.arq_jogador()?)?;
    Mira::de_variaveis(|k| a.valor(k).map(Into::into))
}

fn trocar(j: &Jogo, nome: &str, jogador: &[(&'static str, String)], video: &[(&'static str, String)]) -> Result<(), String> {
    let mut a = abrir(j)?;
    let mut minha = Minha::abrir(j).unwrap_or_else(|| {
        let miras = Mira::de_variaveis(|_| Some("0".into())).map(|m| m.variaveis()).unwrap_or_default();
        let guarda = |c: &Chaves, ks: Vec<&str>| ks.into_iter().filter_map(|k| Some((k.to_string(), c.valor(k)?.to_string()))).collect();
        Minha {
            em_uso: String::new(),
            jogador: guarda(&a.jogador, miras.iter().map(|m| m.0).chain(CHAVES_JOGADOR).collect()),
            video: guarda(&a.video, CHAVES_VIDEO.to_vec()),
        }
    });
    // Parte sempre da config da pessoa: trocar de pro não acumula restos do anterior.
    minha.jogador.iter().for_each(|(k, v)| a.jogador.trocar(k, v));
    minha.video.iter().for_each(|(k, v)| a.video.trocar(k, v));
    jogador.iter().for_each(|(k, v)| a.jogador.trocar(k, v));
    video.iter().for_each(|(k, v)| a.video.trocar(k, v));
    minha.em_uso = nome.into();
    win::gravar_json(&arquivo(j), &minha)?;
    a.jogador.salvar(&a.p_jogador)?;
    a.video.salvar(&a.p_video)
}

pub fn usar(j: &Jogo, pro: &Pro, p: Partes, dpi: u32) -> Result<(), String> {
    let (mut a, mut v) = (vec![], vec![]);
    if p.mira {
        a.extend(pro.mira().variaveis());
    }
    if p.sens {
        a.push(("sensitivity", format!("{}", sens_para(pro, dpi))));
        a.push(("zoom_sensitivity_ratio", pro.zoom.into()));
    }
    if p.visao {
        a.extend(CHAVES_JOGADOR[2..].iter().zip(pro.visao).map(|(k, v)| (*k, v.to_string())));
    }
    if p.video {
        v.extend(pro.video());
    }
    if p.resolucao {
        v.extend(pro.resolucao());
    }
    if a.is_empty() && v.is_empty() {
        return Err("Escolha pelo menos uma parte para copiar.".into());
    }
    trocar(j, pro.nome, &a, &v)
}

pub fn usar_codigo(j: &Jogo, codigo: &str) -> Result<(), String> {
    let altura = abrir(j)?.video.valor("defaultresheight").and_then(|h| h.parse().ok()).unwrap_or(1080);
    trocar(j, "mira colada", &mira::ler(codigo, altura)?.variaveis(), &[])
}

/// Devolve exatamente o que estava antes da primeira troca.
pub fn voltar(j: &Jogo) -> Result<(), String> {
    let m = Minha::abrir(j).ok_or("Você já está com a sua config.")?;
    let mut a = abrir(j)?;
    m.jogador.iter().for_each(|(k, v)| a.jogador.trocar(k, v));
    m.video.iter().for_each(|(k, v)| a.video.trocar(k, v));
    a.jogador.salvar(&a.p_jogador)?;
    a.video.salvar(&a.p_video)?;
    std::fs::remove_file(win::pasta_dados().join(arquivo(j))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;

    #[test]
    fn todos_os_codigos_abrem() {
        for p in PROS {
            let m = p.mira();
            assert_eq!(m.estilo, if p.nome == "flameZ" { 5 } else { 4 }, "{}", p.nome); // só o flameZ usa o estilo que reage ao tiro
            assert!(p.pagina.starts_with("https://csdb.gg/players/") && p.edpi() > 300.0 && p.edpi() < 2000.0);
            assert_eq!(m.altura, p.altura);
        }
    }

    #[test]
    fn mesma_velocidade_em_outro_dpi() {
        let donk = &PROS[0];
        assert_eq!(sens_para(donk, 800), 1.25);
        assert_eq!(sens_para(donk, 1600), 0.625);
    }

    /// Trabalha numa cópia: confere que os nomes das variáveis são os que o CS2 usa hoje.
    #[test]
    #[ignore = "precisa do CS2 instalado"]
    fn copia_dos_arquivos_de_verdade() {
        let real = crate::cs2::localizar().unwrap();
        let raiz = std::env::temp_dir().join(format!("tab-real-{}", std::process::id()));
        fs::create_dir_all(raiz.join("730\\local\\cfg")).unwrap();
        let j = Jogo { conta: Some(raiz.clone()), ..Default::default() };
        let pares = [(real.arq_jogador().unwrap(), j.arq_jogador().unwrap()), (real.arq_video().unwrap(), j.arq_video().unwrap())];
        pares.iter().for_each(|(a, b)| { fs::copy(a, b).unwrap(); });
        let a = Chaves::jogador(&pares[0].1).unwrap();
        for (k, _) in PROS[0].mira().variaveis().into_iter().chain(CHAVES_JOGADOR.map(|k| (k, String::new()))) {
            assert!(a.valor(k).is_some(), "o CS2 não tem {k}");
        }
        println!("sua mira: {:?}", mira_atual(&j).unwrap());
        for p in PROS {
            usar(&j, p, Partes { mira: true, sens: true, visao: true, video: true, resolucao: true }, 800).unwrap();
            assert_eq!(mira_atual(&j).unwrap().codigo(), Mira { cor_contorno: mira_atual(&j).unwrap().cor_contorno, ..p.mira() }.codigo(), "{}", p.nome);
        }
        voltar(&j).unwrap();
        pares.iter().for_each(|(a, b)| assert_eq!(fs::read(a).unwrap(), fs::read(b).unwrap()));
        let _ = fs::remove_dir_all(raiz);
    }

    #[test]
    fn troca_de_pro_e_volta_sem_perder_nada() {
        let raiz = std::env::temp_dir().join(format!("tab-pros-{}", std::process::id()));
        let cfg = raiz.join("730\\local\\cfg");
        fs::create_dir_all(&cfg).unwrap();
        let m = PROS[2].mira();
        let linha = |k: &str, v: &str| format!("\t\t\"{k}\"\t\t\"{v}\"\n");
        let mut a = String::from("\"config\"\n{\n\t\"convars\"\n\t{\n");
        m.variaveis().iter().for_each(|(k, v)| a += &linha(k, v));
        for (k, v) in [("sensitivity", "1.5"), ("zoom_sensitivity_ratio", "0.8"), ("viewmodel_fov", "68"), ("viewmodel_offset_x", "2.5"), ("viewmodel_offset_y", "2"), ("viewmodel_offset_z", "-1.5"), ("name", "eu")] {
            a += &linha(k, v);
        }
        a += "\t}\n}\n";
        let mut v = String::from("\"video.cfg\"\n{\n");
        CHAVES_VIDEO.iter().for_each(|k| v += &format!("\t\"setting.{k}\"\t\t\"1\"\n"));
        v += "}\n";
        let j = Jogo { conta: Some(raiz.clone()), ..Default::default() };
        let (pa, pv) = (j.arq_jogador().unwrap(), j.arq_video().unwrap());
        fs::write(&pa, &a).unwrap();
        fs::write(&pv, &v).unwrap();

        let tudo = Partes { mira: true, sens: true, visao: true, video: true, resolucao: true };
        usar(&j, &PROS[0], tudo, 1600).unwrap();
        let c = Chaves::jogador(&pa).unwrap();
        assert_eq!((c.valor("sensitivity"), c.valor("cl_crosshaircolor_r"), c.valor("name")), (Some("0.625"), Some("0"), Some("eu")));
        assert_eq!(Chaves::video(&pv).unwrap().valor("defaultresheight"), Some("960"));

        // Outro pro, só a mira: sensibilidade e vídeo voltam a ser os da pessoa.
        usar(&j, &PROS[1], Partes { mira: true, sens: false, visao: false, video: false, resolucao: false }, 800).unwrap();
        assert_eq!(Chaves::jogador(&pa).unwrap().valor("sensitivity"), Some("1.5"));
        assert_eq!(fs::read_to_string(&pv).unwrap(), v);
        assert_eq!(Minha::abrir(&j).unwrap().em_uso, "ZywOo");

        // Outra conta da Steam não enxerga a config guardada desta.
        let outra = Jogo { conta: Some(raiz.join("outra")), ..Default::default() };
        assert!(Minha::abrir(&outra).is_none() && voltar(&outra).is_err());

        voltar(&j).unwrap();
        assert_eq!(fs::read_to_string(&pa).unwrap(), a);
        assert!(Minha::abrir(&j).is_none() && voltar(&j).is_err());
        let _ = fs::remove_dir_all(raiz);
    }
}
