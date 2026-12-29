//! O fio que espera o jogo. Um só, quase sempre dormindo: acorda a cada poucos segundos e
//! olha só a lista de nomes de processos. Com anticheat aberto, não toca em programa nenhum.

use crate::{anticheat, config::Config, cs2, medidor, sessao::Sessao, sistema::{Sensor, Uso}};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError}},
    time::{Duration, Instant},
};

pub enum Ordem {
    Visivel(bool),
    Sair,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situacao {
    pub segundos: u64,
    pub notas: Vec<String>,
}

pub enum Evento {
    Uso(Uso),
    Anticheat(Option<&'static str>),
    Comecou,
    Jogando(Situacao),
    /// Quantas medições novas o CS2 deixou.
    Terminou(usize),
}

/// Ajustes e vídeo em uso, guardados junto de cada medição.
pub type Retrato = Arc<dyn Fn() -> (Vec<String>, String) + Send + Sync>;

struct Ativa {
    sessao: Sessao,
    inicio: Instant,
    volta: u32,
}

impl Ativa {
    fn situacao(&self) -> Situacao {
        let mut notas = vec![];
        if self.sessao.trocou_plano() {
            notas.push("Plano de energia trocado até o jogo fechar.".into());
        }
        match self.sessao.contidos() {
            0 => {}
            1 => notas.push("1 processo em economia.".into()),
            n => notas.push(format!("{n} processos em economia.")),
        }
        match self.sessao.fechados {
            0 => {}
            1 => notas.push("Pedi para 1 programa fechar.".into()),
            n => notas.push(format!("Pedi para {n} programas fecharem.")),
        }
        Situacao { segundos: self.inicio.elapsed().as_secs(), notas }
    }
}

/// `ver` diz o que está aberto. Vem de fora para os testes simularem jogo e anticheat sem
/// criar nenhum processo com esses nomes.
pub fn rodar(cfg: Arc<Mutex<Config>>, ordens: Receiver<Ordem>, jogo: Option<PathBuf>, retrato: Retrato, ver: impl Fn() -> anticheat::Situacao, avisar: impl Fn(Evento)) {
    let mut ativa: Option<Ativa> = None;
    let mut visivel = false;
    let mut sensor: Option<Sensor> = None;
    let mut ultimo = None;
    let recolher = || jogo.as_ref().map_or(0, |j| medidor::recolher(j, &*retrato));

    // `pendente`: pode haver algo de uma sessão interrompida para devolver.
    let (mut inicio, mut pendente) = (true, true);
    loop {
        let s = ver();
        if s.anticheat != ultimo {
            ultimo = s.anticheat;
            avisar(Evento::Anticheat(s.anticheat));
        }
        let ac = s.anticheat.is_some();
        if inicio && !s.jogo {
            inicio = false;
            if let Some(j) = &jogo {
                let _ = std::fs::remove_file(j.join("game\\csgo\\cfg").join(cs2::GSI_ANTIGO));
            }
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
                sensor = None;
                let a = Ativa { sessao: Sessao::iniciar(&cfg.lock().unwrap().clone(), ac), inicio: Instant::now(), volta: 0 };
                avisar(Evento::Comecou);
                avisar(Evento::Jogando(a.situacao()));
                ativa = Some(a);
            }
            (true, Some(a)) => {
                a.volta += 1;
                if a.volta % 6 == 0 && !ac {
                    a.sessao.conter(&cfg.lock().unwrap().clone());
                }
                if visivel {
                    avisar(Evento::Jogando(a.situacao()));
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
                sensor = visivel.then(Sensor::novo);
            }
            (false, None) => {
                if let Some(x) = &mut sensor {
                    avisar(Evento::Uso(x.ler()));
                }
            }
        }
        let espera = if ativa.is_none() && visivel { 1500 } else { 3000 };
        match ordens.recv_timeout(Duration::from_millis(espera)) {
            Ok(Ordem::Visivel(v)) => {
                visivel = v;
                sensor = (v && ativa.is_none()).then(Sensor::novo);
                // Duas leituras com um intervalo para o sensor ter o que comparar.
                if v { std::thread::sleep(Duration::from_millis(250)) }
            }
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
    use crate::{anticheat::Situacao as S, config::PlanoSessao};
    use std::{cell::RefCell, sync::mpsc};

    /// Passa pelos estados dados, um por volta do fio, e devolve o que ele avisou.
    fn viver(estados: &[S]) -> Vec<String> {
        // Plano "manter" e nenhum programa: o teste não muda nada no PC.
        let cfg = Config { plano: PlanoSessao::Manter, programas: Default::default(), ..Default::default() };
        let (tx, rx) = mpsc::channel();
        let (i, v) = (RefCell::new(0), RefCell::new(vec![]));
        rodar(Arc::new(Mutex::new(cfg)), rx, None, Arc::new(Default::default), || {
            let mut i = i.borrow_mut();
            let s = estados[(*i).min(estados.len() - 1)];
            *i += 1;
            // Cada ordem acorda o fio na hora, sem esperar os três segundos.
            let _ = tx.send(if *i >= estados.len() { Ordem::Sair } else { Ordem::Visivel(false) });
            s
        }, |e| v.borrow_mut().push(match e {
            Evento::Uso(_) => "uso".into(), Evento::Anticheat(a) => format!("anticheat {}", a.unwrap_or("fechado")), Evento::Comecou => "começou".into(),
            Evento::Jogando(_) => "jogando".into(), Evento::Terminou(_) => "terminou".into(),
        }));
        v.into_inner()
    }

    const NADA: S = S { anticheat: None, jogo: false };
    const JOGO: S = S { anticheat: None, jogo: true };
    const AC: S = S { anticheat: Some("FACEIT"), jogo: false };
    const OS_DOIS: S = S { anticheat: Some("FACEIT"), jogo: true };

    #[test]
    fn com_anticheat_o_tab_continua_aberto() {
        assert_eq!(viver(&[NADA, AC, OS_DOIS, OS_DOIS, AC, AC]), ["anticheat FACEIT", "começou", "jogando", "terminou"]);
    }

    #[test]
    fn com_anticheat_nenhum_programa_e_tocado() {
        // Mesmo com um programa aberto de verdade na lista (o próprio teste), nada é contido.
        let eu = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        let cfg = Config { plano: PlanoSessao::Manter, programas: [(eu, crate::config::Trato::Economia)].into(), ..Default::default() };
        let s = Sessao::iniciar(&cfg, true);
        assert_eq!((s.contidos(), s.fechados, s.trocou_plano()), (0, 0, false));
    }

    #[test]
    fn sem_anticheat_a_sessao_comeca_e_termina() {
        assert_eq!(viver(&[NADA, JOGO, JOGO, NADA, NADA]), ["começou", "jogando", "terminou"]);
    }
}
