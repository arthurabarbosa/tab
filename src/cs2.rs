//! Tudo que diz respeito ao CS2 em disco: onde está, vídeo, inicialização, cfg e cache.
//! O tab só lê e escreve arquivos de configuração. Nunca toca no processo do jogo.

use crate::win::{self, Raiz};
use std::path::{Path, PathBuf};

pub const EXE: &str = "cs2.exe";

// --------------------------------------------------------------------- vdf

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Texto(String),
    Bloco(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Leitor tolerante do formato da Valve: aspas, chaves e comentários `//`.
    pub fn ler(s: &str) -> Vdf {
        fn token<'a>(s: &mut &'a str) -> Option<(String, bool)> {
            loop {
                *s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
                match s.strip_prefix("//") {
                    Some(r) => *s = r.split_once('\n').map_or("", |x| x.1),
                    None => break,
                }
            }
            let c = s.chars().next()?;
            if c == '{' || c == '}' {
                *s = &s[1..];
                return Some((c.into(), false));
            }
            if c == '"' {
                let (mut t, mut esc) = (String::new(), false);
                for (i, c) in s.char_indices().skip(1) {
                    match (esc, c) {
                        (true, 'n') => t.push('\n'),
                        (true, 't') => t.push('\t'),
                        (true, c) => t.push(c),
                        (_, '\\') => { esc = true; continue }
                        (_, '"') => { *s = &s[i + 1..]; return Some((t, true)) }
                        (_, c) => t.push(c),
                    }
                    esc = false;
                }
                *s = "";
                return Some((t, true));
            }
            let fim = s.find(|c: char| c.is_whitespace() || "{}\"".contains(c)).unwrap_or(s.len());
            let t = s[..fim].to_string();
            *s = &s[fim..];
            Some((t, true))
        }
        fn bloco(s: &mut &str) -> Vdf {
            let mut v = vec![];
            while let Some((k, texto)) = token(s) {
                if !texto {
                    if k == "}" { break } else { continue }
                }
                match token(s) {
                    Some((t, true)) => v.push((k, Vdf::Texto(t))),
                    Some((t, false)) if t == "{" => v.push((k, bloco(s))),
                    _ => break,
                }
            }
            Vdf::Bloco(v)
        }
        let mut s = s;
        bloco(&mut s)
    }

    pub fn filhos(&self) -> &[(String, Vdf)] {
        match self { Vdf::Bloco(v) => v, _ => &[] }
    }

    pub fn em(&self, caminho: &[&str]) -> Option<&Vdf> {
        caminho.iter().try_fold(self, |v, c| v.filhos().iter().find(|(k, _)| k.eq_ignore_ascii_case(c)).map(|x| &x.1))
    }

    pub fn texto(&self, caminho: &[&str]) -> Option<&str> {
        match self.em(caminho)? { Vdf::Texto(t) => Some(t), _ => None }
    }
}

fn ler_vdf(p: impl AsRef<Path>) -> Option<Vdf> {
    Some(Vdf::ler(&String::from_utf8_lossy(&std::fs::read(p).ok()?)))
}

// --------------------------------------------------------------- instalação

#[derive(Clone, Debug, Default)]
pub struct Jogo {
    pub steam: PathBuf,
    /// ...\Counter-Strike Global Offensive
    pub pasta: PathBuf,
    pub exe: PathBuf,
    /// Pasta `cfg` do jogo, onde entram tab.cfg e a integração de estado.
    pub cfg: PathBuf,
    /// Pasta da conta em `userdata`, quando alguém já abriu o CS2 aqui.
    pub conta: Option<PathBuf>,
}

