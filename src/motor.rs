//! O fio que espera o jogo. Um só, quase sempre dormindo: acorda a cada poucos segundos e
//! olha só a lista de nomes de processos. Com anticheat aberto, não toca em programa nenhum.

use crate::{anticheat, config::Config, medidor, sessao::Sessao};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError}},
    time::{Duration, Instant},
};

pub enum Ordem {
    Visivel(bool),
    Sair,
}

pub enum Evento {
    Comecou,
    /// Há quantos segundos o jogo está aberto
    Jogando(u64),
    /// Quantas medições novas o CS2 deixou.
    Terminou(usize),
}

struct Ativa {
    sessao: Sessao,
    inicio: Instant,
    volta: u32,
}

/// `ver` diz o que está aberto e `iniciar` começa a sessão (economia, anticheat aberto). Vêm de
/// fora para os testes simularem jogo e anticheat sem criar processo nem mudar nada no PC.
pub fn rodar(cfg: Arc<Mutex<Config>>, ordens: Receiver<Ordem>, jogo: Option<PathBuf>, ver: impl Fn() -> anticheat::Situacao, iniciar: impl Fn(bool, bool) -> Sessao, avisar: impl Fn(Evento)) {
    let mut ativa: Option<Ativa> = None;
    let mut visivel = false;
    let recolher = || jogo.as_ref().map_or(0, |j| medidor::recolher(j));

    // `pendente`: pode haver algo de uma sessão interrompida para devolver.
    let (mut inicio, mut pendente) = (true, true);
    loop {
        let s = ver();
        let ac = s.anticheat.is_some();
        if inicio && !s.jogo {
            inicio = false;
            match recolher() {
                0 => {}
                n => avisar(Evento::Terminou(n)),
            }
        }
        if pendente && !ac && !s.jogo && ativa.is_none() {
            pendente = false;
            if let Some(p) = Sessao::pendente() {
                p.terminar(false);
            }
        }
        match (s.jogo, &mut ativa) {
            (true, None) => {
                let economia = cfg.lock().unwrap().economia;
                let a = Ativa { sessao: iniciar(economia, ac), inicio: Instant::now(), volta: 0 };
                avisar(Evento::Comecou);
                avisar(Evento::Jogando(0));
                ativa = Some(a);
            }
            (true, Some(a)) => {
                a.volta += 1;
                if a.volta % 6 == 0 && !ac && cfg.lock().unwrap().economia {
                    a.sessao.conter();
                }
                if visivel {
                    avisar(Evento::Jogando(a.inicio.elapsed().as_secs()));
                }
            }
            (false, Some(_)) => {
                if let Some(a) = ativa.take() {
                    a.sessao.terminar(ac);
                    pendente = true;
                }
                // O jogo ainda pode estar fechando o arquivo.
                std::thread::sleep(Duration::from_secs(1));
                avisar(Evento::Terminou(recolher()));
            }
            (false, None) => {}
        }
        match ordens.recv_timeout(Duration::from_secs(3)) {
            Ok(Ordem::Visivel(v)) => visivel = v,
            Ok(Ordem::Sair) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(a) = ativa.take() {
                    a.sessao.terminar(ver().anticheat.is_some());
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::anticheat::Situacao as S;
    use std::{cell::RefCell, sync::mpsc};

    /// Passa pelos estados dados, um por volta do fio, e devolve o que ele avisou.
    fn viver(estados: &[S]) -> Vec<&'static str> {
        let cfg = Config { economia: false, ..Default::default() };
        let (tx, rx) = mpsc::channel();
        let (i, v) = (RefCell::new(0), RefCell::new(vec![]));
        rodar(Arc::new(Mutex::new(cfg)), rx, None, || {
            let mut i = i.borrow_mut();
            let s = estados[(*i).min(estados.len() - 1)];
            *i += 1;
            // Cada ordem acorda o fio na hora, sem esperar os três segundos.
            let _ = tx.send(if *i >= estados.len() { Ordem::Sair } else { Ordem::Visivel(false) });
            s
        }, |_, _| Sessao::default(), |e| v.borrow_mut().push(match e {
            Evento::Comecou => "começou",
            Evento::Jogando(_) => "jogando", Evento::Terminou(_) => "terminou",
        }));
        v.into_inner()
    }

    const NADA: S = S { anticheat: None, jogo: false };
    const JOGO: S = S { anticheat: None, jogo: true };
    const AC: S = S { anticheat: Some("FACEIT"), jogo: false };
    const OS_DOIS: S = S { anticheat: Some("FACEIT"), jogo: true };

    #[test]
    fn com_anticheat_o_tab_continua_aberto() {
        assert_eq!(viver(&[NADA, AC, OS_DOIS, OS_DOIS, AC, AC]), ["começou", "jogando", "terminou"]);
    }

    #[test]
    fn sem_anticheat_a_sessao_comeca_e_termina() {
        assert_eq!(viver(&[NADA, JOGO, JOGO, NADA, NADA]), ["começou", "jogando", "terminou"]);
    }
}
