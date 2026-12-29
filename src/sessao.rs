//! A sessão de jogo: o que muda quando o CS2 abre e volta quando ele fecha.
//! Tudo que é alterado vai antes para `sessao.json`; se o PC desligar no meio, a próxima
//! abertura do tab devolve o que faltou.

use crate::{
    energia, win,
};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Threading::{IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};

const ARQ: &str = "sessao.json";
/// Ficam por último na fila da CPU enquanto o jogo roda.
const EM_ECONOMIA: [&str; 8] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "onedrive.exe"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sessao {
    /// (plano de antes, plano posto pelo tab)
    plano: Option<(String, String)>,
    /// (pid, nascimento, prioridade de antes)
    contidos: Vec<(u32, u64, u32)>,
}

/// Sobe para Alto desempenho só se o plano atual for equilibrado ou econômico.
fn plano_alvo(atual: &str, existentes: &[String]) -> Option<&'static str> {
    ([energia::EQUILIBRADO, energia::ECONOMIA].contains(&atual) && existentes.iter().any(|e| e == energia::ALTO)).then_some(energia::ALTO)
}

impl Sessao {
    /// Com anticheat aberto, só o plano de energia: nenhum outro processo é tocado.
    pub fn iniciar(economia: bool, anticheat: bool) -> Sessao {
        // Se a anterior não terminou direito, o que falta devolver segue nesta: programas em
        // economia e o plano de energia de antes.
        let mut s = Sessao::pendente().unwrap_or_default();
        let (ativo, ids) = (energia::ativo(), energia::planos().into_iter().map(|p| p.id).collect::<Vec<_>>());
        if s.plano.as_ref().is_some_and(|p| Some(&p.1) != ativo.as_ref()) { s.plano = None }
        if let Some(antes) = ativo && let Some(novo) = plano_alvo(&antes, &ids) {
            s.plano = Some((antes, novo.into()));
            s.salvar();
            if energia::ativar(novo).is_err() {
                s.plano = None;
            }
        }
        if economia && !anticheat { s.conter() }
        s
    }

    /// Chamado de novo durante o jogo, porque navegador abre processo novo o tempo todo.
    pub fn conter(&mut self) {
        let novos: Vec<_> = win::processos()
            .into_iter()
            .filter(|p| EM_ECONOMIA.contains(&p.nome.as_str()))
            .filter_map(|p| Some((p.pid, win::nascimento(p.pid)?, win::prioridade(p.pid)?)))
            .filter(|n| !self.contidos.iter().any(|c| (c.0, c.1) == (n.0, n.1)))
            .collect();
        if novos.is_empty() {
            return;
        }
        self.contidos.extend(&novos);
        self.salvar();
        self.contidos.retain(|c| !novos.contains(c) || win::eficiencia(c.0, true, IDLE_PRIORITY_CLASS));
    }

    /// Se ainda houver anticheat, devolve o plano agora e guarda os programas para depois.
    pub fn terminar(mut self, anticheat: bool) {
        if let Some((antes, nosso)) = &self.plano.take() {
            // Se a pessoa trocou o plano durante o jogo, a escolha dela vale.
            if energia::ativo().as_ref() == Some(nosso) {
                let _ = energia::ativar(antes);
            }
        }
        if anticheat && !self.contidos.is_empty() {
            self.salvar();
            return;
        }
        for (pid, nasc, prio) in &self.contidos {
            if win::nascimento(*pid) == Some(*nasc) {
                // Prioridade 0 seria leitura falha: normal é o seguro.
                win::eficiencia(*pid, false, if *prio == 0 { NORMAL_PRIORITY_CLASS } else { *prio });
            }
        }
        let _ = std::fs::remove_file(win::pasta_dados().join(ARQ));
    }

    /// Sobrou algo de uma sessão interrompida?
    pub fn pendente() -> Option<Sessao> {
        win::ler_json(ARQ)
    }

    fn salvar(&self) {
        let _ = win::gravar_json(ARQ, self);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Os testes daqui usam o mesmo `sessao.json`: um por vez.
    fn pendente_de_teste() -> std::sync::MutexGuard<'static, ()> {
        static UM: std::sync::Mutex<()> = std::sync::Mutex::new(());
        UM.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn escolha_do_plano() {
        let v: Vec<String> = [energia::EQUILIBRADO, energia::ALTO, "meu"].map(Into::into).into();
        assert_eq!(plano_alvo(energia::EQUILIBRADO, &v), Some(energia::ALTO));
        assert_eq!((plano_alvo("meu", &v), plano_alvo(energia::ALTO, &v), plano_alvo(energia::EQUILIBRADO, &[])), (None, None, None));
    }

    /// Só navegador e parecidos: nem o jogo, nem a Steam, nem anticheat.
    #[test]
    fn economia_nao_toca_no_jogo() {
        assert!(EM_ECONOMIA.iter().all(|n| !["cs2", "steam.exe", "faceit", "gcac", "gamersclub", "esportal", "easyanticheat", "vgc", "vgtray"].iter().any(|x| n.starts_with(x))));
    }

    #[test]
    fn programas_guardados_com_anticheat_nao_se_perdem() {
        let _vez = pendente_de_teste();
        Sessao { contidos: vec![(1, 2, 3)], plano: None }.terminar(true);
        assert_eq!(Sessao::pendente().unwrap().contidos, [(1, 2, 3)]);
        Sessao::pendente().unwrap().terminar(false);
        assert!(Sessao::pendente().is_none());
    }

    /// Usa um processo descartável criado aqui mesmo.
    #[test]
    fn economia_vai_e_volta() {
        let _vez = pendente_de_teste();
        let mut f = win::comando("ping").args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = f.id();
        let antes = win::prioridade(pid).unwrap();
        let s = Sessao { contidos: vec![(pid, win::nascimento(pid).unwrap(), antes)], ..Default::default() };
        assert!(win::eficiencia(pid, true, IDLE_PRIORITY_CLASS));
        assert_eq!(win::prioridade(pid), Some(IDLE_PRIORITY_CLASS));
        s.terminar(false);
        assert_eq!(win::prioridade(pid), Some(antes));
        f.kill().unwrap();
        f.wait().unwrap();
    }
}
