//! Os três perfis de otimização: um clique liga o que o perfil inclui e devolve o que só o
//! perfil mais forte tinha ligado. O que a pessoa já usava antes do tab não é desligado.

use crate::{
    ajustes::{self, Ajuste, Contexto, Diario, Estado, Nivel, Passo},
    win,
};

pub struct Perfil {
    pub nome: &'static str,
    pub frase: &'static str,
    pub nivel: Nivel,
    pub muda: &'static [&'static str],
    pub fica: &'static [&'static str],
}

pub static PERFIS: [Perfil; 3] = [
    Perfil {
        nome: "Essencial", nivel: Nivel::Essencial,
        frase: "Só o que ajuda sem você notar diferença no PC.",
        muda: &["Gravação da Game Bar em segundo plano", "Prioridade do jogo no Windows", "Edge aberto depois de fechado", "Apps instalados sozinhos"],
        fica: &["Aparência do Windows", "Consumo e temperatura", "Busca, widgets e notificações"],
    },
    Perfil {
        nome: "Equilibrado", nivel: Nivel::Equilibrado,
        frase: "Para quem joga e usa o PC para o resto também.",
        muda: &["Tudo do Essencial", "Energia do USB e da placa de vídeo", "Apps da loja e widgets", "Transparência e aceleração do mouse"],
        fica: &["Animações do Windows", "Busca de arquivos"],
    },
    Perfil {
        nome: "Desempenho", nivel: Nivel::Desempenho,
        frase: "O máximo de FPS. O PC esquenta e gasta mais.",
        muda: &["Tudo do Equilibrado", "CPU sempre no clock alto", "Animações e busca de arquivos", "Serviços que rodam sem você usar"],
        fica: &["Antivírus e Windows Update", "Exigências do anticheat", "Seus arquivos e programas"],
    },
];

/// Em notebook, deixar a CPU sempre no alto só esquenta e acaba com a bateria.
const SO_MESA: [&str; 3] = ["nucleos", "clock-minimo", "turbo-cpu"];

/// O que um perfil liga neste PC.
pub fn itens(p: &Perfil, notebook: bool) -> impl Iterator<Item = &'static Ajuste> {
    let nivel = p.nivel;
    ajustes::CATALOGO.iter().filter(move |a| a.nivel <= nivel && !(notebook && SO_MESA.contains(&a.id)))
}

/// Os passos para sair do estado atual e chegar no perfil.
pub fn passos(p: &Perfil, c: &Contexto, d: &Diario) -> Vec<Passo> {
    let notebook = win::e_notebook();
    let quer: Vec<_> = itens(p, notebook).map(|a| a.id).collect();
    let liga = itens(p, notebook).filter(|a| a.estado(c) == Estado::Desligado).map(|a| Passo::Mudar(a.id.into(), true));
    let volta = ajustes::CATALOGO.iter().filter(|a| !quer.contains(&a.id) && d.ativo(a.id).is_some_and(|i| d.registros[i].ligou) && a.estado(c) == Estado::Ligado).map(|a| Passo::Mudar(a.id.into(), false));
    liga.chain(volta).collect()
}

/// O perfil mais forte que está inteiro ligado.
pub fn em_uso(c: &Contexto) -> Option<usize> {
    let notebook = win::e_notebook();
    (0..PERFIS.len()).rev().find(|i| itens(&PERFIS[*i], notebook).all(|a| a.estado(c) != Estado::Desligado))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_perfil_soma_ao_anterior() {
        let n: Vec<_> = PERFIS.iter().map(|p| itens(p, false).map(|a| a.id).collect::<Vec<_>>()).collect();
        assert!(n[0].len() < n[1].len() && n[1].len() < n[2].len() && n[2].len() < ajustes::CATALOGO.len());
        assert!(n[0].iter().all(|x| n[1].contains(x)) && n[1].iter().all(|x| n[2].contains(x)));
        // O que quebra alguma coisa para quem não sabe nunca entra num perfil.
        assert!(["impressora", "mpo", "sysmain"].iter().all(|x| !n[2].contains(x)));
        assert!(itens(&PERFIS[2], true).all(|a| !SO_MESA.contains(&a.id)));
        assert!(itens(&PERFIS[0], false).all(|a| !a.reinicio), "o Essencial vale na hora");
    }
}
