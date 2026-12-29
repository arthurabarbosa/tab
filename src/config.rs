//! Preferências de quem usa.

use crate::win;
use crate::{pros::Partes, treino::Foco};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// O que fazer com um programa aberto enquanto o jogo roda.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trato {
    Economia,
    Fechar,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlanoSessao {
    /// Sobe para Alto desempenho só se o plano atual for equilibrado ou econômico.
    Auto,
    Manter,
    Fixo(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    // sessão
    pub plano: PlanoSessao,
    pub programas: BTreeMap<String, Trato>,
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
    /// Versões antigas gravavam 800 sem perguntar.
    #[serde(rename = "dpi", skip_serializing)]
    pub dpi_antigo: Option<u32>,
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
        let eco = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "onedrive.exe"];
        Config {
            plano: PlanoSessao::Auto,
            programas: eco.iter().map(|n| (n.to_string(), Trato::Economia)).collect(),
            medir: true,
            esconder: true,
            economia: true,
            args: "-console".into(),
            usar_cfg: false,
            fps_max: "0".into(),
            telemetria: false,
            cfg_extra: String::new(),
            dpi: None,
            dpi_antigo: None,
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
        win::ler_json::<Config>(ARQ).unwrap_or_default().com_dpi()
    }
    fn com_dpi(mut self) -> Self {
        // Um 800 antigo pode ser só o padrão; qualquer outro número alguém digitou.
        self.dpi = self.dpi.or(self.dpi_antigo.filter(|d| *d != 800));
        self
    }
    pub fn salvar(&self) -> Result<(), String> {
        win::gravar_json(ARQ, self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn dpi_so_o_que_a_pessoa_digitou() {
        let le = |t: &str| serde_json::from_str::<Config>(t).unwrap().com_dpi().dpi;
        assert_eq!((le("{}"), le(r#"{"dpi":800}"#), le(r#"{"dpi":1600}"#), le(r#"{"dpi_mouse":800,"dpi":1600}"#)), (None, None, Some(1600), Some(800)));
        let c = Config { dpi: Some(800), ..Default::default() };
        assert_eq!(le(&serde_json::to_string(&c).unwrap()), Some(800));
    }
}
