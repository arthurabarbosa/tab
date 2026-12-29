//! Catálogo de ajustes e o motor que liga, desliga e desfaz.
//!
//! Regras do motor:
//! 1. nada é escrito sem antes guardar o valor que estava lá;
//! 2. se um passo falha, os anteriores voltam;
//! 3. desfazer só mexe no que ainda está como o tab deixou.

use crate::{
    energia,
    win::{self, Raiz, Valor},
};
use Categoria::*;
use Impacto::*;
use Nivel::*;
use Raiz::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Categoria {
    Jogo,
    Energia,
    Fundo,
    Aparencia,
    Entrada,
    Rede,
}

impl Categoria {
    pub const TODAS: [Categoria; 6] = [Jogo, Energia, Fundo, Aparencia, Entrada, Rede];
    pub fn nome(self) -> &'static str {
        match self {
            Jogo => "Jogo e vídeo",
            Energia => "Energia",
            Fundo => "Segundo plano",
            Aparencia => "Aparência",
            Entrada => "Mouse e teclado",
            Rede => "Rede",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Impacto {
    Alto,
    Medio,
    Baixo,
    Varia,
}

/// O primeiro perfil que inclui o ajuste. `Avulso` só entra quando a pessoa escolhe.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Nivel {
    Essencial,
    Equilibrado,
    Desempenho,
    Avulso,
}

#[derive(Clone, Copy)]
pub enum V {
    Num(u32),
    Txt(&'static str),
    Nada,
}

impl V {
    fn valor(self) -> Valor {
        match self {
            V::Num(n) => Valor::Num(n),
            V::Txt(t) => Valor::Texto(t.into()),
            V::Nada => Valor::Ausente,
        }
    }
}

/// Onde um ajuste mexe.
pub enum Alvo {
    Reg { raiz: Raiz, caminho: &'static str, nome: &'static str, ligado: V, padrao: V },
    /// Pedaço `chave=valor;` dentro de um texto que guarda vários (preferências do DirectX).
    /// `nome` vazio significa "o caminho do cs2.exe".
    Par { caminho: &'static str, nome: &'static str, chave: &'static str, ligado: &'static str },
    /// Configuração do plano de energia; vale para todos os planos.
    Energia { sub: &'static str, conf: &'static str, ligado: u32, padrao: u32 },
    /// O plano de energia em uso, quando ele segura o clock.
    Plano,
}

pub struct Ajuste {
    pub id: &'static str,
    pub nome: &'static str,
    /// O que muda, em uma linha.
    pub resumo: &'static str,
    /// Por que ajuda e quando não ajuda.
    pub detalhe: &'static str,
    pub categoria: Categoria,
    pub impacto: Impacto,
    pub nivel: Nivel,
    pub admin: bool,
    pub reinicio: bool,
    /// O Windows já se comporta assim quando a chave não existe.
    pub ausente_ok: bool,
    pub alvos: &'static [Alvo],
}

const CPU: &str = "54533251-82be-4824-96c1-47b60b740d00";
const DX: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
const JANELAS: &str = "Control Panel\\Desktop\\WindowMetrics";
const GRAFICOS: &str = "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers";

pub static CATALOGO: &[Ajuste] = &[
    Ajuste {
        id: "gravacao", nome: "Desligar gravação em segundo plano",
        resumo: "A Game Bar para de gravar os últimos minutos do jogo.",
        detalhe: "Essa gravação ocupa o codificador da placa e disco o tempo todo. Se você usa Win+Alt+G para salvar jogadas, deixe ligada. OBS e o gravador da AMD não são afetados.",
        categoria: Jogo, impacto: Alto, nivel: Essencial, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Usuario, caminho: "System\\GameConfigStore", nome: "GameDVR_Enabled", ligado: V::Num(0), padrao: V::Num(1) },
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", nome: "AppCaptureEnabled", ligado: V::Num(0), padrao: V::Num(1) },
        ],
    },
    Ajuste {
        id: "modo-jogo", nome: "Modo de Jogo",
        resumo: "O Windows segura atualizações e tarefas enquanto você joga.",
        detalhe: "Já vem ligado no Windows 11. Aqui serve para garantir que ninguém desligou.",
        categoria: Jogo, impacto: Baixo, nivel: Essencial, admin: false, reinicio: false, ausente_ok: true,
        alvos: &[Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\GameBar", nome: "AutoGameModeEnabled", ligado: V::Num(1), padrao: V::Num(0) }],
    },
    Ajuste {
        id: "gpu-dedicada", nome: "CS2 na placa de vídeo dedicada",
        resumo: "Fixa o cs2.exe na GPU de alto desempenho.",
        detalhe: "Decisivo em notebook com duas GPUs. Em PC com uma placa só não muda o FPS, mas evita surpresa com monitor virtual (Parsec, por exemplo).",
        categoria: Jogo, impacto: Varia, nivel: Essencial, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Par { caminho: DX, nome: "", chave: "GpuPreference", ligado: "2" }],
    },
    Ajuste {
        id: "janela-otimizada", nome: "Otimizações para jogos em janela",
        resumo: "Menos atraso em tela cheia sem borda.",
        detalhe: "O Windows troca o modo antigo de apresentação pelo moderno em jogos DirectX 10 e 11. Em tela cheia exclusiva não faz diferença.",
        categoria: Jogo, impacto: Medio, nivel: Essencial, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Par { caminho: DX, nome: "DirectXUserGlobalSettings", chave: "SwapEffectUpgradeEnable", ligado: "1" }],
    },
    Ajuste {
        id: "hags", nome: "Agendamento de GPU por hardware",
        resumo: "A própria placa organiza a fila de quadros.",
        detalhe: "Depende da placa e do driver. Se piorar, desligue aqui. Se a sua placa não suporta, o Windows ignora.",
        categoria: Jogo, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[Alvo::Reg { raiz: Maquina, caminho: GRAFICOS, nome: "HwSchMode", ligado: V::Num(2), padrao: V::Num(1) }],
    },
    Ajuste {
        id: "mpo", nome: "Desligar sobreposição multiplano",
        resumo: "Corrige piscadas e engasgos com dois monitores.",
        detalhe: "Só vale a pena se você vê a tela piscar ou engasgar com vídeo aberto no segundo monitor. Sem esse problema, deixe como está: desligar pode aumentar o atraso em janela.",
        categoria: Jogo, impacto: Varia, nivel: Avulso, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Microsoft\\Windows\\Dwm", nome: "OverlayTestMode", ligado: V::Num(5), padrao: V::Nada }],
    },
    Ajuste {
        id: "usb", nome: "USB sempre acordado",
        resumo: "Impede o Windows de suspender mouse, teclado e headset.",
        detalhe: "Evita aquele atraso ou queda de um periférico depois de alguns segundos parado. Gasta um pouco mais de energia.",
        categoria: Energia, impacto: Medio, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Energia { sub: "2a737441-1930-4402-8d77-b2bebba308a3", conf: "48e6b7a6-50f5-4782-a5d4-53bb8f07e226", ligado: 0, padrao: 1 }],
    },
    Ajuste {
        id: "pcie", nome: "PCI Express sem economia",
        resumo: "A ligação entre CPU e placa de vídeo não cochila.",
        detalhe: "Remove a latência de acordar o barramento. O ganho aparece nos engasgos, não na média de FPS. No notebook, reduz a bateria.",
        categoria: Energia, impacto: Medio, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Energia { sub: "501a4d13-42af-4429-9fd1-a8218c268e20", conf: "ee12f906-d277-404b-b6da-e5fa1a576df5", ligado: 0, padrao: 1 }],
    },
    Ajuste {
        id: "nucleos", nome: "Núcleos sempre disponíveis",
        resumo: "O Windows não estaciona núcleos da CPU.",
        detalhe: "Estacionar núcleos economiza energia, mas acordá-los custa tempo bem na hora em que o jogo precisa. Esquenta um pouco mais em repouso. Não use em Ryzen X3D com dois CCDs: lá o estacionamento é proposital.",
        categoria: Energia, impacto: Varia, nivel: Desempenho, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Energia { sub: CPU, conf: "0cc5b647-c1df-4637-891a-dec35c318583", ligado: 100, padrao: 10 }],
    },
    Ajuste {
        id: "clock-minimo", nome: "CPU sem reduzir o clock",
        resumo: "Estado mínimo do processador em 100%.",
        detalhe: "Evita subidas e descidas de frequência. Processadores recentes já trocam de clock em menos de um milissegundo, então meça antes de manter: aumenta calor e consumo.",
        categoria: Energia, impacto: Baixo, nivel: Desempenho, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Energia { sub: CPU, conf: "893dee8e-2bef-41e0-89c6-b55d0929964c", ligado: 100, padrao: 5 }],
    },
    Ajuste {
        id: "edge", nome: "Edge fechado de verdade",
        resumo: "O navegador não fica carregado depois de fechado.",
        detalhe: "Libera memória e processos. O Edge passa a mostrar \"gerenciado pela organização\", porque a mudança é feita por política.",
        categoria: Fundo, impacto: Medio, nivel: Essencial, admin: true, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Edge", nome: "StartupBoostEnabled", ligado: V::Num(0), padrao: V::Nada },
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Edge", nome: "BackgroundModeEnabled", ligado: V::Num(0), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "transparencia", nome: "Sem transparência na interface",
        resumo: "Barra de tarefas e menus ficam opacos.",
        detalhe: "Tira um pouco de trabalho da GPU. Só se nota em placa integrada ou com o jogo em janela.",
        categoria: Aparencia, impacto: Baixo, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", nome: "EnableTransparency", ligado: V::Num(0), padrao: V::Num(1) }],
    },
    Ajuste {
        id: "teclas-aderencia", nome: "Sem aviso de teclas de aderência",
        resumo: "Apertar Shift cinco vezes não tira você do jogo.",
        detalhe: "Desliga só o atalho. O recurso de acessibilidade continua disponível nas Configurações do Windows.",
        categoria: Entrada, impacto: Medio, nivel: Essencial, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Reg { raiz: Usuario, caminho: "Control Panel\\Accessibility\\StickyKeys", nome: "Flags", ligado: V::Txt("506"), padrao: V::Txt("510") }],
    },
    Ajuste {
        id: "aceleracao-mouse", nome: "Mouse sem aceleração",
        resumo: "O ponteiro anda sempre na mesma proporção da mão.",
        detalhe: "O CS2 lê o mouse direto e já ignora a aceleração. O ganho é treinar a mesma mira no Windows, em outros jogos e em treinadores de mira.",
        categoria: Entrada, impacto: Baixo, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Usuario, caminho: "Control Panel\\Mouse", nome: "MouseSpeed", ligado: V::Txt("0"), padrao: V::Txt("1") },
            Alvo::Reg { raiz: Usuario, caminho: "Control Panel\\Mouse", nome: "MouseThreshold1", ligado: V::Txt("0"), padrao: V::Txt("6") },
            Alvo::Reg { raiz: Usuario, caminho: "Control Panel\\Mouse", nome: "MouseThreshold2", ligado: V::Txt("0"), padrao: V::Txt("10") },
        ],
    },
    Ajuste {
        id: "entrega", nome: "Não distribuir atualizações",
        resumo: "Seu PC para de enviar pedaços do Windows Update para outros.",
        detalhe: "Esse envio usa sua internet sem avisar e pode subir o ping. Você continua recebendo atualizações normalmente, direto da Microsoft.",
        categoria: Rede, impacto: Medio, nivel: Essencial, admin: true, reinicio: false, ausente_ok: false,
        alvos: &[Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization", nome: "DODownloadMode", ligado: V::Num(0), padrao: V::Nada }],
    },
    Ajuste {
        id: "plano-alto", nome: "Plano de energia de alto desempenho",
        resumo: "A CPU sobe o clock sem esperar.",
        detalhe: "Em Ryzen recente o equilibrado já entrega o mesmo. Vale tentar em processador mais antigo ou Intel. Se você já usa outro plano, ele fica.",
        categoria: Energia, impacto: Varia, nivel: Desempenho, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Plano,
        ],
    },
    Ajuste {
        id: "disco-acordado", nome: "Disco sempre acordado",
        resumo: "O Windows não desliga o disco parado.",
        detalhe: "Só faz diferença se o jogo ou os vídeos ficam num HD: acordar o disco leva alguns segundos. Em SSD não muda nada.",
        categoria: Energia, impacto: Baixo, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Energia { sub: "0012ee47-9041-4b5d-9b77-535fba8b1442", conf: "6738e2c4-e8a5-4a42-b16a-e040e769756e", ligado: 0, padrao: 1200 },
        ],
    },
    Ajuste {
        id: "turbo-cpu", nome: "CPU sobe o turbo na hora",
        resumo: "O processador busca o clock máximo com mais vontade.",
        detalhe: "Muda a forma como o Windows pede o turbo. Em alguns processadores o ganho aparece nas brigas; em outros, nada muda. Aumenta calor.",
        categoria: Energia, impacto: Varia, nivel: Desempenho, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Energia { sub: CPU, conf: "be337238-0d82-4146-a960-4f3749d470c7", ligado: 2, padrao: 1 },
        ],
    },
    Ajuste {
        id: "freio-energia", nome: "Sem freio de energia",
        resumo: "O Windows não segura programas para economizar.",
        detalhe: "Desliga o Power Throttling no PC inteiro. O jogo em primeiro plano quase nunca é freado, então o ganho é pequeno; ajuda programas de voz e gravação que ficam atrás dele.",
        categoria: Energia, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Control\\Power\\PowerThrottling", nome: "PowerThrottlingOff", ligado: V::Num(1), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "inicio-rapido", nome: "PC liga do zero",
        resumo: "Desliga a inicialização rápida.",
        detalhe: "Com ela, desligar o PC guarda parte do Windows e religa com os mesmos problemas de antes. Sem ela, o PC demora alguns segundos a mais para ligar e começa limpo.",
        categoria: Energia, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power", nome: "HiberbootEnabled", ligado: V::Num(0), padrao: V::Num(1) },
        ],
    },
    Ajuste {
        id: "reserva-cpu", nome: "Menos CPU reservada para o fundo",
        resumo: "A reserva para tarefas de fundo cai de 20% para 10%.",
        detalhe: "Vale enquanto um programa pede prioridade de multimídia, como jogo e áudio. Não há teste sério que mostre ganho grande. 10% é o mínimo que a Microsoft aceita.",
        categoria: Jogo, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile", nome: "SystemResponsiveness", ligado: V::Num(10), padrao: V::Num(20) },
        ],
    },
    Ajuste {
        id: "sugestoes", nome: "Sem apps e dicas instalados sozinhos",
        resumo: "O Windows para de baixar apps sugeridos.",
        detalhe: "Desliga a instalação silenciosa de apps, as dicas e as sugestões no menu Iniciar. Nada que você instalou some.",
        categoria: Fundo, impacto: Baixo, nivel: Essencial, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", nome: "SilentInstalledAppsEnabled", ligado: V::Num(0), padrao: V::Num(1) },
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", nome: "SoftLandingEnabled", ligado: V::Num(0), padrao: V::Num(1) },
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", nome: "SubscribedContent-338388Enabled", ligado: V::Num(0), padrao: V::Num(1) },
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager", nome: "SubscribedContent-338389Enabled", ligado: V::Num(0), padrao: V::Num(1) },
        ],
    },
    Ajuste {
        id: "segundo-plano", nome: "Apps da loja parados quando fechados",
        resumo: "Eles deixam de rodar em segundo plano.",
        detalhe: "Libera memória e CPU. E-mail, calendário e outros apps da Microsoft Store só avisam quando estão abertos. Programas comuns, como Discord e Steam, não mudam.",
        categoria: Fundo, impacto: Medio, nivel: Equilibrado, admin: true, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy", nome: "LetAppsRunInBackground", ligado: V::Num(2), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "widgets", nome: "Sem widgets",
        resumo: "O painel de notícias e clima deixa de ficar carregado.",
        detalhe: "Ele usa o Edge por baixo e ocupa memória mesmo fechado. O botão some da barra de tarefas.",
        categoria: Fundo, impacto: Medio, nivel: Equilibrado, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Dsh", nome: "AllowNewsAndInterests", ligado: V::Num(0), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "indexacao", nome: "Busca sem indexar arquivos",
        resumo: "O Windows para de catalogar o disco.",
        detalhe: "A indexação lê o disco e usa CPU quando arquivos mudam. Sem ela, a busca do menu Iniciar e do Explorer continua, só que mais lenta.",
        categoria: Fundo, impacto: Medio, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Services\\WSearch", nome: "Start", ligado: V::Num(4), padrao: V::Num(2) },
        ],
    },
    Ajuste {
        id: "relatorios", nome: "Menos relatórios para a Microsoft",
        resumo: "Desliga a coleta de uso.",
        detalhe: "Para o serviço de telemetria e deixa só os dados obrigatórios. Atualizações e antivírus seguem iguais.",
        categoria: Fundo, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Services\\DiagTrack", nome: "Start", ligado: V::Num(4), padrao: V::Num(2) },
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", nome: "AllowTelemetry", ligado: V::Num(1), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "mapas", nome: "Sem mapas offline",
        resumo: "O serviço de mapas do Windows não inicia.",
        detalhe: "Ele só serve ao app Mapas, para usar sem internet.",
        categoria: Fundo, impacto: Baixo, nivel: Desempenho, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Services\\MapsBroker", nome: "Start", ligado: V::Num(4), padrao: V::Num(2) },
        ],
    },
    Ajuste {
        id: "chrome", nome: "Chrome fechado de verdade",
        resumo: "O navegador não fica carregado depois de fechado.",
        detalhe: "Extensões e notificações do Chrome param quando você fecha a última janela. Ele passa a mostrar \"gerenciado pela organização\".",
        categoria: Fundo, impacto: Medio, nivel: Avulso, admin: true, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SOFTWARE\\Policies\\Google\\Chrome", nome: "BackgroundModeEnabled", ligado: V::Num(0), padrao: V::Nada },
        ],
    },
    Ajuste {
        id: "sysmain", nome: "Sem pré-carregar programas",
        resumo: "Desliga o SysMain, o antigo Superfetch.",
        detalhe: "Pode ajudar em HD com o disco sempre em 100%. Em SSD costuma não mudar nada e os programas podem abrir um pouco mais devagar.",
        categoria: Fundo, impacto: Varia, nivel: Avulso, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Services\\SysMain", nome: "Start", ligado: V::Num(4), padrao: V::Num(2) },
        ],
    },
    Ajuste {
        id: "impressora", nome: "Sem fila de impressão",
        resumo: "Para quem não usa impressora.",
        detalhe: "O PC deixa de imprimir, inclusive em PDF pelo Windows, até você desligar este ajuste.",
        categoria: Fundo, impacto: Baixo, nivel: Avulso, admin: true, reinicio: true, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Maquina, caminho: "SYSTEM\\CurrentControlSet\\Services\\Spooler", nome: "Start", ligado: V::Num(4), padrao: V::Num(2) },
        ],
    },
    Ajuste {
        id: "animacoes", nome: "Janelas sem animação",
        resumo: "Abrir e minimizar fica instantâneo.",
        detalhe: "Tira o movimento das janelas e da barra de tarefas. Não muda o FPS dentro do jogo, mas o Alt+Tab responde mais rápido.",
        categoria: Aparencia, impacto: Baixo, nivel: Desempenho, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Usuario, caminho: JANELAS, nome: "MinAnimate", ligado: V::Txt("0"), padrao: V::Txt("1") },
            Alvo::Reg { raiz: Usuario, caminho: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", nome: "TaskbarAnimations", ligado: V::Num(0), padrao: V::Num(1) },
        ],
    },
    Ajuste {
        id: "wifi", nome: "Wi-Fi sem economia",
        resumo: "A placa de rede sem fio não reduz a potência.",
        detalhe: "Economizar no Wi-Fi causa picos de ping. No cabo não faz diferença.",
        categoria: Rede, impacto: Medio, nivel: Equilibrado, admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Energia { sub: "19cbb8fa-5279-450e-9fac-8a3d5fedd0c1", conf: "12bbebe6-58d6-4636-95bb-3217ef867c1a", ligado: 0, padrao: 0 },
        ],
    },
];

