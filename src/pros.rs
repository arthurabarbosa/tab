//! Configs de jogadores profissionais e a troca segura entre a deles e a sua.
//!
//! Os valores são os das páginas públicas do ProSettings, uma por jogador. O código de mira já
//! é o do formato atual do CS2: nada é convertido. Para atualizar alguém, copie os valores da
//! página dele e troque `LIDO`.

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
    pub dpi: u32,
    pub sens: f32,
    pub zoom: &'static str,
    pub largura: u32,
    pub altura: u16,
    /// 4:3 com barras pretas em vez de esticado
    pub barras: bool,
    pub fps_max: u32,
    pub mira: &'static str,
    /// fov, x, y, z
    pub visao: [&'static str; 4],
    pub video: V,
}

/// Dia em que as páginas foram lidas.
pub const LIDO: &str = "29/12/2026";

pub static PROS: &[Pro] = &[
    Pro {
        nome: "donk", time: "Spirit", pagina: "https://prosettings.net/players/donk/",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 600,
        mira: "CSGNEeqn4GjWExbuYBxJPx5DsYYqONGV7S3jWGvCB6zeGG",
        visao: ["68", "2.5", "1", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "ZywOo", time: "Vitality", pagina: "https://prosettings.net/players/zywoo/",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1024, altura: 768, barras: false, fps_max: 400,
        mira: "CS2Rt4R9q329wNbsO5xJAcn9kNyNmtMAYwd9f3xsmsM8NN",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "3", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "m0NESY", time: "Falcons", pagina: "https://prosettings.net/players/m0nesy/",
        dpi: 400, sens: 2.3, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 999,
        mira: "CSAEKdatyxyWi78fN5TjTKEMyJ3P59VHNqrVAW7yuKT4PF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "KSCERATO", time: "FURIA", pagina: "https://prosettings.net/players/kscerato/",
        dpi: 800, sens: 1.337, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 1000,
        mira: "CSOAprQvZsK5zjXAaEp5AV89v46yhxWzYZYwtumE8WnO6O",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "FalleN", time: "FURIA", pagina: "https://prosettings.net/players/fallen/",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 400,
        mira: "CSTzoOeGZ9NB77HpY8rkXe9ASWE3MfQrxaSJRtAVuOn3EN",
        visao: ["60", "1", "1", "-1"],
        video: V { msaa: "0", cmaa: "1", sombra: "2", sombra_din: "1", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "molodoy", time: "FURIA", pagina: "https://prosettings.net/players/molodoy/",
        dpi: 400, sens: 1.9, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 999,
        mira: "CSh6cDwObZ4jahyG8EJtLvFxpLssOsqXkt4KnrpqoGCySZ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "2", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "NiKo", time: "Falcons", pagina: "https://prosettings.net/players/niko/",
        dpi: 800, sens: 0.8, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 400,
        mira: "CSwXddhGqBrC2XxYXWX3zbDnCz8e3MnDOyhaN7XKRe3Wab",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "ropz", time: "Vitality", pagina: "https://prosettings.net/players/ropz/",
        dpi: 400, sens: 1.77, zoom: "1", largura: 1920, altura: 1080, barras: false, fps_max: 999,
        mira: "CSUxjvBKxbaTKG5sfdufqzDvzeAiaTuveQmT6XFOvWmvAc",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "yuurih", time: "FURIA", pagina: "https://prosettings.net/players/yuurih/",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSb7uHXB989YebCcoiuafDiUKZntFPoXCVySN5sMcwOAYF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "s1mple", time: "BC.Game", pagina: "https://prosettings.net/players/s1mple/",
        dpi: 400, sens: 3.09, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CStd7kL4NHNKO3VZkL8XbqadmXZpquWuDZFP62PuXb8pqj",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "sh1ro", time: "Spirit", pagina: "https://prosettings.net/players/sh1ro/",
        dpi: 800, sens: 1.04, zoom: "1", largura: 1152, altura: 864, barras: false, fps_max: 500,
        mira: "CSBxKrcaLUVjhUmOKLuKNiNL9ZnKVo475iaKFOGKEDDO3Z",
        visao: ["68", "2.5", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "2", shader: "1", particula: "2", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "flameZ", time: "Vitality", pagina: "https://prosettings.net/players/flamez/",
        dpi: 400, sens: 3.0, zoom: "1.1", largura: 1280, altura: 960, barras: false, fps_max: 505,
        mira: "CSCTWJSVydL9ecJ292AFNuNd7tj4qfJTDzV34iQqryCjhj",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Twistzz", time: "FaZe", pagina: "https://prosettings.net/players/twistzz/",
        dpi: 400, sens: 1.59, zoom: "1.1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSFscmuTV5hDEztsry8cLXjfXSBRvkpYSpTFAnYxUrz4Qh",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "kyousuke", time: "Falcons", pagina: "https://prosettings.net/players/kyousuke/",
        dpi: 800, sens: 1.28, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 500,
        mira: "CSkQa6Us6vXOiEEdBnUqVqBFYxQ9nphqEsdyiLbroGCySZ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "frozen", time: "FaZe", pagina: "https://prosettings.net/players/frozen/",
        dpi: 400, sens: 2.0, zoom: "0.8", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSaAsoy9DT4B5riyhSW3nbE7EfjF5ib5psc4LDd7byXdxJ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "YEKINDAR", time: "FURIA", pagina: "https://prosettings.net/players/yekindar/",
        dpi: 800, sens: 1.2, zoom: "1", largura: 1680, altura: 1050, barras: false, fps_max: 999,
        mira: "CS8HQyFqkQbOCTdaOQ9c2Adkh6hK3JN6UoKwiEUnJ4XsbW",
        visao: ["65", "-0.5", "1", "-2"],
        video: V { msaa: "0", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "arT", time: "Legacy", pagina: "https://prosettings.net/players/art/",
        dpi: 800, sens: 1.42, zoom: "1.2", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSvfsMCShd5uL4nTGYcUtuSqy4PJRHmCU6UoT9q5FK6DHE",
        visao: ["68", "2", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "3" },
    },
    Pro {
        nome: "b1t", time: "Natus Vincere", pagina: "https://prosettings.net/players/b1t/",
        dpi: 800, sens: 0.825, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 400,
        mira: "CSqvLJtn4UrvzStpGJP9PjwVCYhsA44tkbwDWbeiLZKGhF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "3", hdr: "3" },
    },
    Pro {
        nome: "device", time: "100 Thieves", pagina: "https://prosettings.net/players/dev1ce/",
        dpi: 800, sens: 0.95, zoom: "1", largura: 1280, altura: 960, barras: true, fps_max: 960,
        mira: "CSb7uHXB989YebCcoiuafDiUKZntFPoXCVySN5sMcwOAYF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "5", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Spinx", time: "MOUZ", pagina: "https://prosettings.net/players/spinx/",
        dpi: 900, sens: 1.1, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 500,
        mira: "CSqvLJtn4UrvzStpGJP9PjwVCYhsA44tkbwDWbeiLZKGhF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "3", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "torzsi", time: "MOUZ", pagina: "https://prosettings.net/players/torzsi/",
        dpi: 800, sens: 1.0, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 600,
        mira: "CSM9yeif5somwBWXz5xPknj5SjSSH6vKEODqo6d4eWmv9A",
        visao: ["68", "2.5", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "1", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "w0nderful", time: "Natus Vincere", pagina: "https://prosettings.net/players/w0nderful/",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1280, altura: 1024, barras: false, fps_max: 999,
        mira: "CSnT6DSQpJDMBmnvrYd9iphetWCeFmhOGR8swTymaGSTBa",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "0", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "HeavyGod", time: "G2", pagina: "https://prosettings.net/players/heavygod/",
        dpi: 400, sens: 3.1, zoom: "1", largura: 1920, altura: 1080, barras: false, fps_max: 0,
        mira: "CSmvCoRjzt9i8m9x72zRBjhLtjOpHd4uMBRetab6kzJrKZ",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "1", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "Wicadia", time: "Aurora", pagina: "https://prosettings.net/players/wicadia/",
        dpi: 800, sens: 1.8, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 700,
        mira: "CSOrscXLqUUwGpNt8p2NpxC2CoNqWXcRQwB8vhESkpATyF",
        visao: ["68", "2.5", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "0", sombra_din: "0", textura: "0", filtro: "1", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "latto", time: "Legacy", pagina: "https://prosettings.net/players/latto/",
        dpi: 800, sens: 1.25, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSOrscXLqUUwGpNt8p2NpxC2CoNqWXcRQwB8vhESkpATyF",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "2", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "xertioN", time: "MOUZ", pagina: "https://prosettings.net/players/xertion/",
        dpi: 400, sens: 2.0, zoom: "1", largura: 1920, altura: 1080, barras: false, fps_max: 500,
        mira: "CSyDhevm3i5QSoSziNEe9qPSRWfuSJNHijwO7XwhfhuKUU",
        visao: ["68", "2.5", "0", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "1", particula: "0", oclusao: "3", hdr: "-1" },
    },
    Pro {
        nome: "dem0n", time: "FUT", pagina: "https://prosettings.net/players/dem0n/",
        dpi: 800, sens: 0.75, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSM9yeif5somwBWXz5xPknj5SjSSH6vKEODqo6d4eWmv9A",
        visao: ["68", "2", "2", "-1.5"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "makazze", time: "Natus Vincere", pagina: "https://prosettings.net/players/makazze/",
        dpi: 800, sens: 1.28, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSvtbXDE8Mp5Ek6ByGKZEQXn9e6KTinTnqCKOiMztS724T",
        visao: ["68", "2.5", "-2", "-1.5"],
        video: V { msaa: "8", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "0", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "iM", time: "Natus Vincere", pagina: "https://prosettings.net/players/im/",
        dpi: 400, sens: 2.3, zoom: "0.98", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CSMtHicLQD56yYJJcoQVZMkHKJzBEFPOGqk2ZEvtnRhjyE",
        visao: ["60", "0", "0", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "0", filtro: "3", shader: "0", particula: "0", oclusao: "0", hdr: "-1" },
    },
    Pro {
        nome: "mezii", time: "Vitality", pagina: "https://prosettings.net/players/mezii/",
        dpi: 400, sens: 1.9, zoom: "1", largura: 1280, altura: 960, barras: false, fps_max: 0,
        mira: "CS3RTbhMkh3ozdNePPpfcsApbWLnyrVy8993x8q5FK6DHE",
        visao: ["68", "2.5", "2", "-2"],
        video: V { msaa: "4", cmaa: "0", sombra: "2", sombra_din: "1", textura: "2", filtro: "3", shader: "0", particula: "0", oclusao: "2", hdr: "-1" },
    },
    Pro {
        nome: "zont1x", time: "Spirit", pagina: "https://prosettings.net/players/zont1x/",
        dpi: 800, sens: 1.05, zoom: "1", largura: 1024, altura: 768, barras: false, fps_max: 0,
        mira: "CSjUSNNAY5RBt2uVjLwEDEBz9ZBtWnA8Of6HWRuZpSjtxH",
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

type Valores = Vec<(String, String)>;

/// A config da pessoa, guardada ao copiar a de um pro. Uma por conta da Steam: devolver a de uma
/// conta na outra apagaria a config dela.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Minha {
    em_uso: String,
    jogador: Valores,
    video: Valores,
    /// O que o tab deixou nos arquivos. O que estiver diferente disso, a pessoa mudou depois.
    /// Vazio em arquivos de versões antigas: tudo que está no jogo conta como da pessoa.
    posto_jogador: Valores,
    posto_video: Valores,
}

fn arquivo(j: &Jogo) -> String {
    let conta = j.conta.as_ref().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("minha-config-{conta}.json")
}

fn chaves_da_mira() -> Vec<&'static str> {
    Mira::de_variaveis(|_| Some("0".into())).map(|m| m.variaveis()).unwrap_or_default().iter().map(|m| m.0).collect()
}

fn valores(c: &Chaves, ks: &[&str]) -> Valores {
    ks.iter().filter_map(|k| Some((k.to_string(), c.valor(k)?.to_string()))).collect()
}

fn atuais(a: &Arquivos) -> (Valores, Valores) {
    let do_jogador: Vec<_> = chaves_da_mira().into_iter().chain(CHAVES_JOGADOR).collect();
    (valores(&a.jogador, &do_jogador), valores(&a.video, &CHAVES_VIDEO))
}

/// Chaves que a pessoa mudou depois do tab. A mira anda junta: os valores dela só fazem sentido
/// em conjunto, e o mesmo vale para a resolução.
fn mudou<'a>(agora: &'a Valores, posto: &Valores) -> Vec<&'a (String, String)> {
    let grupo = |k: &str| if k.starts_with("cl_crosshair") { "mira".to_string() } else if k.starts_with("defaultres") || k == "aspectratiomode" { "tela".into() } else { k.to_string() };
    let grupos: Vec<_> = agora.iter().filter(|x| !posto.contains(x)).map(|x| grupo(&x.0)).collect();
    agora.iter().filter(|x| grupos.contains(&grupo(&x.0))).collect()
}

impl Minha {
    fn ler(j: &Jogo) -> Option<Minha> {
        win::ler_json(&arquivo(j))
    }

    /// Junta o que a pessoa mudou no jogo, ou no próprio tab, desde a última troca.
    fn em_dia(mut self, a: &Arquivos) -> Minha {
        let (j, v) = atuais(a);
        for (guardado, agora, posto) in [(&mut self.jogador, &j, &self.posto_jogador), (&mut self.video, &v, &self.posto_video)] {
            for (k, x) in mudou(agora, posto) {
                if let Some(g) = guardado.iter_mut().find(|g| g.0 == *k) { g.1 = x.clone() }
            }
        }
        self
    }

    /// De quem é a config em uso. Nada, se não sobrou no jogo nenhum valor copiado.
    pub fn em_uso(j: &Jogo) -> Option<String> {
        let (m, a) = (Minha::ler(j)?, abrir(j).ok()?);
        let agora = atuais(&a);
        let sobrou = [(&m.jogador, &m.posto_jogador, &agora.0), (&m.video, &m.posto_video, &agora.1)].into_iter()
            .any(|(minha, posto, agora)| { let meus = mudou(agora, posto); agora.iter().any(|x| !meus.contains(&x) && !minha.contains(x)) });
        sobrou.then_some(m.em_uso)
    }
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
    // Outra troca por cima: a config da pessoa é a de antes, com o que ela mudou nesse meio-tempo.
    let (jogador_agora, video_agora) = atuais(&a);
    let mut minha = Minha::ler(j).map_or_else(|| Minha { jogador: jogador_agora, video: video_agora, ..Default::default() }, |m| m.em_dia(&a));
    // Parte sempre da config da pessoa: trocar de pro não acumula restos do anterior.
    minha.jogador.iter().for_each(|(k, v)| a.jogador.trocar(k, v));
    minha.video.iter().for_each(|(k, v)| a.video.trocar(k, v));
    jogador.iter().for_each(|(k, v)| a.jogador.trocar(k, v));
    video.iter().for_each(|(k, v)| a.video.trocar(k, v));
    minha.em_uso = nome.into();
    (minha.posto_jogador, minha.posto_video) = atuais(&a);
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

/// Devolve o que era da pessoa. O que ela mudou depois da troca fica como está.
pub fn voltar(j: &Jogo) -> Result<(), String> {
    let mut a = abrir(j)?;
    let m = Minha::ler(j).ok_or("Você já está com a sua config.")?.em_dia(&a);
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
            assert!(p.pagina.starts_with("https://prosettings.net/players/") && p.edpi() > 300.0 && p.edpi() < 2000.0);
            assert!(p.mira.starts_with("CS") && !p.mira.starts_with("CSGO-") && m.codigo().len() == 46, "{}", p.nome);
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
        assert_eq!((c.valor("sensitivity"), c.valor("cl_crosshaircolor_r"), c.valor("name")), (Some("0.625"), Some("255"), Some("eu")));
        assert_eq!(Chaves::video(&pv).unwrap().valor("defaultresheight"), Some("960"));

        // Outro pro, só a mira: sensibilidade e vídeo voltam a ser os da pessoa.
        usar(&j, &PROS[1], Partes { mira: true, sens: false, visao: false, video: false, resolucao: false }, 800).unwrap();
        assert_eq!(Chaves::jogador(&pa).unwrap().valor("sensitivity"), Some("1.5"));
        assert_eq!(fs::read_to_string(&pv).unwrap(), v);
        assert_eq!(Minha::em_uso(&j).as_deref(), Some("ZywOo"));

        // Outra conta da Steam não enxerga a config guardada desta.
        let outra = Jogo { conta: Some(raiz.join("outra")), ..Default::default() };
        assert!(Minha::ler(&outra).is_none() && voltar(&outra).is_err());

        voltar(&j).unwrap();
        assert_eq!(fs::read_to_string(&pa).unwrap(), a);
        assert!(Minha::em_uso(&j).is_none() && voltar(&j).is_err());

        // Com um pro em uso, a pessoa muda a sensibilidade e o vídeo no jogo: são dela agora.
        let so_mira = Partes { mira: true, sens: false, visao: false, video: false, resolucao: false };
        let no_jogo = |p: &std::path::Path, k: &str, v: &str| { let mut c = if p == pa { Chaves::jogador(p) } else { Chaves::video(p) }.unwrap(); c.trocar(k, v); fs::write(p, c.texto()).unwrap(); };
        usar(&j, &PROS[0], so_mira, 800).unwrap();
        no_jogo(&pa, "sensitivity", "1.35");
        no_jogo(&pv, "msaa_samples", "4");
        usar(&j, &PROS[1], so_mira, 800).unwrap();
        assert_eq!((Chaves::jogador(&pa).unwrap().valor("sensitivity"), Chaves::video(&pv).unwrap().valor("msaa_samples")), (Some("1.35"), Some("4")));
        assert_eq!(mira_atual(&j).unwrap(), PROS[1].mira());

        // Trocou a própria mira no jogo: não está mais com a do pro, e voltar não mexe nela.
        no_jogo(&pa, "cl_crosshaircolor_r", "7");
        assert!(Minha::em_uso(&j).is_none());
        voltar(&j).unwrap();
        let c = Chaves::jogador(&pa).unwrap();
        assert_eq!((c.valor("cl_crosshaircolor_r"), c.valor("cl_crosshair_length"), c.valor("sensitivity")), (Some("7"), Some("2"), Some("1.35")));
        let _ = fs::remove_dir_all(raiz);
    }
}
