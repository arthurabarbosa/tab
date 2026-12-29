//! A regra mais importante do projeto: o tab não pode parecer um cheat.
//!
//! - Nunca abre o processo do jogo, lê memória, injeta, desenha por cima, simula teclado ou
//!   mouse, instala driver ou rastreia eventos do jogo. Com ou sem anticheat.
//! - Pode ficar aberto junto com o CS2 e o anticheat. Nesse caso também deixa os outros
//!   programas em paz: não abre nem muda a prioridade de nenhum processo.
//!
//! O teste `codigo_sem_tecnica_proibida` falha se alguém esquecer.

use crate::{cs2, win};

/// Processos que só existem com o anticheat em uso. O driver da FACEIT fica carregado desde
/// o boot, então ele sozinho não diz nada.
const ABERTOS: &[(&str, &str)] = &[
    ("faceitservice.exe", "FACEIT"),
    ("faceitclient.exe", "FACEIT"),
    ("gcac.exe", "Gamers Club"),
    ("esportalclient.exe", "Esportal"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Situacao {
    pub anticheat: Option<&'static str>,
    pub jogo: bool,
}

pub fn de_lista<'a>(nomes: impl Iterator<Item = &'a str>) -> Situacao {
    let mut s = Situacao::default();
    for n in nomes {
        s.jogo |= n == cs2::EXE;
        s.anticheat = s.anticheat.or(ABERTOS.iter().find(|a| a.0 == n).map(|a| a.1));
    }
    s
}

/// Só a lista de nomes que o Windows entrega a qualquer programa; nenhum processo é aberto.
pub fn situacao() -> Situacao {
    let p = win::processos();
    de_lista(p.iter().map(|p| p.nome.as_str()))
}

/// Para o que o CS2 regrava ao sair (vídeo, mira) ou está usando (cache de shaders).
pub fn jogo_fechado() -> Result<(), String> {
    if situacao().jogo { Err("Feche o CS2 antes: ele regrava esses arquivos ao sair e a mudança se perderia.".into()) } else { Ok(()) }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn reconhece_anticheat_e_jogo() {
        assert_eq!(de_lista(["explorer.exe", "faceit.exe"].into_iter()), Situacao::default());
        assert_eq!(de_lista(["cs2.exe", "faceitservice.exe"].into_iter()), Situacao { anticheat: Some("FACEIT"), jogo: true });
        assert_eq!(de_lista(["gcac.exe"].into_iter()).anticheat, Some("Gamers Club"));
    }

    /// Varre o próprio código atrás do que um anticheat teria motivo para estranhar.
    #[test]
    fn codigo_sem_tecnica_proibida() {
        let proibido = [
            "ReadProcess", "WriteProcess", "VirtualAlloc", "VirtualProtect", "CreateRemote", "QueueUserAPC", "SetWindowsHook", "SetWinEventHook",
            "SendInput", "keybd_event", "mouse_event", "GetAsyncKey", "StartTrace", "OpenTrace", "EnableTrace", "DebugActive", "NtOpen", "NtQuery", "SeDebug",
            "PROCESS_VM", "PROCESS_ALL", "CreateService", "StartService", "NtLoadDriver", "always-on-top", "HWND_TOPMOST", "WS_EX_LAYERED", "SetThreadContext",
            "Image File Execution", "AppInit_DLLs", "BitBlt", "PrintWindow", "EnumProcessModules", "MODULE",
        ];
        // Entra em todas as subpastas: `src/tela` também conta.
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut pastas, mut lidos) = (vec![raiz.join("src"), raiz.join("ui")], 0);
        while let Some(pasta) = pastas.pop() {
            for a in std::fs::read_dir(pasta).unwrap().flatten() {
                let p = a.path();
                if p.is_dir() { pastas.push(p); continue }
                if p.ends_with("anticheat.rs") || !p.extension().is_some_and(|e| e == "rs" || e == "slint") {
                    continue;
                }
                let t = std::fs::read_to_string(&p).unwrap();
                lidos += p.ends_with("src/tela/previa.rs") as usize;
                for x in proibido {
                    assert!(!t.contains(x), "{} usa {x}", p.display());
                }
            }
        }
        assert_eq!(lidos, 1, "a busca não entrou em src/tela");
    }
}
