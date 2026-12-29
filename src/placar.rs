//! O diagnóstico da aba Placar: o que está a favor do FPS, o que segura e o que vale saber.

use crate::{
    ajustes::{self, Contexto, Estado, Impacto, Nivel},
    config::{Config, PlanoSessao},
    cs2::{self, Jogo, Chaves, Veredito},
    energia,
    sistema::Maquina,
    win::{self, Raiz},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lado {
    Favor,
    Contra,
    Aviso,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub lado: Lado,
    pub nome: String,
    pub texto: String,
    /// Rótulo do botão e para onde ele leva; vazio quando não há o que clicar.
    pub acao: &'static str,
    pub alvo: String,
}

fn item(lado: Lado, nome: impl Into<String>, texto: impl Into<String>) -> Item {
    Item { lado, nome: nome.into(), texto: texto.into(), acao: "", alvo: String::new() }
}

impl Item {
    fn com(mut self, acao: &'static str, alvo: impl Into<String>) -> Self {
        (self.acao, self.alvo) = (acao, alvo.into());
        self
    }
}

pub fn gb(b: u64) -> String {
    let g = b as f64 / (1u64 << 30) as f64;
    if g < 1.0 { format!("{} MB", b >> 20) } else if g < 10.0 { format!("{g:.1} GB").replace('.', ",") } else { format!("{g:.0} GB") }
}

/// A melhora saiu no 24H2 (26100) e chegou ao 23H2 no KB5041587, compilação 22631.4112.
fn sem_correcao_ryzen((compilacao, revisao): (u32, u32)) -> bool {
    (22000..26100).contains(&compilacao) && (compilacao, revisao) < (22631, 4112)
}

pub fn avaliar(m: &Maquina, c: &Contexto, jogo: Option<&Jogo>, cfg: &Config) -> Vec<Item> {
    use Lado::*;
    let mut v = vec![];

    let t = m.tela;
    v.push(if t.hz + 1 < t.hz_max {
        item(Contra, format!("Monitor em {} Hz", t.hz), format!("Ele aceita {} Hz nesta resolução.", t.hz_max)).com("Abrir tela", "ms-settings:display-advanced")
    } else {
        item(Favor, format!("Monitor em {} Hz", t.hz), "a maior taxa que ele aceita")
    });

    if let Some(p) = m.pentes.iter().max_by_key(|p| p.nominal) {
        let atual = m.pentes.iter().map(|p| p.atual).min().unwrap_or(0);
        if atual > 0 && atual * 100 < p.nominal * 95 {
            v.push(item(Contra, format!("Memória a {atual} MT/s"), format!("Os pentes suportam {}. Ligue o perfil XMP ou EXPO na BIOS.", p.nominal)));
        } else if atual > 0 {
            v.push(item(Favor, format!("Memória a {atual} MT/s"), "na velocidade dos pentes"));
        }
        v.push(if m.pentes.len() == 1 {
            item(Contra, "Um pente de memória só", "Dois pentes iguais dobram a banda. É das trocas que mais ajudam o 1% low no CS2.")
        } else {
            item(Favor, format!("{} pentes de memória", m.pentes.len()), "banda dobrada")
        });
    }

    if let Some(d) = m.driver_dias {
        v.push(if d > 270 {
            item(Contra, "Driver de vídeo antigo", format!("O seu tem {} meses. Baixe o atual no site do fabricante da placa.", d / 30))
        } else {
            item(Favor, "Driver de vídeo recente", if d < 60 { format!("de {} dias atrás", d.max(0)) } else { format!("de {} meses atrás", d / 30) })
        });
    }

    if let Some(j) = jogo {
        let letra = j.pasta.to_string_lossy().chars().next().unwrap_or('C');
        match win::e_ssd(letra) {
            Some(true) => v.push(item(Favor, "CS2 em SSD", format!("disco {letra}:"))),
            Some(false) => v.push(item(Contra, "CS2 em HD", "Carregamentos lentos e engasgos ao entrar em áreas novas. Mova o jogo para um SSD pela Steam.")),
            None => {}
        }
        if let Some((livre, total)) = win::espaco(&j.pasta.to_string_lossy()) {
            v.push(if livre * 100 < total * 8 {
                item(Contra, "Disco quase cheio", format!("Restam {} no disco do jogo. SSD cheio escreve mais devagar.", gb(livre))).com("Liberar espaço", "ms-settings:storagesense")
            } else {
                item(Favor, "Espaço no disco do jogo", format!("{} livres", gb(livre)))
            });
        }
        if let Some(x) = j.arq_video().and_then(|p| Chaves::video(&p)) {
            v.push(if x.valor("mat_vsync") == Some("1") {
                item(Contra, "V-Sync ligado no CS2", "Prende o FPS ao monitor e atrasa o mouse.").com("Ver vídeo", "cs2:0")
            } else {
                item(Favor, "V-Sync desligado no CS2", "menos atraso no mouse")
            });
        }
        let ruins: Vec<_> = cs2::analisar(&j.opcoes_steam()).into_iter().filter(|a| a.veredito == Veredito::Evite).map(|a| a.texto).collect();
        v.push(if ruins.is_empty() {
            item(Favor, "Opções de inicialização", "nenhuma que atrapalhe")
        } else {
            item(Contra, "Opções de inicialização duvidosas", format!("{} na Steam.", ruins.join(" e "))).com("Ver opções", "cs2:1")
        });
    }

    if let Some(p) = &c.plano_ativo {
        let nome = energia::planos().into_iter().find(|x| x.id == *p).map_or(String::new(), |x| x.nome);
        let economico = [energia::ECONOMIA, energia::EQUILIBRADO].contains(&p.as_str());
        v.push(if economico && cfg.plano == PlanoSessao::Manter {
            item(Contra, format!("Plano de energia {nome}"), "Segura o clock da CPU.").com("Ligar o de alto desempenho", "ajuste:plano-alto")
        } else {
            item(Favor, "Plano de energia", if economico { format!("{nome}, sobe quando o jogo abrir") } else { nome })
        });
    }

    for a in ajustes::CATALOGO.iter().filter(|a| a.nivel == Nivel::Essencial) {
        match a.estado(c) {
            Estado::Ligado => v.push(item(Favor, a.nome, "ajuste ligado")),
            // O que varia de máquina para máquina não conta como ponto contra.
            Estado::Desligado if a.impacto != Impacto::Varia => v.push(item(Contra, a.nome, a.resumo).com("Ligar", format!("ajuste:{}", a.id))),
            _ => {}
        }
    }

    // Só entra o que tem medição ou documento por trás.
    if jogo.is_some_and(Jogo::steam_grava) {
        v.push(item(Contra, "Steam gravando as partidas", "Gravar em segundo plano tirou 6% do FPS médio e 4% do 1% low em testes no CS2. Em Gravação de jogo, na Steam, escolha Desativada ou Manual.").com("Abrir a Steam", "steam:gravacao"));
    }
    if win::reg_num(Raiz::Usuario, "Software\\AMD\\DVR", "InstantReplayEnabled") == Some(1) {
        v.push(item(Contra, "Repetição instantânea da AMD ligada", "O AMD Software grava o tempo todo, como a Steam faria. Desligue em Gravar e transmitir, no aplicativo da AMD."));
    }
    if win::custo_do_relogio() > 400.0 {
        v.push(item(Contra, "Relógio do Windows no modo lento", "Cada leitura do tempo passa pelo sistema, e o jogo faz milhares por quadro. Costuma ser sobra de algum pacote de tweaks. Cole o comando num terminal como administrador e reinicie.").com("Copiar comando", "copiar:bcdedit /deletevalue useplatformclock"));
    }
    if m.cpu.contains("Ryzen") && sem_correcao_ryzen(win::versao()) {
        v.push(item(Contra, "Windows sem a correção para Ryzen", "Desde agosto de 2024 o Windows prevê melhor os saltos nos Ryzen. No Ryzen 5000 o ganho médio medido foi de 2%.").com("Abrir atualizações", "ms-settings:windowsupdate"));
    }

    let (usada, total) = win::memoria();
    if usada * 100 > total * 80 {
        v.push(item(Aviso, format!("Memória em {}%", usada * 100 / total), "Sem folga, o Windows usa o disco e o jogo engasga. Feche o que não estiver usando.").com("Ver o que abre com o Windows", "ms-settings:startupapps"));
    }
    if win::reg_num(Raiz::Maquina, "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity", "Enabled") == Some(1) {
        v.push(
            item(Aviso, "Integridade de memória ligada", "É uma proteção do Windows. Em dois testes no CS2 ela custou de 2% a 3% do FPS médio; no 1% low, um perdeu 5% e o outro não viu diferença clara. O tab não mexe nela, e a FACEIT pode exigir que fique ligada.")
                .com("Abrir Segurança", "windowsdefender://coreisolation"),
        );
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::{sistema::Pente, win::Tela};

    #[test]
    fn correcao_do_ryzen() {
        assert!(sem_correcao_ryzen((22631, 3000)) && sem_correcao_ryzen((22621, 9999)));
        assert!(!sem_correcao_ryzen((22631, 4112)) && !sem_correcao_ryzen((26100, 1)) && !sem_correcao_ryzen((26300, 1)) && !sem_correcao_ryzen((19045, 5000)));
        // O relógio rápido fica bem abaixo do limite até numa versão sem otimização.
        assert!(win::custo_do_relogio() < 5000.0);
    }

    #[test]
    fn aponta_monitor_e_memoria() {
        let mut m = Maquina {
            tela: Tela { largura: 1920, altura: 1080, hz: 60, hz_max: 180 },
            pentes: vec![Pente { mb: 8192, nominal: 3200, atual: 2133 }],
            driver_dias: Some(400),
            ..Default::default()
        };
        let contra = |m: &Maquina| avaliar(m, &Contexto::default(), None, &Config::default()).into_iter()
            .filter(|i| i.lado == Lado::Contra && !i.alvo.starts_with("ajuste:")).map(|i| i.nome).collect::<Vec<_>>();
        assert_eq!(contra(&m), ["Monitor em 60 Hz", "Memória a 2133 MT/s", "Um pente de memória só", "Driver de vídeo antigo"]);
        // 143 contra 144 é arredondamento do Windows, não problema.
        m.tela = Tela { hz: 143, hz_max: 144, ..m.tela };
        m.pentes = vec![Pente { mb: 8192, nominal: 3200, atual: 3200 }; 2];
        m.driver_dias = Some(10);
        assert!(contra(&m).is_empty());
    }
}