/// O que foi medido no CS2, com o número e de onde ele veio. Só entra aqui o que tem teste
/// publicado com antes e depois; o resto a tela diz que não tem.
pub fn prova(id: &str) -> Option<&'static str> {
    Some(match id {
        "gravacao" => "Medido: gravar em segundo plano tirou 6% do FPS médio e 4% do 1% low (gravação da Steam, dois testes do Thour).",
        "modo-jogo" => "Medido: ligado rendeu 0,6% de FPS médio e 1,1% de 1% low (9Erza, Ryzen 7 7800X3D).",
        "hags" => "Medido: ligado rendeu 0,7% de FPS médio e 0,9% de 1% low (9Erza, 2026). Testes de 2023 davam o contrário.",
        "plano-alto" => "Medido: não rendeu. Equilibrado fez 895 FPS e alto desempenho, 891 (9Erza, Ryzen 7 7800X3D).",
        _ => return None,
    })
}

pub fn por_id(id: &str) -> Option<&'static Ajuste> {
    CATALOGO.iter().find(|a| a.id == id)
}

// ----------------------------------------------------------------- locais

/// Endereço resolvido de um valor, do jeito que fica gravado no histórico.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Local {
    Reg { raiz: Raiz, caminho: String, nome: String },
    Par { caminho: String, nome: String, chave: String },
    Energia { plano: String, sub: String, conf: String },
    PlanoAtivo,
}

