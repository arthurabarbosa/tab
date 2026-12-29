//! O botão de FPS das primeiras versões virou os perfis de `perfis.rs`. Aqui fica só o
//! caminho de volta para quem já tinha usado: devolve o plano de energia e o vídeo de antes.

use crate::{
    ajustes::{self, Contexto, Diario, Passo},
    cs2::{Chaves, Jogo},
    energia, pros, win,
};
use serde::{Deserialize, Serialize};

const ARQ: &str = "turbo.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Feito {
    pub quando: u64,
    registros: Vec<u64>,
    plano: Option<(String, String)>,
    video: Vec<(String, String, String)>,
}

pub fn feito() -> Option<Feito> {
    win::ler_json(ARQ)
}

fn video(j: Option<&Jogo>) -> Option<(std::path::PathBuf, Chaves)> {
    let p = j?.arq_video()?;
    let v = Chaves::video(&p)?;
    Some((p, v))
}

pub fn desfazer(c: &Contexto, j: Option<&Jogo>) -> Vec<String> {
    let Some(f) = feito() else { return vec![] };
    let d = Diario::abrir();
    let passos = f.registros.iter().rev().filter(|i| d.registros.iter().any(|r| r.id == **i && !r.desfeito)).map(|i| Passo::Desfazer(*i)).collect();
    let mut erros = ajustes::executar(passos, c);
    if let Some((antes, nosso)) = &f.plano && energia::ativo().as_ref() == Some(nosso) && let Err(e) = energia::ativar(antes) {
        erros.push(e);
    }
    if let Some((p, mut v)) = video(j) {
        // Só o que ainda está como o botão deixou.
        let trocas: Vec<_> = f.video.iter().filter(|(k, _, n)| v.valor(k) == Some(n)).map(|(k, a, n)| (k.clone(), n.clone(), a.clone())).collect();
        if !trocas.is_empty() {
            trocas.iter().for_each(|(k, _, n)| v.trocar(k, n));
            match v.salvar(&p) {
                Ok(()) => pros::acompanhar(&trocas),
                Err(e) => erros.push(e),
            }
        }
    }
    if erros.is_empty() {
        let _ = std::fs::remove_file(win::pasta_dados().join(ARQ));
    }
    erros
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn video_volta_so_no_que_ninguem_mexeu() {
        let _vez = pros::UM_POR_VEZ.lock();
        let raiz = std::env::temp_dir().join(format!("tab-turbo-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("730\\local\\cfg")).unwrap();
        let j = Jogo { conta: Some(raiz.clone()), ..Default::default() };
        let p = j.arq_video().unwrap();
        let t = |msaa: &str, sombra: &str| format!("\"video.cfg\"\n{{\n\t\"setting.msaa_samples\"\t\"{msaa}\"\n\t\"setting.videocfg_shadow_quality\"\t\"{sombra}\"\n}}\n");
        std::fs::write(&p, t("2", "1")).unwrap();
        let par = |k: &str, a: &str, n: &str| (k.to_string(), a.to_string(), n.to_string());
        win::gravar_json(ARQ, &Feito { video: vec![par("msaa_samples", "8", "2"), par("videocfg_shadow_quality", "2", "0")], ..Default::default() }).unwrap();
        assert!(desfazer(&Contexto::default(), Some(&j)).is_empty());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), t("8", "1"));
        assert!(feito().is_none());
        let _ = std::fs::remove_dir_all(raiz);
    }
}
