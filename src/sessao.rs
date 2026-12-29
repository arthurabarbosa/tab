//! A sessão de jogo: o que muda quando o CS2 abre e volta quando ele fecha.
//! Tudo que é alterado vai antes para `sessao.json`; se o PC desligar no meio, a próxima
//! abertura do tab devolve o que faltou.

use crate::{
    config::{Config, PlanoSessao, Trato},
    energia,
    sistema::protegido,
    win,
};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Threading::{IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};

const ARQ: &str = "sessao.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sessao {
    /// (plano de antes, plano posto pelo tab)
    plano: Option<(String, String)>,
    /// (pid, nascimento, prioridade de antes)
    contidos: Vec<(u32, u64, u32)>,
    #[serde(skip)]
    pub fechados: usize,
}

/// Qual plano usar na sessão, se for para trocar.
pub fn plano_alvo(p: &PlanoSessao, atual: &str, existentes: &[String]) -> Option<String> {
    let alvo = match p {
        PlanoSessao::Manter => return None,
        PlanoSessao::Fixo(id) => id.as_str(),
        PlanoSessao::Auto if [energia::EQUILIBRADO, energia::ECONOMIA].contains(&atual) => energia::ALTO,
        PlanoSessao::Auto => return None,
    };
    (alvo != atual && existentes.iter().any(|e| e == alvo)).then(|| alvo.into())
}

impl Sessao {
    /// Com anticheat aberto, só o plano de energia: nenhum outro processo é tocado.
    pub fn iniciar(cfg: &Config, anticheat: bool) -> Sessao {
        let mut s = Sessao::default();
        let ids: Vec<_> = energia::planos().into_iter().map(|p| p.id).collect();
        if let Some(antes) = energia::ativo()
            && let Some(novo) = plano_alvo(&cfg.plano, &antes, &ids)
        {
            s.plano = Some((antes, novo.clone()));
            s.salvar();
            if energia::ativar(&novo).is_err() {
                s.plano = None;
            }
        }
        if anticheat {
            return s;
        }
        for p in win::processos() {
            if cfg.programas.get(&p.nome) == Some(&Trato::Fechar) && !protegido(&p.nome) {
                win::pedir_fechamento(p.pid);
                s.fechados += 1;
            }
        }
        s.conter(cfg);
        s
    }

    /// Põe em economia os programas escolhidos. Chamado de novo durante o jogo,
    /// porque navegador abre processo novo o tempo todo.
    pub fn conter(&mut self, cfg: &Config) {
        if !cfg.economia { return }
        let novos: Vec<_> = win::processos()
            .into_iter()
            .filter(|p| cfg.programas.get(&p.nome) == Some(&Trato::Economia) && !protegido(&p.nome))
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

    pub fn contidos(&self) -> usize {
        self.contidos.len()
    }
    pub fn trocou_plano(&self) -> bool {
        self.plano.is_some()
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

    #[test]
    fn escolha_do_plano() {
        let v: Vec<String> = [energia::EQUILIBRADO, energia::ALTO, "meu"].map(Into::into).into();
        assert_eq!(plano_alvo(&PlanoSessao::Auto, energia::EQUILIBRADO, &v).as_deref(), Some(energia::ALTO));
        assert_eq!(plano_alvo(&PlanoSessao::Auto, "meu", &v), None);
        assert_eq!(plano_alvo(&PlanoSessao::Manter, energia::EQUILIBRADO, &v), None);
        assert_eq!(plano_alvo(&PlanoSessao::Fixo("sumiu".into()), "meu", &v), None);
    }

    /// Usa um processo descartável criado aqui mesmo.
    #[test]
    fn economia_vai_e_volta() {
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
