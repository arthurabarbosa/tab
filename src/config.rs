//! Preferências de quem usa.

use crate::win;
use crate::{pros::Partes, treino::Foco};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    // sessão
    pub medir: bool,
    pub esconder: bool,
    /// Pôr navegadores e parecidos em economia enquanto o jogo roda
    pub economia: bool,
    // jogo
    pub args: String,
    pub usar_cfg: bool,
    pub fps_max: String,
    pub telemetria: bool,
    pub cfg_extra: String,
    // pros e faceit
    /// Nem o Windows nem o CS2 dizem o DPI do mouse: só vale o que a pessoa escreveu.
    #[serde(rename = "dpi_mouse")]
    pub dpi: Option<u32>,
    pub partes: Partes,
    pub nick: String,
    /// 0 FACEIT, 1 HLTV 3.0
    pub rating: u8,
    pub foco: Option<Foco>,
    // app
    pub bandeja: bool,
    pub internet: bool,
    pub tema: i32,
    pub compacto: bool,
    /// 0 sem animação, 1 rápida, 2 suave
    pub movimento: u8,
    /// Lateral com os nomes das abas
    pub lateral: bool,
    /// Tamanho da janela, sem contar a escala do Windows, e se estava maximizada
    pub janela: Option<(f32, f32, bool)>,
    /// Seleção salva em "Meu perfil".
    pub perfil: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            medir: true,
            esconder: true,
            economia: true,
            args: "-console".into(),
            usar_cfg: false,
            fps_max: "0".into(),
            telemetria: false,
            cfg_extra: String::new(),
            dpi: None,
            partes: Partes::default(),
            nick: String::new(),
            rating: 1,
            foco: None,
            bandeja: true,
            internet: true,
            tema: 0,
            compacto: false,
            movimento: 2,
            lateral: false,
            janela: None,
            perfil: vec![],
        }
    }
}

const ARQ: &str = "config.json";

impl Config {
    pub fn abrir() -> Self {
        win::ler_json(ARQ).unwrap_or_default()
    }
    pub fn salvar(&self) -> Result<(), String> {
        win::gravar_json(ARQ, self)
    }
}