fn ler_par(texto: &str, chave: &str) -> Option<String> {
    texto.split(';').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == chave).map(|(_, v)| v.into())
}

fn trocar_par(texto: &str, chave: &str, valor: Option<&str>) -> String {
    let mut s: String = texto
        .split(';')
        .filter(|p| !p.is_empty() && p.split('=').next() != Some(chave))
        .map(|p| format!("{p};"))
        .collect();
    if let Some(v) = valor {
        s += &format!("{chave}={v};");
    }
    s
}

impl Local {
    pub fn ler(&self) -> Valor {
        match self {
            Local::Reg { raiz, caminho, nome } => win::reg_ler(*raiz, caminho, nome),
            Local::Par { caminho, nome, chave } => win::reg_texto(Usuario, caminho, nome)
                .and_then(|t| ler_par(&t, chave))
                .map_or(Valor::Ausente, Valor::Texto),
            Local::PlanoAtivo => energia::ativo().map_or(Valor::Ausente, Valor::Texto),
            Local::Energia { plano, sub, conf } => energia::ler(plano, sub, conf).map_or(Valor::Ausente, Valor::Num),
        }
    }

    pub fn gravar(&self, v: &Valor) -> Result<(), String> {
        match self {
            Local::Reg { raiz, caminho, nome } => win::reg_gravar(*raiz, caminho, nome, v),
            Local::Par { caminho, nome, chave } => {
                let atual = win::reg_texto(Usuario, caminho, nome).unwrap_or_default();
                let novo = trocar_par(&atual, chave, match v {
                    Valor::Texto(t) => Some(t),
                    _ => None,
                });
                win::reg_gravar(Usuario, caminho, nome, &if novo.is_empty() { Valor::Ausente } else { Valor::Texto(novo) })
            }
            Local::PlanoAtivo => match v {
                Valor::Texto(id) => energia::ativar(id),
                _ => Ok(()),
            },
            Local::Energia { plano, sub, conf } => match v {
                Valor::Num(n) => energia::gravar(plano, sub, conf, *n),
                _ => Ok(()),
            },
        }
    }

