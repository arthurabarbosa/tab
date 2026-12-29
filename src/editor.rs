//! Editor de mira, HUD e posição da arma: os controles do menu do CS2, com os mesmos nomes e
//! limites, sobre uma cópia da config. Só vira arquivo quando a pessoa manda salvar.

use crate::{
    cs2::{Chaves, Jogo},
    mira::Mira,
    pros,
    quadro::{CORES, Hud},
    visor::ESTILOS,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Barra,
    Chave,
    Lista,
    Paleta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Controle {
    pub id: &'static str,
    pub tipo: Tipo,
    pub nome: &'static str,
    pub dica: &'static str,
    pub v: f32,
    pub min: f32,
    pub max: f32,
    pub passo: f32,
    pub casas: usize,
    pub itens: Vec<&'static str>,
    pub cores: Vec<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edicao {
    pub mira: Mira,
    pub hud: Hud,
    /// fov, x, y, z
    pub visao: [f32; 4],
    pub esquerda: bool,
}

/// Cores prontas: as cinco do menu antigo e as mais usadas depois delas.
const PRONTAS: [[u8; 3]; 9] = [[255, 255, 255], [0, 255, 0], [0, 255, 165], [0, 255, 255], [80, 140, 255], [255, 0, 255], [255, 60, 60], [255, 150, 0], [255, 255, 0]];

fn barra(id: &'static str, nome: &'static str, v: f32, min: f32, max: f32, passo: f32) -> Controle {
    let casas = if passo >= 1.0 { 0 } else if passo >= 0.1 { 1 } else { 2 };
    Controle { id, tipo: Tipo::Barra, nome, dica: "", v, min, max: max.max(v), passo, casas, itens: vec![], cores: vec![] }
}
fn chave(id: &'static str, nome: &'static str, v: bool) -> Controle {
    Controle { tipo: Tipo::Chave, ..barra(id, nome, v as u8 as f32, 0.0, 1.0, 1.0) }
}
fn lista(id: &'static str, nome: &'static str, itens: Vec<&'static str>, atual: usize) -> Controle {
    let max = itens.len().max(1) as f32 - 1.0;
    Controle { tipo: Tipo::Lista, itens, ..barra(id, nome, atual as f32, 0.0, max, 1.0) }
}
fn paleta(id: &'static str, nome: &'static str, cores: Vec<[u8; 3]>, atual: Option<usize>) -> Controle {
    let max = cores.len() as f32 - 1.0;
    Controle { tipo: Tipo::Paleta, cores, ..barra(id, nome, atual.map_or(-1.0, |i| i as f32), -1.0, max, 1.0) }
}

impl Controle {
    fn com(self, dica: &'static str) -> Controle {
        Controle { dica, ..self }
    }
    pub fn texto(&self) -> String {
        format!("{:.*}", self.casas, self.v)
    }
}

fn rgb(h: u32) -> [u8; 3] {
    [(h >> 16) as u8, (h >> 8) as u8, h as u8]
}

/// Ordem do menu do jogo: completo, meio, sem.
const CONTORNOS: [u8; 3] = [1, 2, 0];

impl Edicao {
    /// O que está no CS2 hoje, com a mira pedida.
    pub fn do_jogo(j: Option<&Jogo>, mira: Mira) -> Edicao {
        Edicao {
            mira,
            hud: j.map(hud_atual).unwrap_or_default(),
            visao: j.and_then(pros::visao_atual).unwrap_or([68.0, 2.5, 0.0, -1.5]),
            esquerda: j.is_none_or(pros::mao_esquerda),
        }
    }

    /// 0 mira, 1 HUD, 2 arma.
    pub fn controles(&self, aba: i32) -> Vec<Controle> {
        let (m, h) = (&self.mira, &self.hud);
        match aba {
            0 => {
                let e = m.estilo;
                let bracos = matches!(e, 0 | 2 | 4 | 5 | 7);
                let mut v = vec![
                    lista("estilo", "Estilo", ESTILOS.iter().map(|x| x.1).collect(), ESTILOS.iter().position(|x| x.0 == e).unwrap_or(0))
                        .com(if matches!(e, 0 | 1 | 2 | 5 | 7) { "Nos estilos dinâmicos o jogo abre a mira quando você anda e atira. Aqui ela aparece parada." } else { "" }),
                    paleta("cor", "Cor", PRONTAS.into(), PRONTAS.iter().position(|c| *c == m.cor[..3])),
                    barra("cor-r", "Vermelho", m.cor[0] as f32, 0.0, 255.0, 1.0), barra("cor-g", "Verde", m.cor[1] as f32, 0.0, 255.0, 1.0), barra("cor-b", "Azul", m.cor[2] as f32, 0.0, 255.0, 1.0),
                    barra("cor-a", "Opacidade", m.cor[3] as f32, 0.0, 255.0, 1.0),
                ];
                if e != 6 && bracos { v.push(barra("tamanho", "Tamanho", m.comprimento as f32, 0.0, 40.0, 1.0)) }
                v.push(barra("espessura", "Espessura", m.espessura as f32, 0.0, 16.0, 1.0));
                if !matches!(e, 1 | 6) { v.push(barra("vao", "Espaçamento", m.vao as f32, if e == 2 { -10.0 } else { 0.0 }, 40.0, 1.0)) }
                if e == 9 { v.push(barra("divisao", "Tamanho do quadrante", m.divisao as f32 / 100.0, 0.0, 1.0, 0.01)) }
                if e != 6 { v.push(chave("ponto", "Ponto central", m.ponto)) }
                if bracos { v.push(chave("t", "Estilo em T", m.em_t)) }
                v.push(lista("contorno", "Contorno", vec!["Completo", "Meio", "Sem"], CONTORNOS.iter().position(|c| *c == m.contorno).unwrap_or(2)));
                if m.contorno > 0 {
                    v.push(paleta("contorno-cor", "Cor do contorno", [[0, 0, 0]].into_iter().chain(PRONTAS).collect(), [[0, 0, 0]].iter().chain(&PRONTAS).position(|c| *c == m.cor_contorno[..3])));
                    v.push(barra("contorno-a", "Opacidade do contorno", m.cor_contorno[3] as f32, 0.0, 255.0, 1.0));
                }
                if matches!(e, 0 | 1 | 7) { v.push(barra("limite", "Limite da variação dinâmica", m.limite_abertura as f32, 0.0, 255.0, 1.0)) }
                if e == 2 {
                    v.extend([
                        barra("distancia", "Distância de separação", m.distancia as f32, 0.0, 127.0, 1.0), barra("alfa-dentro", "Alfa do pedaço interior", m.alfa_dentro as f32 / 100.0, 0.0, 1.0, 0.01),
                        barra("alfa-fora", "Alfa do pedaço exterior", m.alfa_fora as f32 / 100.0, 0.3, 1.0, 0.01), barra("divisao", "Tamanho do pedaço exterior", m.divisao as f32 / 100.0, 0.0, 1.0, 0.01),
                    ]);
                }
                v.push(chave("recuo", "Seguir coice", m.recuo).com("A mira sai do centro e segue o recuo da arma enquanto você atira."));
                v
            }
            1 => vec![
                paleta("hud-cor", "Cor da interface", CORES.iter().map(|c| rgb(c.1)).collect(), Some(h.cor as usize)).com("Vida, munição, dinheiro e a borda do radar. A primeira e a última seguem o time."),
                barra("hud-escala", "Tamanho da interface", h.escala, 0.9, 1.1, 0.01),
                barra("radar-tam", "Tamanho do radar", h.radar, 0.8, 1.3, 0.01),
                barra("radar-zoom", "Zoom do radar", h.zoom, 0.25, 1.0, 0.01),
                barra("radar-fundo", "Opacidade do fundo do radar", h.fundo, 0.0, 1.0, 0.01),
                chave("radar-gira", "Rotacionar o radar", h.gira),
                chave("radar-centro", "Jogador centralizado no radar", h.centro),
                chave("radar-soma", "Combinar o mapa com o fundo", h.soma).com("Soma as cores do mapa do radar com o que está atrás dele."),
                chave("radar-desfoca", "Desfocar fundo do radar", h.desfoca),
                chave("radar-quadrado", "Forçar formato quadrado", h.quadrado).com("Mostra o mapa inteiro num radar quadrado."),
                barra("zona-x", "Bordas na horizontal", h.zona_x, 0.4, 1.0, 0.01).com("Quanto da largura da tela o HUD usa. 1 é até a borda."),
                barra("zona-y", "Bordas na vertical", h.zona_y, 0.8, 1.0, 0.01),
            ],
            _ => vec![
                lista("mao", "Mão", vec!["Esquerda", "Direita"], !self.esquerda as usize),
                barra("fov", "Campo de visão", self.visao[0], 54.0, 68.0, 0.5).com("Maior deixa a arma menor e mais longe."),
                barra("arma-x", "Para o lado", self.visao[1], -2.5, 2.5, 0.1),
                barra("arma-y", "Para a frente", self.visao[2], -2.0, 2.0, 0.1),
                barra("arma-z", "Altura", self.visao[3], -2.0, 2.0, 0.1),
            ],
        }
    }

    /// Aplica um valor, sempre dentro do que o jogo aceita. Devolve se algo mudou.
    pub fn mudar(&mut self, id: &str, v: f32) -> bool {
        if !v.is_finite() { return false }
        let antes = self.clone();
        let (m, h) = (&mut self.mira, &mut self.hud);
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        let cent = |v: f32| (v * 100.0).round().clamp(0.0, 100.0) as u8;
        let duas = |v: f32, a: f32, b: f32| ((v * 100.0).round() / 100.0).clamp(a, b);
        match id {
            "estilo" => { if let Some(e) = ESTILOS.get(v.max(0.0) as usize) { m.estilo = e.0; if e.0 != 2 { m.vao = m.vao.max(0) } } }
            "cor" => { if let Some(c) = PRONTAS.get(v.max(0.0) as usize) { m.cor[..3].copy_from_slice(c) } }
            "cor-r" => m.cor[0] = byte(v),
            "cor-g" => m.cor[1] = byte(v),
            "cor-b" => m.cor[2] = byte(v),
            "cor-a" => m.cor[3] = byte(v),
            "tamanho" => m.comprimento = byte(v),
            "espessura" => m.espessura = v.round().clamp(0.0, 32.0) as u8,
            "vao" => m.vao = v.round().clamp(if m.estilo == 2 { -10.0 } else { 0.0 }, 128.0) as i16,
            "divisao" => m.divisao = cent(v),
            "ponto" => m.ponto = v > 0.5,
            "t" => m.em_t = v > 0.5,
            "recuo" => m.recuo = v > 0.5,
            "contorno" => m.contorno = CONTORNOS[(v.max(0.0) as usize).min(2)],
            "contorno-cor" => { let i = v.max(0.0) as usize; let c = if i == 0 { [0, 0, 0] } else { PRONTAS[(i - 1).min(PRONTAS.len() - 1)] }; m.cor_contorno[..3].copy_from_slice(&c) }
            "contorno-a" => m.cor_contorno[3] = byte(v),
            "limite" => m.limite_abertura = byte(v),
            "distancia" => m.distancia = v.round().clamp(0.0, 127.0) as u8,
            "alfa-dentro" => m.alfa_dentro = cent(v),
            "alfa-fora" => m.alfa_fora = cent(v).max(30),
            "hud-cor" => h.cor = v.clamp(0.0, 12.0) as u8,
            "hud-escala" => h.escala = duas(v, 0.9, 1.1),
            "radar-tam" => h.radar = duas(v, 0.8, 1.3),
            "radar-zoom" => h.zoom = duas(v, 0.25, 1.0),
            "radar-fundo" => h.fundo = duas(v, 0.0, 1.0),
            "radar-gira" => h.gira = v > 0.5,
            "radar-centro" => h.centro = v > 0.5,
            "radar-soma" => h.soma = v > 0.5,
            "radar-desfoca" => h.desfoca = v > 0.5,
            "radar-quadrado" => h.quadrado = v > 0.5,
            "zona-x" => h.zona_x = duas(v, 0.4, 1.0),
            "zona-y" => h.zona_y = duas(v, 0.8, 1.0),
            "mao" => self.esquerda = v < 0.5,
            "fov" => self.visao[0] = duas(v, 54.0, 68.0),
            "arma-x" => self.visao[1] = duas(v, -2.5, 2.5),
            "arma-y" => self.visao[2] = duas(v, -2.0, 2.0),
            "arma-z" => self.visao[3] = duas(v, -2.0, 2.0),
            _ => {}
        }
        *self != antes
    }

    /// Só o que difere de `base`: (config do jogador, config da máquina).
    pub fn trocas(&self, base: &Edicao) -> (Vec<(&'static str, String)>, Vec<(&'static str, String)>) {
        let difere = |a: Vec<(&'static str, String)>, b: Vec<(&'static str, String)>| a.into_iter().zip(b).filter(|(x, y)| x != y).map(|x| x.0).collect();
        // A mira vai inteira: os valores dela só fazem sentido juntos.
        let mut j: Vec<(&'static str, String)> = if self.mira != base.mira { self.mira.variaveis() } else { vec![] };
        j.extend::<Vec<_>>(difere(self.da_arma(), base.da_arma()));
        (j, difere(variaveis_do_hud(&self.hud), variaveis_do_hud(&base.hud)))
    }

    fn da_arma(&self) -> Vec<(&'static str, String)> {
        let [f, x, y, z] = self.visao.map(|v| v.to_string());
        vec![("viewmodel_fov", f), ("viewmodel_offset_x", x), ("viewmodel_offset_y", y), ("viewmodel_offset_z", z), ("cl_prefer_lefthanded", self.esquerda.to_string())]
    }

    /// Para colar no console do jogo, com ele aberto.
    pub fn comandos(&self, base: &Edicao) -> String {
        let (a, b) = self.trocas(base);
        a.iter().chain(&b).map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join("; ")
    }
}

fn variaveis_do_hud(h: &Hud) -> Vec<(&'static str, String)> {
    vec![
        ("hud_scaling", h.escala.to_string()), ("cl_hud_color", h.cor.to_string()), ("cl_hud_radar_scale", h.radar.to_string()), ("cl_radar_scale", h.zoom.to_string()),
        ("cl_hud_radar_background_alpha", h.fundo.to_string()), ("cl_radar_rotate", h.gira.to_string()), ("cl_radar_always_centered", h.centro.to_string()),
        ("cl_hud_radar_map_additive", h.soma.to_string()), ("cl_hud_radar_blur_background", h.desfoca.to_string()), ("cl_radar_square_always", h.quadrado.to_string()),
        ("safezonex", h.zona_x.to_string()), ("safezoney", h.zona_y.to_string()),
    ]
}

/// O HUD como está no CS2. O que faltar no arquivo fica no padrão.
pub fn hud_atual(j: &Jogo) -> Hud {
    let Some(a) = j.arq_maquina().and_then(|p| Chaves::jogador(&p)) else { return Hud::default() };
    let n = |k: &str, p: f32, a_: f32, b: f32| a.valor(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(p).clamp(a_, b);
    let sim = |k: &str, p: bool| a.valor(k).map_or(p, |v| v == "true" || v == "1");
    let d = Hud::default();
    Hud {
        escala: n("hud_scaling", d.escala, 0.5, 1.5), cor: n("cl_hud_color", 0.0, 0.0, 12.0) as u8, radar: n("cl_hud_radar_scale", d.radar, 0.8, 1.3), zoom: n("cl_radar_scale", d.zoom, 0.25, 1.0),
        fundo: n("cl_hud_radar_background_alpha", d.fundo, 0.0, 1.0), gira: sim("cl_radar_rotate", d.gira), centro: sim("cl_radar_always_centered", d.centro),
        soma: sim("cl_hud_radar_map_additive", d.soma), desfoca: sim("cl_hud_radar_blur_background", d.desfoca), quadrado: sim("cl_radar_square_always", d.quadrado),
        zona_x: n("safezonex", 1.0, 0.2, 1.0), zona_y: n("safezoney", 1.0, 0.2, 1.0),
    }
}

/// Grava com cópia de segurança. O jogo precisa estar fechado: ao sair, ele reescreve os arquivos.
pub fn gravar(j: &Jogo, novo: &Edicao, base: &Edicao) -> Result<(), String> {
    let (jogador, maquina) = novo.trocas(base);
    // Só grava depois de conferir os dois: nada fica salvo pela metade.
    let mut prontos = vec![];
    for (p, trocas) in [(j.arq_jogador(), jogador), (j.arq_maquina(), maquina)] {
        if trocas.is_empty() { continue }
        let p = p.ok_or("Abra o CS2 uma vez nesta conta antes.")?;
        let mut c = Chaves::jogador(&p).ok_or("Não consegui ler sua config do CS2. Abra o jogo uma vez e tente de novo.")?;
        for (k, v) in &trocas {
            if c.valor(k).is_none() { return Err(format!("O CS2 ainda não gravou {k}. Mude essa opção uma vez no jogo e tente de novo.")) }
            c.trocar(k, v);
        }
        prontos.push((c, p));
    }
    prontos.iter().try_for_each(|(c, p)| c.salvar(p))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mira;

    fn nova() -> Edicao {
        Edicao::do_jogo(None, mira::ler("CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA", 1080).unwrap())
    }

    #[test]
    fn todo_controle_muda_alguma_coisa() {
        let mut vistos = vec![];
        for (e, _) in ESTILOS {
            let mut b = nova();
            b.mira.estilo = e;
            b.mira.contorno = 1;
            for aba in 0..3 {
                for c in b.controles(aba) {
                    assert!(c.min <= c.max && c.v <= c.max && (c.v >= c.min), "{c:?}");
                    let mut n = b.clone();
                    let alvo = if (c.v - c.min).abs() > (c.max - c.v).abs() { c.min.max(0.0).max(c.min) } else { c.max };
                    assert!(n.mudar(c.id, alvo), "{} não mudou com {alvo}", c.id);
                    vistos.push(c.id);
                }
            }
        }
        assert!(vistos.contains(&"divisao") && vistos.contains(&"limite") && vistos.contains(&"alfa-fora"));
        let mut n = nova();
        assert!(!n.mudar("tamanho", f32::NAN) && !n.mudar("nada", 1.0));
        n.mudar("espessura", 9999.0);
        n.mudar("vao", -50.0);
        assert_eq!((n.mira.espessura, n.mira.vao), (32, 0));
    }

    #[test]
    fn grava_so_o_que_mudou() {
        let raiz = std::env::temp_dir().join(format!("tab-editor-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("730\\local\\cfg")).unwrap();
        let j = Jogo { conta: Some(raiz.clone()), ..Default::default() };
        let linha = |(k, v): &(&str, String)| format!("\t\t\"{k}\"\t\t\"{v}\"\n");
        let base = nova();
        let corpo = |l: Vec<(&'static str, String)>| format!("\"config\"\n{{\n\t\"convars\"\n\t{{\n{}\t}}\n}}\n", l.iter().map(linha).collect::<String>());
        let jog = corpo(base.mira.variaveis().into_iter().chain(base.da_arma()).chain([("sensitivity", "1.5".into())]).collect());
        // O CS2 põe um sufixo em algumas chaves: "hud_scaling$3".
        let maq = corpo(variaveis_do_hud(&base.hud)).replace("\"hud_scaling\"", "\"hud_scaling$3\"");
        std::fs::write(j.arq_jogador().unwrap(), &jog).unwrap();
        std::fs::write(j.arq_maquina().unwrap(), &maq).unwrap();
        assert_eq!(hud_atual(&j), base.hud);

        let mut n = base.clone();
        n.mudar("hud-escala", 1.05);
        n.mudar("arma-x", -1.0);
        assert_eq!(n.comandos(&base), "viewmodel_offset_x -1; hud_scaling 1.05");
        gravar(&j, &n, &base).unwrap();
        assert_eq!(std::fs::read_to_string(j.arq_jogador().unwrap()).unwrap(), jog.replace("\"viewmodel_offset_x\"\t\t\"2.5\"", "\"viewmodel_offset_x\"\t\t\"-1\""));
        assert_eq!(hud_atual(&j).escala, 1.05);
        assert!(std::fs::read_to_string(j.arq_maquina().unwrap()).unwrap().contains("\"hud_scaling$3\"\t\t\"1.05\""));
        let mut m = n.clone();
        m.mudar("tamanho", 9.0);
        gravar(&j, &m, &n).unwrap();
        assert_eq!(pros::mira_atual(&j).unwrap().comprimento, 9);
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// Numa cópia dos arquivos da conta: confere os nomes das variáveis e que nada mais muda.
    #[test]
    #[ignore = "precisa do CS2 instalado"]
    fn copia_dos_arquivos_de_verdade() {
        let real = crate::cs2::localizar().unwrap();
        let raiz = std::env::temp_dir().join(format!("tab-editor-real-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("730\\local\\cfg")).unwrap();
        let j = Jogo { conta: Some(raiz.clone()), ..Default::default() };
        let pares = [(real.arq_jogador().unwrap(), j.arq_jogador().unwrap()), (real.arq_maquina().unwrap(), j.arq_maquina().unwrap())];
        pares.iter().for_each(|(a, b)| { std::fs::copy(a, b).unwrap(); });
        let base = Edicao::do_jogo(Some(&j), pros::mira_atual(&j).unwrap());
        println!("{base:#?}");
        let mut n = base.clone();
        for aba in 0..3 { for c in base.controles(aba) { n.mudar(c.id, if c.v == c.max { c.min.max(0.0) } else { c.max }); } }
        gravar(&j, &n, &base).unwrap();
        let lido = Edicao::do_jogo(Some(&j), pros::mira_atual(&j).unwrap());
        assert_eq!((lido.hud, lido.visao, lido.esquerda, lido.mira.codigo()), (n.hud, n.visao, n.esquerda, n.mira.codigo()));
        // Voltar ao que era devolve os arquivos iguais, byte a byte.
        gravar(&j, &base, &lido).unwrap();
        pares.iter().for_each(|(a, b)| {
            let (a, b) = (std::fs::read_to_string(a).unwrap(), std::fs::read_to_string(b).unwrap());
            let muda: Vec<_> = a.lines().zip(b.lines()).filter(|x| x.0 != x.1).collect();
            assert!(a.lines().count() == b.lines().count() && muda.is_empty(), "{muda:?}");
        });
        let _ = std::fs::remove_dir_all(raiz);
    }
}