pub fn localizar() -> Option<Jogo> {
    let steam = win::reg_texto(Raiz::Usuario, "Software\\Valve\\Steam", "SteamPath")
        .or_else(|| win::reg_texto(Raiz::Maquina, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"))?;
    let steam = PathBuf::from(steam.replace('/', "\\"));
    let bib = ler_vdf(steam.join("steamapps\\libraryfolders.vdf"))?;
    let pasta = bib.em(&["libraryfolders"])?.filhos().iter().find_map(|(_, b)| {
        let raiz = PathBuf::from(b.texto(&["path"])?).join("steamapps");
        let m = ler_vdf(raiz.join("appmanifest_730.acf"))?;
        let p = raiz.join("common").join(m.texto(&["AppState", "installdir"])?);
        p.join("game\\bin\\win64\\cs2.exe").is_file().then_some(p)
    })?;
    let conta = conta_em_uso(&steam.join("userdata"), win::reg_num(Raiz::Usuario, "Software\\Valve\\Steam\\ActiveProcess", "ActiveUser").unwrap_or(0));
    Some(Jogo { exe: pasta.join("game\\bin\\win64\\cs2.exe"), cfg: pasta.join("game\\csgo\\cfg"), steam, pasta, conta })
}

/// A conta aberta na Steam, se já jogou CS2 aqui; senão, a que mexeu na config por último.
fn conta_em_uso(userdata: &std::path::Path, ativa: u32) -> Option<PathBuf> {
    let config = |c: &std::path::Path| c.join("730\\local\\cfg\\cs2_user_convars_0_slot0.vcfg");
    let aberta = userdata.join(ativa.to_string());
    if ativa != 0 && config(&aberta).is_file() { return Some(aberta) }
    let quando = |c: PathBuf| {
        let l = [config(&c), c.join("730\\local\\cfg\\cs2_video.txt")];
        Some((l.iter().filter_map(|p| p.metadata().ok()?.modified().ok()).max()?, c))
    };
    std::fs::read_dir(userdata).ok()?.flatten().filter_map(|e| quando(e.path())).max().map(|x| x.1)
}

impl Jogo {
    /// Alguém pode ter trocado de conta na Steam com o tab aberto. Diz se mudou.
    pub fn rever_conta(&mut self) -> bool {
        let nova = conta_em_uso(&self.steam.join("userdata"), win::reg_num(Raiz::Usuario, "Software\\Valve\\Steam\\ActiveProcess", "ActiveUser").unwrap_or(0));
        let mudou = nova.is_some() && nova != self.conta;
        if mudou { self.conta = nova }
        mudou
    }

    pub fn arq_video(&self) -> Option<PathBuf> {
        Some(self.conta.as_ref()?.join("730\\local\\cfg\\cs2_video.txt"))
    }

    /// Mira, sensibilidade e posição da arma da conta que jogou por último.
    pub fn arq_jogador(&self) -> Option<PathBuf> {
        Some(self.conta.as_ref()?.join("730\\local\\cfg\\cs2_user_convars_0_slot0.vcfg"))
    }

    /// HUD, radar e o que mais o CS2 guarda por máquina.
    pub fn arq_maquina(&self) -> Option<PathBuf> {
        Some(self.conta.as_ref()?.join("730\\local\\cfg\\cs2_machine_convars.vcfg"))
    }

    /// Opções de inicialização salvas na Steam. Só leitura: a Steam sobrescreve esse arquivo.
    pub fn opcoes_steam(&self) -> String {
        self.conta
            .as_ref()
            .and_then(|c| ler_vdf(c.join("config\\localconfig.vdf")))
            .and_then(|v| Some(v.texto(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", "730", "LaunchOptions"])?.to_string()))
            .unwrap_or_default()
    }

    /// A Steam está gravando as partidas o tempo todo?
    pub fn steam_grava(&self) -> bool {
        self.conta.as_ref().and_then(|c| std::fs::read(c.join("config\\localconfig.vdf")).ok()).is_some_and(|b| grava_no_fundo(&String::from_utf8_lossy(&b)))
    }

    pub fn iniciar(&self, args: &str) -> Result<(), String> {
        let steam = self.steam.join("steam.exe");
        // Com o tab como administrador, abrir a Steam direto passaria essa permissão para ela
        // e para o jogo. O Explorer abre com a permissão normal.
        if win::elevado() && win::pid_de("steam.exe").is_none() {
            win::comando("explorer.exe").arg(&steam).spawn().map_err(|e| format!("não consegui abrir a Steam: {e}"))?;
            let entrou = || win::reg_num(Raiz::Usuario, "Software\\Valve\\Steam\\ActiveProcess", "ActiveUser").is_some_and(|u| u != 0);
            let limite = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !(win::pid_de("steam.exe").is_some() && entrou()) {
                if std::time::Instant::now() > limite {
                    return Err("a Steam não terminou de abrir. Entre na sua conta e tente de novo".into());
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        let mut c = win::comando(&steam.to_string_lossy());
        c.args(["-applaunch", "730"]).args(args.split_whitespace());
        c.spawn().map(|_| ()).map_err(|e| format!("não consegui abrir a Steam: {e}"))
    }
}

// ------------------------------------------------------------------- vídeo

pub struct Opcao {
    /// Uma escolha pode ocupar várias chaves; os valores vêm separados por vírgula.
    pub chaves: &'static [&'static str],
    pub nome: &'static str,
    pub dica: &'static str,
    /// Peso no FPS: 0 nenhum, 3 muito.
    pub custo: u8,
    pub escolhas: &'static [(&'static str, &'static str)],
}

pub static OPCOES: &[Opcao] = &[
    Opcao { chaves: &["defaultres", "defaultresheight", "aspectratiomode"], nome: "Resolução", custo: 3,
        dica: "O que mais pesa na placa de vídeo. No teste, 1920×1080 rendeu 18% menos que 1280×960. Se o limite é a CPU, baixar daqui não adianta.",
        escolhas: &[("1920,1080,1", "1920×1080"), ("1600,900,1", "1600×900"), ("1280,720,1", "1280×720"), ("1680,1050,2", "1680×1050"), ("1440,1080,0", "1440×1080"), ("1280,960,0", "1280×960"), ("1024,768,0", "1024×768")] },
    Opcao { chaves: &["msaa_samples", "r_csgo_cmaa_enable"], nome: "Suavização", custo: 3,
        dica: "2× ou 4× já deixa inimigos distantes legíveis.",
        escolhas: &[("0,0", "Nenhuma"), ("0,1", "CMAA2"), ("2,0", "MSAA 2×"), ("4,0", "MSAA 4×"), ("8,0", "MSAA 8×")] },
    Opcao { chaves: &["videocfg_shadow_quality"], nome: "Sombras", custo: 3,
        dica: "Pesa bastante. No baixo ainda dá para ver a sombra de quem vem.",
        escolhas: &[("0", "Baixa"), ("1", "Média"), ("2", "Alta"), ("3", "Muito alta")] },
    Opcao { chaves: &["videocfg_dynamic_shadows"], nome: "Sombras dinâmicas", custo: 1,
        dica: "\"Todas\" mostra sombras de jogadores também em luz artificial. É informação de jogo.",
        escolhas: &[("0", "Só do sol"), ("1", "Todas")] },
    Opcao { chaves: &["shaderquality"], nome: "Shaders", custo: 1,
        dica: "Alto só deixa o mapa mais bonito.",
        escolhas: &[("0", "Baixo"), ("1", "Alto")] },
    Opcao { chaves: &["videocfg_ao_detail"], nome: "Oclusão de ambiente", custo: 1,
        dica: "Escurece cantos. Custa pouco, mas não ajuda a jogar.",
        escolhas: &[("0", "Desligada"), ("2", "Média"), ("3", "Alta")] },
    Opcao { chaves: &["videocfg_particle_detail"], nome: "Partículas", custo: 3,
        dica: "Aparece em fumaça e fogo. No teste, Alto e Muito alto também derrubaram as piores quedas em 8%.",
        escolhas: &[("0", "Baixo"), ("1", "Médio"), ("2", "Alto"), ("3", "Muito alto")] },
    Opcao { chaves: &["videocfg_hdr_detail"], nome: "HDR", custo: 1,
        dica: "Desempenho usa menos memória de vídeo por quadro.",
        escolhas: &[("3", "Desempenho"), ("-1", "Qualidade")] },
    Opcao { chaves: &["videocfg_texture_detail"], nome: "Texturas", custo: 2,
        dica: "Baixo não atrapalha a jogar e rende um pouco mais.",
        escolhas: &[("0", "Baixo"), ("1", "Médio"), ("2", "Alto")] },
    Opcao { chaves: &["r_texturefilteringquality"], nome: "Filtro de textura", custo: 1,
        dica: "Evite o Trilinear: no teste ele derrubou o 1% low em 6%. Os anisotrópicos custam quase nada.",
        escolhas: &[("0", "Bilinear"), ("1", "Trilinear"), ("2", "Aniso 2×"), ("3", "Aniso 4×"), ("4", "Aniso 8×"), ("5", "Aniso 16×")] },
    Opcao { chaves: &["r_low_latency"], nome: "Baixa latência", custo: 2,
        dica: "Anti-Lag 2 ou Reflex. Troca um pouco de FPS por um clique que responde antes. Com a placa folgada, quase não ajuda.",
        escolhas: &[("0", "Desligada"), ("1", "Ligada")] },
    Opcao { chaves: &["videocfg_fsr_detail"], nome: "FSR", custo: 0,
        dica: "Aumenta o FPS, mas borra quem está longe. Prefira desligado se a placa aguenta.",
        escolhas: &[("0", "Desligado"), ("1", "Ultra qualidade"), ("2", "Qualidade"), ("3", "Equilibrado"), ("4", "Desempenho")] },
    Opcao { chaves: &["mat_vsync"], nome: "V-Sync", custo: 0,
        dica: "Prende o jogo ao monitor e atrasa o mouse. Desligado para jogar.",
        escolhas: &[("0", "Desligado"), ("1", "Ligado")] },
];

/// Quanto cada escolha tirou do FPS médio, em %, contra tudo no mínimo. É a média de três
/// voltas no mapa de teste do CS2, num Ryzen 7 7800X3D com RX 9070 XT (abril de 2026):
/// https://github.com/9Erza/CS2-Optimization-Guide. Em outro PC o número muda; a ordem, pouco.
const MEDIDOS: &[(&str, &[(&str, f32)])] = &[
    ("msaa_samples", &[("0,1", 1.1), ("2,0", 3.9), ("4,0", 5.6), ("8,0", 11.6)]),
    ("videocfg_shadow_quality", &[("1", 1.9), ("2", 4.8), ("3", 10.2)]),
    ("videocfg_dynamic_shadows", &[("1", 0.6)]),
    ("shaderquality", &[("1", 1.5)]),
    ("videocfg_ao_detail", &[("2", 0.9), ("3", 0.8)]),
    ("videocfg_particle_detail", &[("1", 3.9), ("2", 4.0), ("3", 9.6)]),
    ("videocfg_hdr_detail", &[("-1", 1.2)]),
    ("videocfg_texture_detail", &[("1", 3.0), ("2", 5.5)]),
    ("r_texturefilteringquality", &[("1", 2.7), ("2", 0.4), ("3", 1.5), ("4", 0.8), ("5", 0.9)]),
    ("r_low_latency", &[("1", 3.9)]),
];

impl Opcao {
    /// "−3,9%", ou vazio quando ninguém mediu.
    pub fn medido(&self, escolha: &str) -> String {
        MEDIDOS.iter().find(|m| m.0 == self.chaves[0]).and_then(|m| m.1.iter().find(|e| e.0 == escolha)).map_or(String::new(), |e| format!("−{:.1}%", e.1).replace('.', ","))
    }
}

pub struct Predefinicao {
    pub nome: &'static str,
    pub resumo: &'static str,
    pub valores: &'static [(&'static str, &'static str)],
}

/// "Mínimo", "Equilibrado" e "Bonito" são os valores que o próprio jogo usa nos níveis
/// 0, 1 e 2 (cfg/video_defaults_*.txt), sem o FSR. "Competitivo" é escolha do tab.
pub static PREDEFINICOES: &[Predefinicao] = &[
    Predefinicao { nome: "Mínimo", resumo: "Tudo no baixo. Para PC no limite.", valores: &[
        ("shaderquality", "0"), ("r_texturefilteringquality", "0"), ("msaa_samples", "0"), ("r_csgo_cmaa_enable", "0"),
        ("videocfg_shadow_quality", "0"), ("videocfg_dynamic_shadows", "0"), ("videocfg_texture_detail", "0"),
        ("videocfg_particle_detail", "0"), ("videocfg_ao_detail", "0"), ("videocfg_parallax_detail", "0"),
        ("videocfg_hdr_detail", "3"), ("videocfg_fsr_detail", "0"), ("mat_vsync", "0")] },
    Predefinicao { nome: "Competitivo", resumo: "Corta o enfeite, mantém sombra de jogador e contorno nítido.", valores: &[
        ("shaderquality", "0"), ("r_texturefilteringquality", "3"), ("msaa_samples", "4"), ("r_csgo_cmaa_enable", "0"),
        ("videocfg_shadow_quality", "0"), ("videocfg_dynamic_shadows", "1"), ("videocfg_texture_detail", "0"),
        ("videocfg_particle_detail", "0"), ("videocfg_ao_detail", "0"), ("videocfg_parallax_detail", "0"),
        ("videocfg_hdr_detail", "3"), ("videocfg_fsr_detail", "0"), ("mat_vsync", "0")] },
    Predefinicao { nome: "Equilibrado", resumo: "O nível médio do próprio jogo.", valores: &[
        ("shaderquality", "0"), ("r_texturefilteringquality", "1"), ("msaa_samples", "2"), ("r_csgo_cmaa_enable", "0"),
        ("videocfg_shadow_quality", "1"), ("videocfg_dynamic_shadows", "1"), ("videocfg_texture_detail", "1"),
        ("videocfg_particle_detail", "1"), ("videocfg_ao_detail", "0"), ("videocfg_parallax_detail", "0"),
        ("videocfg_hdr_detail", "3"), ("videocfg_fsr_detail", "0"), ("mat_vsync", "0")] },
    Predefinicao { nome: "Bonito", resumo: "O nível alto do próprio jogo.", valores: &[
        ("shaderquality", "1"), ("r_texturefilteringquality", "3"), ("msaa_samples", "4"), ("r_csgo_cmaa_enable", "0"),
        ("videocfg_shadow_quality", "2"), ("videocfg_dynamic_shadows", "1"), ("videocfg_texture_detail", "2"),
        ("videocfg_particle_detail", "2"), ("videocfg_ao_detail", "2"), ("videocfg_parallax_detail", "1"),
        ("videocfg_hdr_detail", "-1"), ("videocfg_fsr_detail", "0"), ("mat_vsync", "0")] },
];

/// Arquivo de config da Valve editado no lugar: troca valores e preserva todo o resto.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chaves {
    bruto: String,
    /// `setting.` no arquivo de vídeo, nada no do jogador.
    prefixo: &'static str,
}

impl Chaves {
    pub fn video(p: &Path) -> Option<Chaves> {
        let bruto = std::fs::read_to_string(p).ok()?;
        bruto.contains("\"setting.").then_some(Chaves { bruto, prefixo: "setting." })
    }

    pub fn jogador(p: &Path) -> Option<Chaves> {
        let bruto = std::fs::read_to_string(p).ok()?;
        bruto.contains("\"convars\"").then_some(Chaves { bruto, prefixo: "" })
    }

    /// Posição do valor de uma chave no texto.
    fn faixa(&self, chave: &str) -> Option<std::ops::Range<usize>> {
        let k = format!("\"{}{chave}\"", self.prefixo);
        let depois = match self.bruto.find(&k) {
            Some(i) => i + k.len(),
            // Algumas chaves levam a versão no nome: "hud_scaling$3".
            None => {
                let k = format!("\"{}{chave}$", self.prefixo);
                let i = self.bruto.find(&k)? + k.len();
                let n = self.bruto[i..].find('"')?;
                self.bruto[i..i + n].bytes().all(|b| b.is_ascii_digit()).then_some(i + n + 1)?
            }
        };
        let ini = depois + self.bruto[depois..].find('"')? + 1;
        // O valor tem que estar na mesma linha da chave.
        if self.bruto[depois..ini].contains('\n') {
            return None;
        }
        Some(ini..ini + self.bruto[ini..].find('"')?)
    }

    pub fn valor(&self, chave: &str) -> Option<&str> {
        Some(&self.bruto[self.faixa(chave)?])
    }

    pub fn valores(&self, chaves: &[&str]) -> Option<String> {
        Some(chaves.iter().map(|c| self.valor(c)).collect::<Option<Vec<_>>>()?.join(","))
    }

    /// Troca só o que já existe no arquivo: o tab não inventa chave que o jogo não escreveu.
    pub fn trocar(&mut self, chave: &str, valor: &str) {
        if let Some(f) = self.faixa(chave) {
            self.bruto.replace_range(f, valor);
        }
    }

    pub fn aplicar(&mut self, p: &Predefinicao) {
        for (k, v) in p.valores {
            self.trocar(k, v);
        }
    }

    pub fn bate(&self, p: &Predefinicao) -> bool {
        p.valores.iter().all(|(k, v)| self.valor(k).is_none_or(|x| x == *v))
    }

    /// Guarda o arquivo atual em `backups` e grava o novo.
    pub fn salvar(&self, p: &Path) -> Result<(), String> {
        let dir = win::pasta_dados().join("backups");
        let nome = p.file_stem().map_or("config".into(), |n| n.to_string_lossy().into_owned());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::copy(p, dir.join(format!("{nome}-{}.txt", win::agora()))).map_err(|e| format!("não consegui fazer a cópia de segurança: {e}"))?;
        let mut antigos: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?
            .flatten().map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{nome}-"))))
            .collect();
        antigos.sort();
        for a in antigos.iter().rev().skip(10) {
            let _ = std::fs::remove_file(a);
        }
        win::gravar_atomico(p, self.bruto.as_bytes())
    }
}

// ----------------------------------------------------------- inicialização

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Veredito {
    Util,
    Neutro,
    Evite,
}

/// 1 é "gravar em segundo plano"; 0 é desligada e 2, gravar só quando a pessoa manda.
fn grava_no_fundo(t: &str) -> bool {
    t.find("\"BackgroundRecordMode\"").and_then(|i| t[i + 22..].split('"').nth(1)) == Some("1")
}

/// O que se sabe de cada opção que circula por aí.
pub static CONHECIDAS: &[(&str, Veredito, &str)] = &[
    ("-console", Veredito::Util, "Abre com o console pronto."),
    ("-condebug", Veredito::Util, "O CS2 grava o console, e o tab lê o FPS depois do jogo."),
    ("-con_logfile", Veredito::Util, "O CS2 grava o console, e o tab lê o FPS depois do jogo."),
    ("-novid", Veredito::Neutro, "Pula a abertura. Não muda o FPS."),
    ("-nojoy", Veredito::Neutro, "Ignora controles. Não muda o FPS."),
    ("-fullscreen", Veredito::Neutro, "Repete o que já está nas opções de vídeo."),
    ("-freq", Veredito::Neutro, "Só tem efeito em tela cheia exclusiva."),
    ("-refresh", Veredito::Neutro, "Só tem efeito em tela cheia exclusiva."),
    ("-forcenovsync", Veredito::Neutro, "Redundante com o V-Sync desligado no jogo."),
    ("-high", Veredito::Neutro, "Prioridade alta. Num teste rendeu 0,2%, dentro da variação."),
    ("-language", Veredito::Neutro, "Idioma do jogo."),
    ("+fps_max", Veredito::Util, "Limite de FPS."),
    ("+exec", Veredito::Util, "Carrega um arquivo cfg."),
    ("-threads", Veredito::Evite, "O jogo já escolhe o número de threads. Fixar pode causar engasgos."),
    ("-mainthreadpriority", Veredito::Evite, "Não é documentada pela Valve e, num teste, tirou FPS em vez de dar."),
    ("-tickrate", Veredito::Evite, "Herança do CS:GO. Sem efeito no CS2."),
    ("+mat_queue_mode", Veredito::Evite, "Herança do CS:GO. Sem efeito no CS2."),
    ("-d3d9ex", Veredito::Evite, "O CS2 não usa DirectX 9."),
    ("-softparticlesdefaultoff", Veredito::Evite, "Herança do CS:GO. Sem efeito no CS2."),
    ("+cl_forcepreload", Veredito::Evite, "Herança do CS:GO. Sem efeito no CS2."),
    ("+cl_interp", Veredito::Evite, "O CS2 controla a interpolação sozinho."),
    ("-vulkan", Veredito::Evite, "No Windows costuma render menos que o DirectX 11."),
    ("-allow_third_party_software", Veredito::Evite, "Enfraquece o modo confiável do jogo."),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Analise {
    pub texto: String,
    pub veredito: Veredito,
    pub nota: &'static str,
}

/// Separa a linha em opções (cada uma com seus argumentos) e diz o que cada uma faz.
pub fn analisar(linha: &str) -> Vec<Analise> {
    let mut v: Vec<Analise> = vec![];
    for t in linha.split_whitespace() {
        let nova = t == "%command%" || t.starts_with(['-', '+']) && t[1..].starts_with(|c: char| c.is_ascii_alphabetic());
        match v.last_mut() {
            Some(u) if !nova => { u.texto.push(' '); u.texto += t }
            _ => {
                let (veredito, nota) = CONHECIDAS.iter().find(|c| c.0.eq_ignore_ascii_case(t))
                    .map_or((Veredito::Neutro, "Não conheço esta opção."), |c| (c.1, c.2));
                v.push(Analise { texto: t.into(), veredito, nota });
            }
        }
    }
    v
}

/// A mesma linha sem o que é melhor evitar.
pub fn linha_limpa(linha: &str) -> String {
    analisar(linha).into_iter().filter(|a| a.veredito != Veredito::Evite).map(|a| a.texto).collect::<Vec<_>>().join(" ")
}

// --------------------------------------------------------------- arquivos cfg

pub const TAB_CFG: &str = "tab.cfg";
/// Versões antigas do tab criavam este arquivo. Se ainda existir, é apagado.
pub const GSI_ANTIGO: &str = "gamestate_integration_tab.cfg";

/// Texto do tab.cfg. `extras` são linhas livres de quem usa.
pub fn montar_cfg(fps_max: &str, telemetria: bool, extras: &str) -> String {
    let mut s = String::from("// Gerado pelo tab. Edite pelo aplicativo: este arquivo é reescrito.\n");
    if let Ok(n) = fps_max.trim().parse::<u32>() {
        s += &format!("fps_max \"{n}\"\n");
    }
    if telemetria {
        // 1 = mostrar só quando está ruim
        s += "cl_hud_telemetry_frametime_show \"1\"\ncl_hud_telemetry_ping_show \"1\"\ncl_hud_telemetry_net_misdelivery_show \"1\"\n";
    }
    for l in extras.lines().map(str::trim).filter(|l| !l.is_empty()) {
        s += l;
        s.push('\n');
    }
    s
}

// ------------------------------------------------------------------- cache

/// Pastas de cache de shader que o driver e a Steam recriam sozinhos.
pub fn pastas_cache(j: Option<&Jogo>) -> Vec<PathBuf> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
    let mut v: Vec<PathBuf> = ["AMD\\DxCache", "AMD\\DxcCache", "NVIDIA\\DXCache", "D3DSCache"].iter().map(|p| local.join(p)).collect();
    // ...\steamapps\common\<jogo> -> ...\steamapps\shadercache\730
    if let Some(p) = j.and_then(|j| j.pasta.parent()?.parent().map(|p| p.join("shadercache\\730"))) {
        v.push(p);
    }
    v.retain(|p| p.is_dir());
    v
}

pub fn tamanho(p: &Path) -> u64 {
    std::fs::read_dir(p).map_or(0, |d| {
        d.flatten().map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => tamanho(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0, // atalhos e junções ficam de fora
        }).sum()
    })
}

/// Apaga arquivos dentro da pasta; os que estão em uso ficam. Devolve quanto liberou.
pub fn esvaziar(p: &Path) -> u64 {
    std::fs::read_dir(p).map_or(0, |d| {
        d.flatten().map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => esvaziar(&e.path()),
            Ok(t) if t.is_file() => {
                let n = e.metadata().map_or(0, |m| m.len());
                if std::fs::remove_file(e.path()).is_ok() { n } else { 0 }
            }
            _ => 0,
        }).sum()
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    const VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"17\"\r\n\t\"setting.defaultres\"\t\t\"1440\"\r\n\t\"setting.defaultresheight\"\t\t\"1080\"\r\n\t\"setting.msaa_samples\"\t\t\"2\"\r\n\t\"setting.r_csgo_cmaa_enable\"\t\t\"0\"\r\n\t\"setting.aspectratiomode\"\t\t\"0\"\r\n}\r\n";

    #[test]
    fn video_troca_so_o_valor() {
        let mut v = Chaves { bruto: VIDEO.into(), prefixo: "setting." };
        assert_eq!(v.valores(OPCOES[0].chaves).as_deref(), Some("1440,1080,0"));
        // "defaultres" não pode casar com "defaultresheight"
        v.trocar("defaultres", "1920");
        v.trocar("nao_existe", "1");
        assert_eq!(v.bruto, VIDEO.replace("1440", "1920"));
        assert!(!v.bate(&PREDEFINICOES[0]));
        v.aplicar(&PREDEFINICOES[0]);
        assert!(v.bate(&PREDEFINICOES[0]));
    }

    #[test]
    fn custos_medidos_apontam_para_escolhas_que_existem() {
        for (chave, custos) in MEDIDOS {
            let o = OPCOES.iter().find(|o| o.chaves[0] == *chave).unwrap();
            assert!(custos.iter().all(|c| c.1 > 0.0 && o.escolhas.iter().any(|e| e.0 == c.0)), "{chave}");
        }
        let o = OPCOES.iter().find(|o| o.nome == "Suavização").unwrap();
        assert_eq!((o.medido("2,0").as_str(), o.medido("0,0").as_str()), ("−3,9%", ""));
    }

    #[test]
    fn gravacao_da_steam() {
        let t = |n: &str| format!("\"GameRecording\"\n{{\n\t\t\"BackgroundRecordMode\"\t\t\"{n}\"\n}}");
        assert!(grava_no_fundo(&t("1")) && !grava_no_fundo(&t("0")) && !grava_no_fundo(&t("2")) && !grava_no_fundo(""));
    }

    #[test]
    fn predefinicoes_usam_escolhas_validas() {
        for p in PREDEFINICOES {
            for o in OPCOES {
                let vs: Vec<_> = o.chaves.iter().filter_map(|c| p.valores.iter().find(|v| v.0 == *c)).map(|v| v.1).collect();
                if !vs.is_empty() {
                    assert!(o.escolhas.iter().any(|e| e.0 == vs.join(",")), "{}: {}", p.nome, o.nome);
                }
            }
        }
    }

    #[test]
    fn vdf_aninhado() {
        let v = Vdf::ler("// c\n\"a\"\n{\n \"b\" { \"C\" \"x \\\"y\\\" \\\\z\" }\n \"d\" \"1\"\n}\n");
        assert_eq!(v.texto(&["a", "b", "c"]), Some("x \"y\" \\z"));
        assert_eq!(v.texto(&["a", "d"]), Some("1"));
        assert_eq!(Vdf::ler("\"a\" { \"b\""), Vdf::Bloco(vec![("a".into(), Vdf::Bloco(vec![]))]));
    }

    #[test]
    fn analise_agrupa_argumentos() {
        let l = "-threads 7 -mainthreadpriority 2 -nojoy +cl_interp -1 -console";
        let a = analisar(l);
        assert_eq!(a.iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(), ["-threads 7", "-mainthreadpriority 2", "-nojoy", "+cl_interp -1", "-console"]);
        assert_eq!(linha_limpa(l), "-nojoy -console");
    }

    #[test]
    fn conta_aberta_na_steam_vem_primeiro() {
        let raiz = std::env::temp_dir().join(format!("tab-userdata-{}", std::process::id()));
        for c in ["111", "222"] {
            std::fs::create_dir_all(raiz.join(c).join("730\\local\\cfg")).unwrap();
            std::fs::write(raiz.join(c).join("730\\local\\cfg\\cs2_user_convars_0_slot0.vcfg"), "x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        assert_eq!(conta_em_uso(&raiz, 111), Some(raiz.join("111")));
        // Steam fechada, ou conta que nunca jogou aqui: vale a mais recente.
        assert_eq!((conta_em_uso(&raiz, 0), conta_em_uso(&raiz, 999)), (Some(raiz.join("222")), Some(raiz.join("222"))));
        let _ = std::fs::remove_dir_all(raiz);
    }
}