    fn avisar_windows(&self) {
        if let Local::Reg { caminho, .. } = self {
            match caminho.as_str() {
                JANELAS => win::aplicar_animacao(),
                "Control Panel\\Mouse" => win::aplicar_mouse(),
                "Control Panel\\Accessibility\\StickyKeys" => win::aplicar_teclas_aderencia(),
                _ => {}
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mudanca {
    pub local: Local,
    pub antes: Valor,
    pub depois: Valor,
}

/// O que muda conforme a máquina: onde está o jogo e quais planos existem.
#[derive(Clone, Debug, Default)]
pub struct Contexto {
    pub cs2_exe: Option<String>,
    pub plano_ativo: Option<String>,
    pub planos: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    Ligado,
    Desligado,
    /// Falta algo na máquina para o ajuste existir.
    Indisponivel(&'static str),
}

impl Ajuste {
    /// (endereço, valor ligado, valor padrão do Windows)
    fn resolver(&self, c: &Contexto) -> Result<Vec<(Local, Valor, Valor)>, &'static str> {
        let mut v = vec![];
        for a in self.alvos {
            match *a {
                Alvo::Reg { raiz, caminho, nome, ligado, padrao } => {
                    v.push((Local::Reg { raiz, caminho: caminho.into(), nome: nome.into() }, ligado.valor(), padrao.valor()))
                }
                Alvo::Par { caminho, nome, chave, ligado } => {
                    let nome = if nome.is_empty() { c.cs2_exe.clone().ok_or("CS2 não encontrado")? } else { nome.into() };
                    v.push((Local::Par { caminho: caminho.into(), nome, chave: chave.into() }, Valor::Texto(ligado.into()), Valor::Ausente))
                }
                Alvo::Plano => {
                    if !c.planos.iter().any(|p| p == energia::ALTO) { return Err("Este PC não tem o plano de alto desempenho") }
                    // Plano próprio ou "Desempenho máximo" já não segura o clock: fica como está.
                    let atual = c.plano_ativo.clone().ok_or("Plano de energia não encontrado")?;
                    let bom = ![energia::EQUILIBRADO, energia::ECONOMIA].contains(&atual.as_str());
                    v.push((Local::PlanoAtivo, Valor::Texto(if bom { atual } else { energia::ALTO.into() }), Valor::Texto(energia::EQUILIBRADO.into())))
                }
                Alvo::Energia { sub, conf, ligado, padrao } => {
                    let ativo = c.plano_ativo.as_ref().ok_or("Plano de energia não encontrado")?;
                    // O ativo primeiro: é dele que sai o estado mostrado.
                    for p in std::iter::once(ativo).chain(c.planos.iter().filter(|p| *p != ativo)) {
                        v.push((
                            Local::Energia { plano: p.clone(), sub: sub.into(), conf: conf.into() },
                            Valor::Num(ligado),
                            Valor::Num(padrao),
                        ));
                    }
                }
            }
        }
        Ok(v)
    }

    pub fn estado(&self, c: &Contexto) -> Estado {
        let alvos = match self.resolver(c) {
            Ok(v) => v,
            Err(m) => return Estado::Indisponivel(m),
        };
        let bate = |(l, ligado, _): &(Local, Valor, Valor)| {
            let v = l.ler();
            v == *ligado || (self.ausente_ok && v == Valor::Ausente)
        };
        let ok = match self.alvos[0] {
            Alvo::Energia { .. } => bate(&alvos[0]),
            _ => alvos.iter().all(bate),
        };
        if ok { Estado::Ligado } else { Estado::Desligado }
    }
}

// --------------------------------------------------------------- histórico

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Registro {
    pub id: u64,
    pub ajuste: String,
    pub quando: u64,
    pub ligou: bool,
    pub desfeito: bool,
    pub mudancas: Vec<Mudanca>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Diario {
    pub registros: Vec<Registro>,
}

const ARQ_DIARIO: &str = "historico.json";

impl Diario {
    pub fn abrir() -> Self {
        win::ler_json(ARQ_DIARIO).unwrap_or_default()
    }
    pub fn salvar(&self) -> Result<(), String> {
        win::gravar_json(ARQ_DIARIO, self)
    }
    pub fn ativo(&self, ajuste: &str) -> Option<usize> {
        self.registros.iter().rposition(|r| r.ajuste == ajuste && !r.desfeito)
    }
}

fn escrever(mudancas: &[Mudanca]) -> Result<(), String> {
    for (i, m) in mudancas.iter().enumerate() {
        let r = m.local.gravar(&m.depois).and_then(|_| {
            (m.local.ler() == m.depois).then_some(()).ok_or_else(|| "o Windows não aceitou o novo valor".to_string())
        });
        if let Err(e) = r {
            for m in mudancas[..=i].iter().rev() {
                let _ = m.local.gravar(&m.antes);
            }
            return Err(e);
        }
    }
    // Um aviso por lugar basta.
    for (i, m) in mudancas.iter().enumerate() {
        if !mudancas[i + 1..].iter().any(|n| matches!((&m.local, &n.local), (Local::Reg { caminho: a, .. }, Local::Reg { caminho: b, .. }) if a == b)) { m.local.avisar_windows() }
    }
    Ok(())
}

/// Liga ou desliga. Desligar algo que o tab ligou volta ao valor original;
/// desligar algo que já estava ligado usa o padrão do Windows.
pub fn mudar(a: &Ajuste, ligar: bool, d: &mut Diario, c: &Contexto) -> Result<(), String> {
    if let (false, Some(i)) = (ligar, d.ativo(a.id))
        && d.registros[i].ligou
    {
        desfazer(d.registros[i].id, d)?;
        // Se o original já era "ligado" em parte, ainda resta usar o padrão.
        if a.estado(c) != Estado::Ligado {
            return Ok(());
        }
    }
    let mudancas: Vec<Mudanca> = a
        .resolver(c)?
        .into_iter()
        .map(|(local, on, off)| Mudanca { antes: local.ler(), depois: if ligar { on } else { off }, local })
        // Plano de energia sem essa configuração: não há o que escrever.
        .filter(|m| m.antes != m.depois && !(matches!(m.local, Local::Energia { .. }) && m.antes == Valor::Ausente))
        .collect();
    if mudancas.is_empty() {
        return Ok(());
    }
    // O histórico vai para o disco antes da mudança: se cair a luz no meio, ainda dá para voltar.
    d.registros.push(Registro {
        id: d.registros.last().map_or(1, |r| r.id + 1),
        ajuste: a.id.into(),
        quando: win::agora(),
        ligou: ligar,
        desfeito: false,
        mudancas: mudancas.clone(),
    });
    d.salvar()?;
    if let Err(e) = escrever(&mudancas) {
        d.registros.pop();
        d.salvar()?;
        return Err(e);
    }
    Ok(())
}

/// Desfaz um registro. Valores que outro programa mudou depois ficam como estão.
/// Devolve quantos foram deixados de lado.
pub fn desfazer(id: u64, d: &mut Diario) -> Result<usize, String> {
    let r = d.registros.iter_mut().find(|r| r.id == id).ok_or("registro não encontrado")?;
    if r.desfeito {
        return Ok(0);
    }
    let (nossas, alheias): (Vec<_>, Vec<_>) = r.mudancas.iter().partition(|m| m.local.ler() == m.depois);
    let volta: Vec<Mudanca> = nossas
        .iter()
        .rev()
        .map(|m| Mudanca { local: m.local.clone(), antes: m.depois.clone(), depois: m.antes.clone() })
        .collect();
    escrever(&volta)?;
    let n = alheias.iter().filter(|m| m.local.ler() != m.antes).count();
    r.desfeito = true;
    d.salvar()?;
    Ok(n)
}

// ------------------------------------------------- pedido (com ou sem admin)

#[derive(Clone, Debug, PartialEq)]
pub enum Passo {
    Mudar(String, bool),
    Desfazer(u64),
}

impl Passo {
    fn precisa_admin(&self, d: &Diario) -> bool {
        let id = match self {
            Passo::Mudar(id, _) => id.as_str(),
            Passo::Desfazer(n) => match d.registros.iter().find(|r| r.id == *n) {
                Some(r) => r.ajuste.as_str(),
                None => return false,
            },
        };
        por_id(id).is_some_and(|a| a.admin)
    }
    fn arg(&self) -> String {
        match self {
            Passo::Mudar(id, l) => format!("{id}={}", *l as u8),
            Passo::Desfazer(n) => format!("desfazer={n}"),
        }
    }
    fn de_arg(s: &str) -> Option<Passo> {
        let (a, b) = s.split_once('=')?;
        if a == "desfazer" { b.parse().ok().map(Passo::Desfazer) } else { Some(Passo::Mudar(por_id(a)?.id.into(), b == "1")) }
    }
}

fn rodar(passos: &[Passo], c: &Contexto) -> Vec<String> {
    let mut d = Diario::abrir();
    let mut erros = vec![];
    for p in passos {
        let r = match p {
            Passo::Mudar(id, l) => match por_id(id) {
                Some(a) => mudar(a, *l, &mut d, c).map_err(|e| format!("{}: {e}", a.nome)),
                None => Ok(()),
            },
            Passo::Desfazer(n) => match desfazer(*n, &mut d) {
                Ok(0) => Ok(()),
                Ok(_) => Err("parte ficou como estava, porque outro programa mudou depois".into()),
                Err(e) => Err(e),
            },
        };
        if let Err(e) = r {
            erros.push(e);
        }
    }
    erros
}

const ARQ_RESPOSTA: &str = "ajudante.json";

/// Executa os passos. Os que exigem administrador vão juntos num ajudante elevado,
/// então o Windows pergunta no máximo uma vez.
pub fn executar(passos: Vec<Passo>, c: &Contexto) -> Vec<String> {
    let d = Diario::abrir();
    let (adm, comuns): (Vec<_>, Vec<_>) = passos.into_iter().partition(|p| p.precisa_admin(&d) && !win::elevado());
    let mut erros = rodar(&comuns, c);
    if !adm.is_empty() {
        let pasta = win::pasta_dados();
        let _ = std::fs::create_dir_all(&pasta);
        let _ = std::fs::remove_file(pasta.join(ARQ_RESPOSTA));
        let args: Vec<_> = adm.iter().map(Passo::arg).collect();
        match win::rodar_elevado(&format!("--ajudante \"{}\" {}", pasta.display(), args.join(" ")), true) {
            Ok(()) => erros.extend(win::ler_json::<Vec<String>>(ARQ_RESPOSTA).unwrap_or_else(|| vec!["o ajudante não respondeu".into()])),
            Err(e) => erros.push(e),
        }
    }
    erros
}

/// Lado elevado: só aceita ids do catálogo e números de registro, nunca chaves arbitrárias.
pub fn ajudante(args: &[String], c: &Contexto) -> i32 {
    let passos: Vec<_> = args.iter().filter_map(|a| Passo::de_arg(a)).filter(|p| p.precisa_admin(&Diario::abrir())).collect();
    win::gravar_json(ARQ_RESPOSTA, &rodar(&passos, c)).is_err() as i32
}

#[cfg(test)]
mod testes {
    use super::*;

    const RAMO: &str = "Software\\tab-teste";
    static T: Ajuste = Ajuste {
        id: "teste", nome: "teste", resumo: "", detalhe: "", categoria: Jogo, impacto: Alto, nivel: Essencial,
        admin: false, reinicio: false, ausente_ok: false,
        alvos: &[
            Alvo::Reg { raiz: Usuario, caminho: RAMO, nome: "num", ligado: V::Num(0), padrao: V::Num(1) },
            Alvo::Reg { raiz: Usuario, caminho: RAMO, nome: "some", ligado: V::Txt("x"), padrao: V::Nada },
            Alvo::Par { caminho: RAMO, nome: "", chave: "Pref", ligado: "2" },
        ],
    };

    #[test]
    fn liga_desliga_e_desfaz_sem_deixar_rastro() {
        let c = Contexto { cs2_exe: Some("C:\\jogo\\cs2.exe".into()), ..Default::default() };
        let ler = |n: &str| win::reg_ler(Usuario, RAMO, n);
        win::reg_gravar(Usuario, RAMO, "num", &Valor::Num(7)).unwrap();
        win::reg_gravar(Usuario, RAMO, "C:\\jogo\\cs2.exe", &Valor::Texto("Outro=1;Pref=0;".into())).unwrap();

        let mut d = Diario::default();
        assert_eq!(T.estado(&c), Estado::Desligado);
        mudar(&T, true, &mut d, &c).unwrap();
        assert_eq!(T.estado(&c), Estado::Ligado);
        assert_eq!(ler("C:\\jogo\\cs2.exe"), Valor::Texto("Outro=1;Pref=2;".into()));
        // O histórico no disco basta para voltar, mesmo que o app feche.
        let mut d = Diario::abrir();
        assert_eq!(d.registros.len(), 1);

        // Ligar de novo não cria registro nem perde o original.
        mudar(&T, true, &mut d, &c).unwrap();
        assert_eq!(d.registros.len(), 1);

        // Desligar devolve o original (7), não o padrão (1).
        mudar(&T, false, &mut d, &c).unwrap();
        assert_eq!(ler("num"), Valor::Num(7));
        assert_eq!(ler("some"), Valor::Ausente);
        assert_eq!(ler("C:\\jogo\\cs2.exe"), Valor::Texto("Outro=1;Pref=0;".into()));

        // Se outro programa mexeu depois, o tab não passa por cima.
        mudar(&T, true, &mut d, &c).unwrap();
        win::reg_gravar(Usuario, RAMO, "num", &Valor::Num(99)).unwrap();
        let id = d.registros.last().unwrap().id;
        assert_eq!(desfazer(id, &mut d).unwrap(), 1);
        assert_eq!(ler("num"), Valor::Num(99));
        assert_eq!(ler("some"), Valor::Ausente);

        // Já estava ligado por fora: desligar usa o padrão, e dá para desfazer.
        win::reg_gravar(Usuario, RAMO, "num", &Valor::Num(0)).unwrap();
        win::reg_gravar(Usuario, RAMO, "some", &Valor::Texto("x".into())).unwrap();
        win::reg_gravar(Usuario, RAMO, "C:\\jogo\\cs2.exe", &Valor::Texto("Pref=2;".into())).unwrap();
        mudar(&T, false, &mut d, &c).unwrap();
        assert_eq!(ler("num"), Valor::Num(1));
        assert_eq!(ler("C:\\jogo\\cs2.exe"), Valor::Ausente);
        let id = d.registros.last().unwrap().id;
        assert_eq!(desfazer(id, &mut d).unwrap(), 0);
        assert_eq!(T.estado(&c), Estado::Ligado);

        // Falha no meio (HKLM sem admin) devolve o que já tinha sido escrito.
        if !win::elevado() {
            win::reg_gravar(Usuario, RAMO, "num", &Valor::Num(5)).unwrap();
            let l = |raiz, nome: &str| Local::Reg { raiz, caminho: RAMO.into(), nome: nome.into() };
            let ms = [
                Mudanca { local: l(Usuario, "num"), antes: Valor::Num(5), depois: Valor::Num(6) },
                Mudanca { local: l(Maquina, "num"), antes: Valor::Ausente, depois: Valor::Num(6) },
            ];
            assert_eq!(escrever(&ms).unwrap_err(), "precisa de administrador");
            assert_eq!(ler("num"), Valor::Num(5));
        }

        for n in ["num", "some", "C:\\jogo\\cs2.exe"] {
            win::reg_gravar(Usuario, RAMO, n, &Valor::Ausente).unwrap();
        }
        let _ = std::fs::remove_file(win::pasta_dados().join(ARQ_DIARIO));
    }

    #[test]
    fn catalogo_coerente() {
        for (i, a) in CATALOGO.iter().enumerate() {
            assert!(CATALOGO[..i].iter().all(|b| b.id != a.id), "id repetido: {}", a.id);
            let maquina = a.alvos.iter().any(|x| matches!(x, Alvo::Reg { raiz: Maquina, .. }));
            assert_eq!(maquina, a.admin, "{}: HKLM exige admin", a.id);
        }
        assert!(CATALOGO.iter().filter(|a| prova(a.id).is_some()).count() == 4, "prova aponta para um ajuste que não existe");
        assert_eq!(Passo::de_arg("usb=1"), Some(Passo::Mudar("usb".into(), true)));
        assert_eq!(Passo::de_arg("chave-inventada=1"), None);
    }
}

#[cfg(test)]
mod leitura {
    /// Só lê: mostra como cada ajuste está nesta máquina.
    #[test]
    #[ignore = "diagnóstico manual"]
    fn estado_atual() {
        use super::*;
        let j = crate::cs2::localizar().unwrap();
        let c = Contexto {
            cs2_exe: Some(j.exe.to_string_lossy().into()),
            plano_ativo: energia::ativo(),
            planos: energia::planos().into_iter().map(|p| p.id).collect(),
        };
        for a in CATALOGO {
            println!("{:18} {:?}", a.id, a.estado(&c));
            for (l, _, _) in a.resolver(&c).unwrap().iter().take(3) { println!("{:20} {:?}", "", l.ler()); }
        }
        println!("{j:#?}\n{}\nlimpa: {}", j.opcoes_steam(), crate::cs2::linha_limpa(&j.opcoes_steam()));
        let v = crate::cs2::Chaves::video(&j.arq_video().unwrap()).unwrap();
        for o in crate::cs2::OPCOES {
            let x = v.valores(o.chaves);
            println!("{:22} {:?} {:?}", o.nome, x, o.escolhas.iter().find(|e| Some(e.0) == x.as_deref()).map(|e| e.1));
        }
        for p in crate::cs2::pastas_cache(Some(&j)) { println!("{} {} MB", p.display(), crate::cs2::tamanho(&p) >> 20); }
    }
}
