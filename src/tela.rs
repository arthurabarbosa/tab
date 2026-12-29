//! Liga a interface ao motor. Tudo aqui roda no fio da tela; o que demora vai para outro
//! fio e volta por `invoke_from_event_loop`.

use crate::{
    analise, anticheat,
    ajustes::{self, Categoria, Contexto, Diario, Estado as EstadoAjuste, Impacto, Passo},
    config::Config,
    contas::{self, CONTAS},
    cs2::{self, Jogo, Chaves, Veredito},
    demo, energia, faceit, medidor, partida, perfis::{self, PERFIS}, quadro, sala, treino, visor,
    mira::{self, Mira},
    medidor::Medicao,
    motor::{Evento, Ordem, Situacao},
    placar::{self, Lado, gb},
    pros::{self, Minha, PROS},
    sistema::{Maquina, Uso},
    turbo,

    win, *,
};
use slint::{Model, ModelRc, SharedString, VecModel};

mod previa;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex, mpsc::Sender},
};

thread_local! {
    static ESTADO: RefCell<Option<Rc<RefCell<Estado>>>> = const { RefCell::new(None) };
}

pub struct Estado {
    pub ui: slint::Weak<App>,
    pub cfg: Arc<Mutex<Config>>,
    pub ordens: Sender<Ordem>,
    pub jogo: Option<Jogo>,
    pub maquina: Maquina,
    pub medicoes: Vec<Medicao>,
    contexto: Contexto,
    /// Só o que difere do estado real.
    querer: BTreeMap<String, bool>,
    video: Option<Chaves>,
    video_salvo: Option<Chaves>,
    lista_ajustes: Rc<VecModel<ItemAjuste>>,
    lista_video: Rc<VecModel<ItemOpcao>>,
    pub perfil: Option<faceit::Perfil>,
    escopo: i32,
    filtro: analise::Filtro,
    comparar: i32,
    /// Jogador procurado na barra de busca. Fica só na memória.
    rival: Option<faceit::Perfil>,
    /// Pontos do gráfico e da média móvel, de 0 a 1. Fora do estado porque a tela lê ao desenhar.
    linha: Rc<RefCell<[Vec<f32>; 2]>>,
    medida: usize,
    /// Partida aberta na tela, pelo código dela
    aberta: Option<String>,
    /// Lista de ajustes: 0 a 2 mostra só os daquele perfil, 3 mostra todos
    ver: i32,
    /// O mesmo gráfico de rating da FACEIT, sem filtro, para o Início
    linha_inicio: Rc<RefCell<[Vec<f32>; 2]>>,
    /// Pontas do raio-x da partida, de 0 a 1
    raio: Rc<RefCell<Vec<f32>>>,
    /// Quem já apareceu numa partida aberta: dados e foto pronta para a tela
    pessoas: BTreeMap<String, (sala::Pessoa, Option<[slint::Image; 2]>)>,
    /// Jogadores já pedidos nesta sessão, para não insistir no que falhou
    pedidos: std::collections::BTreeSet<String>,
    /// Foto de cada profissional de `CONTAS`, no tamanho do card
    fotos_pros: Vec<Option<slint::Image>>,
    /// Partidas com a demo a caminho
    demos: Arc<Mutex<Vec<String>>>,
    /// Tamanho pedido para cada capa e para a mira do Início
    tam_capas: [(usize, usize); 3],
    visor: previa::Visor,
}

fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// O modelo que já está na tela, com as linhas novas; só vira outro se o tamanho mudou.
/// Assim quem estava desenhado continua lá e anima do valor antigo para o novo.
fn trocar<T: Clone + PartialEq + 'static>(atual: ModelRc<T>, v: Vec<T>) -> ModelRc<T> {
    match atual.as_any().downcast_ref::<VecModel<T>>() {
        Some(m) if m.row_count() == v.len() => sincronizar(m, v),
        _ => return modelo(v),
    }
    atual
}

/// Atualiza só as linhas que mudaram, para a lista não perder posição nem detalhe aberto.
fn sincronizar<T: Clone + PartialEq + 'static>(m: &VecModel<T>, v: Vec<T>) {
    if m.row_count() != v.len() {
        m.set_vec(v);
        return;
    }
    for (i, x) in v.into_iter().enumerate() {
        if m.row_data(i).as_ref() != Some(&x) {
            m.set_row_data(i, x);
        }
    }
}

pub fn quando(t: u64) -> String {
    let (a, m, d, h, min) = win::data_local(t);
    let hoje = win::data_local(win::agora());
    if (a, m, d) == (hoje.0, hoje.1, hoje.2) { format!("hoje, {h:02}:{min:02}") } else if a == hoje.0 { format!("{d:02}/{m:02}, {h:02}:{min:02}") } else { format!("{d:02}/{m:02}/{a}") }
}

fn duracao(s: u64) -> String {
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn plural(n: usize, um: &str, muitos: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { muitos })
}

/// Lista de linhas com o parecer de cada opção de inicialização.
fn linhas(texto: &str) -> ModelRc<ItemLinha> {
    modelo(cs2::analisar(texto).into_iter().map(|a| ItemLinha {
        texto: a.texto.into(),
        veredito: match a.veredito { Veredito::Util => 0, Veredito::Neutro => 1, Veredito::Evite => 2 },
        nota: a.nota.into(),
    }).collect())
}

/// Retrato da máquina guardado junto de cada medição.
pub fn retrato(jogo: Option<Jogo>) -> crate::motor::Retrato {
    Arc::new(move || {
        let c = contexto(jogo.as_ref());
        let ligados = ajustes::CATALOGO.iter().filter(|a| a.estado(&c) == EstadoAjuste::Ligado).map(|a| a.id.to_string()).collect();
        let v = jogo.as_ref().and_then(|j| Chaves::video(&j.arq_video()?));
        (ligados, v.map_or(String::new(), |v| descrever_video(&v)))
    })
}

/// "Resolução=1440×1080;Suavização=MSAA 2×;..."
fn descrever_video(v: &Chaves) -> String {
    cs2::OPCOES.iter().filter_map(|o| {
        let x = v.valores(o.chaves)?;
        let nome = o.escolhas.iter().find(|e| e.0 == x).map_or(x.clone(), |e| e.1.to_string());
        Some(format!("{}={nome}", o.nome))
    }).collect::<Vec<_>>().join(";")
}

fn contexto(jogo: Option<&Jogo>) -> Contexto {
    Contexto {
        cs2_exe: jogo.map(|j| j.exe.to_string_lossy().into()),
        plano_ativo: energia::ativo(),
        planos: energia::planos().into_iter().map(|p| p.id).collect(),
    }
}

impl Estado {
    fn ui(&self) -> App {
        self.ui.upgrade().expect("a janela vive tanto quanto o estado")
    }

    fn mudar_cfg(&self, f: impl FnOnce(&mut Config)) {
        let mut c = self.cfg.lock().unwrap();
        f(&mut c);
        if let Err(e) = c.salvar() {
            drop(c);
            self.recado(&format!("Não consegui salvar as preferências: {e}"), true);
        }
    }

    pub fn recado(&self, t: &str, ruim: bool) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        p.set_recado(t.into());
        p.set_recado_ruim(ruim);
    }

    // ------------------------------------------------------------ mostrar

    pub fn mostrar_tudo(&mut self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let c = self.cfg.lock().unwrap().clone();
        ui.global::<Tema>().set_nome(c.tema);
        ui.global::<Tema>().set_compacto(c.compacto);
        ui.global::<Tema>().set_movimento(c.movimento as i32);
        ui.global::<Tema>().set_nomes(c.lateral);
        p.set_versao(env!("CARGO_PKG_VERSION").into());
        p.set_tem_cs2(self.jogo.is_some());
        p.set_ajustes(self.lista_ajustes.clone().into());
        p.set_video(self.lista_video.clone().into());
        p.set_economia(c.economia);
        p.set_medir(c.medir);
        p.set_esconder(c.esconder);
        p.set_bandeja(c.bandeja);
        p.set_internet(c.internet);
        p.set_inicio(win::inicia_com_windows());
        p.set_usar_cfg(c.usar_cfg);
        p.set_telemetria(c.telemetria);
        p.set_fps_max(c.fps_max.as_str().into());
        p.set_cfg_extra(c.cfg_extra.as_str().into());
        p.set_args(c.args.as_str().into());
        p.set_args_linhas(linhas(&c.args));

        let m = &self.maquina;
        let hz = m.tela.hz;
        p.set_fps_sugestoes(modelo([0, hz * 2, 400].iter().map(|n| n.to_string().into()).collect()));
        let ram = match m.pentes.first() {
            Some(x) if m.pentes.iter().all(|y| y == x) => format!("{} · {} × {} GB · {} MT/s", gb(m.ram_total), m.pentes.len(), x.mb / 1024, x.atual),
            _ => gb(m.ram_total),
        };
        p.set_maquina(modelo([
            m.cpu.clone(), m.gpu.clone(), ram,
            format!("{}×{} a {hz} Hz", m.tela.largura, m.tela.altura),
            m.windows.clone(),
        ].into_iter().filter(|s| !s.is_empty()).map(SharedString::from).collect()));

        p.set_predefs(modelo(cs2::PREDEFINICOES.iter().map(|x| x.nome.into()).collect()));
        self.ler_video();
        self.mostrar_steam();
        self.reler();
        self.mostrar_inicio();
        p.set_meu_dpi(c.dpi.map_or(String::new(), |d| d.to_string()).into());
        p.set_fc_nick_pedido(c.nick.as_str().into());
        self.mostrar_pros();
        if faceit::chave().is_some() {
            self.perfil = self.perfil.take().or_else(faceit::guardado);
            self.mostrar_faceit();
            self.mostrar_foto();
        }
    }

    /// Só para as capturas: as fotos guardadas em TAB_FOTOS, com selos variados.
    #[cfg(feature = "captura")]
    pub fn pessoas_de_exemplo(&mut self, ids: Vec<String>) {
        let mut fotos: Vec<_> = std::env::var("TAB_FOTOS").ok().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten().filter_map(|a| std::fs::read(a.path()).ok()).collect();
        if fotos.is_empty() { fotos.push(include_bytes!("../ui/tab.png").to_vec()) }
        let tam = self.lados_das_fotos();
        for (i, id) in ids.into_iter().enumerate().filter(|x| x.0 % 5 != 3) {
            let j = format!(r#"{{"player_id":"x","verified":{},"memberships":["{}"]}}"#, i % 3 == 0, ["premium", "plus", "free"][i % 3]);
            let b = &fotos[i % fotos.len()];
            self.pessoas.insert(id, (sala::ler_pessoa(j.as_bytes()).unwrap(), Some(tam.map(|l| foto_pronta(&sala::redonda(b, l).unwrap(), l)))));
        }
    }

    // --------------------------------------------------------------- pros

    fn mostrar_pros(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let c = self.cfg.lock().unwrap();
        let minha = Minha::abrir();
        let em_uso = minha.as_ref().map_or("", |m| m.em_uso.as_str());
        p.set_pros(trocar(p.get_pros(), PROS.iter().map(|x| {
            let v = x.video();
            let escolha = |chaves: &[&str]| {
                let q = chaves.iter().map(|c| v.iter().find(|k| k.0 == *c).map(|k| k.1.as_str())).collect::<Option<Vec<_>>>()?.join(",");
                let o = cs2::OPCOES.iter().find(|o| o.chaves == chaves)?;
                Some(format!("{}: {}", o.nome, o.escolhas.iter().find(|e| e.0 == q)?.1.to_lowercase().replace("msaa", "MSAA").replace("cmaa", "CMAA")))
            };
            let video = [&["msaa_samples", "r_csgo_cmaa_enable"][..], &["videocfg_shadow_quality"], &["videocfg_texture_detail"], &["shaderquality"], &["videocfg_particle_detail"], &["videocfg_ao_detail"]];
            ItemPro {
                nome: x.nome.into(), time: x.time.into(), revisado: x.revisado.into(), pagina: x.pagina.into(),
                dpi: x.dpi.to_string().into(), edpi: format!("{:.0}", x.edpi()).into(), sens: virgula(x.sens).into(), zoom: x.zoom.replace('.', ",").into(),
                tela: format!("{}×{}", x.largura, x.altura).into(), formato: match x.formato() { "4:3" => "4:3 esticado", "5:4" => "5:4 esticado", "16:10" => "16:10", _ => "16:9" }.into(),
                fps: if x.fps_max == 0 { "sem limite".into() } else { x.fps_max.to_string() }.into(),
                video: video.iter().filter_map(|c| escolha(c)).collect::<Vec<_>>().join(", ").into(),
                visao: format!("{} · {} {} {}", x.visao[0], x.visao[1], x.visao[2], x.visao[3]).replace('.', ",").replace('-', "−").into(),
                em_uso: x.nome == em_uso,
                ..item_mira(&x.mira())
            }
        }).collect()));
        let minha_sens = self.jogo.as_ref().and_then(pros::sens_atual);
        let edpi = minha_sens.zip(c.dpi).map(|(s, d)| s * d as f32);
        let tela = self.video_salvo.as_ref().and_then(|v| Some(format!("{}×{}", v.valor("defaultres")?, v.valor("defaultresheight")?))).unwrap_or_default();
        p.set_minha_mira(ItemPro { dpi: c.dpi.map_or("—".into(), |d| d.to_string()).into(), sens: minha_sens.map_or("—".into(), virgula).into(), edpi: edpi.map_or("—".into(), |x| format!("{x:.0}")).into(), tela: tela.into(), ..self.jogo.as_ref().and_then(pros::mira_atual).map(|m| item_mira(&m)).unwrap_or_default() });
        // A lista: busca por nome ou time e, se pedido, primeiro quem tem o eDPI mais perto do seu.
        let busca = p.get_pros_busca().to_lowercase();
        let mut ordem: Vec<usize> = (0..PROS.len()).filter(|i| busca.trim().is_empty() || format!("{} {}", PROS[*i].nome, PROS[*i].time).to_lowercase().contains(busca.trim())).collect();
        if let (1, Some(eu)) = (p.get_pros_modo(), edpi) { ordem.sort_by(|a, b| (PROS[*a].edpi() - eu).abs().total_cmp(&(PROS[*b].edpi() - eu).abs())) }
        p.set_pros_lista(trocar(p.get_pros_lista(), ordem.into_iter().map(|i| i as i32).collect()));
        p.set_pro_em_uso(em_uso.into());
        p.set_minha_data(minha.map_or(String::new(), |m| quando(m.quando)).into());
        let q = c.partes;
        p.set_pro_mira(q.mira);
        p.set_pro_sens(q.sens);
        p.set_pro_visao(q.visao);
        p.set_pro_video(q.video);
        p.set_pro_tela(q.resolucao);
        let i = (p.get_pro().max(0) as usize).min(PROS.len() - 1);
        p.set_sens_convertida(c.dpi.map_or(String::new(), |d| virgula(pros::sens_para(&PROS[i], d))).into());
    }

    /// Depois de mexer nos arquivos do jogo, relê tudo que depende deles.
    fn depois_da_troca(&mut self, r: Result<(), String>, ok: &str) {
        match r {
            Ok(()) => {
                self.ler_video();
                self.mostrar_pros();
                self.mostrar_placar();
                self.recado(ok, false);
            }
            Err(e) => self.recado(&e, true),
        }
    }

    // ------------------------------------------------------------- faceit

    pub fn mostrar_faceit(&mut self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let Some(f) = &self.perfil else {
            p.set_fc_elo("".into());
            p.set_fc_estado(0);
            return;
        };
        p.set_fc_estado(2);
        p.set_fc_nick(f.nick.as_str().into());
        p.set_fc_nivel(f.nivel.to_string().into());
        p.set_fc_elo(f.elo.to_string().into());
        let prox = faceit::proximo_nivel(f.elo);
        p.set_fc_falta(prox.map_or("Nível máximo".into(), |(n, e)| format!("Faltam {} para o nível {n}", e - f.elo)).into());
        p.set_fc_parte(faceit::parte_do_nivel(f.elo));
        p.set_fc_lido(format!("Atualizado {}", quando(f.lido)).into());
        p.set_fc_inicial(f.nick.chars().next().map_or(String::new(), |c| c.to_uppercase().collect()).into());
        p.set_fc_total(plural(f.partidas.len(), "partida", "partidas").into());
        let modelo_rating = self.cfg.lock().unwrap().rating.min(1);
        analise::usar_modelo(modelo_rating);
        p.set_fc_modelos(trocar(p.get_fc_modelos(), analise::MODELOS.iter().map(|m| (*m).into()).collect()));
        p.set_fc_modelo(modelo_rating as i32);
        p.set_fc_modelo_dica(DICAS_RATING[modelo_rating as usize].into());
        let foco = self.cfg.lock().unwrap().foco.clone();

        // Recorte: as listas saem do que a pessoa jogou de verdade.
        let tudo = &f.partidas;
        let unicos = |g: &dyn Fn(&faceit::Partida) -> String| {
            let mut v: Vec<String> = tudo.iter().map(g).filter(|x| !x.is_empty()).collect();
            v.sort();
            v.dedup();
            v
        };
        let (modos, mapas) = (unicos(&|x| x.modo.clone()), unicos(&|x| x.mapa.clone()));
        let lista = |todos: &str, v: &[String], nome: &dyn Fn(&str) -> String| modelo(std::iter::once(todos.into()).chain(v.iter().map(|x| nome(x).into())).collect::<Vec<SharedString>>());
        let onde = |v: &[String], x: &str| v.iter().position(|y| y == x).map_or(0, |i| i as i32 + 1);
        p.set_fc_modos(lista("Todos os modos", &modos, &|x| x.into()));
        p.set_fc_modo(onde(&modos, &self.filtro.modo));
        p.set_fc_nomes_mapas(lista("Todos os mapas", &mapas, &faceit::capitular));
        p.set_fc_mapa(onde(&mapas, &self.filtro.mapa));
        p.set_fc_tempos(modelo(analise::TEMPOS.iter().map(|t| (*t).into()).collect()));
        p.set_fc_tempo(self.filtro.tempo as i32);

        let itens = |v: Vec<analise::Ponto>| modelo(v.into_iter().map(|x| ItemPonto {
            treinando: foco.as_ref().is_some_and(|f| f.id == x.id),
            id: x.id.into(), titulo: x.titulo.into(), prova: x.prova.into(), dica: x.dica.into(), meta: x.meta.into(), certeza: x.certeza.nome().into(),
        }).collect());
        p.set_fc_primeiro(itens(analise::melhorar(&tudo[..tudo.len().min(10)], tudo).into_iter().take(1).collect()));

        let recorte = analise::filtrar(tudo, &self.filtro, win::agora());
        let l = &recorte;
        p.set_fc_vazio(l.is_empty());
        p.set_fc_quantas(l.len().to_string().into());
        let dez = l.len().min(10);
        let casas = |x: f32, c: usize| format!("{x:.c$}");
        let (g, ult) = (analise::resumir(l), analise::resumir(&l[..dez]));
        p.set_fc_sub(format!("Nível {} · ELO {} · {}", f.nivel, f.elo, plural(l.len(), "partida", "partidas")).into());
        p.set_fc_rating(casas(g.rating, 2).into());
        p.set_fc_rating_parte((g.rating / 2.0).clamp(0.0, 1.0));
        p.set_fc_faixa(analise::faixa(g.rating).into());
        p.set_fc_rating_dez(format!("{:.2} nas últimas {dez}", ult.rating).into());
        p.set_fc_vitorias(format!("{:.0}%", g.vitorias).into());
        let titulo = |j: &faceit::Partida| format!("{} {}:{}, {}", faceit::capitular(&j.mapa), j.placar.0, j.placar.1, quando(j.fim));
        p.set_fc_forma(modelo(l[..dez].iter().rev().map(|j| ItemForma { venceu: j.venceu, titulo: titulo(j).into(), id: j.id.as_str().into() }).collect()));
        let cards = |contas| -> Vec<ItemMetrica> { analise::metricas(l, contas).into_iter().map(|(nome, m)| match m {
            None => ItemMetrica { nome: nome.into(), valor: "—".into(), dez_x: -1.0, media_x: -1.0, alvo: -1, ..Default::default() },
            Some(m) => ItemMetrica {
                nome: nome.into(), valor: casas(m.valor, m.casas).into(), sufixo: m.sufixo.into(),
                ult: m.dez.map_or(String::new(), |d| format!("{}{}", casas(d, m.casas), m.sufixo)).into(),
                sobe: m.dez.is_some_and(|d| d >= m.valor), boa: m.dez.is_some_and(|d| (d >= m.valor) != m.inverso),
                barras: modelo(m.barras), alvo: m.alvo as i32, media_x: m.media_x, dez_x: m.dez_x.unwrap_or(-1.0),
            },
        }).collect() };
        p.set_fc_cards(trocar(p.get_fc_cards(), cards(&analise::GERAL)));
        p.set_fc_aim(trocar(p.get_fc_aim(), cards(&analise::AIM)));

        // Linha por partida, da mais antiga para a mais nova
        let c = [2, 2, 0, 0, 2, 1][self.medida];
        let suf = if self.medida == 3 { "%" } else { "" };
        let serie: Vec<_> = l.iter().rev().filter_map(|j| Some((j, analise::medida(j, self.medida)?))).collect();
        let movel: Vec<f32> = (0..serie.len()).map(|i| { let v = &serie[i.saturating_sub(9)..=i]; v.iter().map(|x| x.1).sum::<f32>() / v.len() as f32 }).collect();
        let ini = serie.len().saturating_sub(40);
        let (serie, movel) = (&serie[ini..], &movel[ini..]);
        let (min, max) = serie.iter().fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
        let (min, max) = if serie.is_empty() { (0.0, 1.0) } else { let folga = ((max - min) * 0.12).max(0.01); ((min - folga).max(0.0), max + folga) };
        let y = |v: f32| (v - min) / (max - min);
        p.set_fc_medidas(modelo(analise::MEDIDAS.iter().map(|m| (*m).into()).collect()));
        p.set_fc_medida(self.medida as i32);
        // No rating a referência é 1.00; no resto, a média da própria pessoa.
        let media = if serie.is_empty() { 0.0 } else { serie.iter().map(|x| x.1).sum::<f32>() / serie.len() as f32 };
        let base = if self.medida == 0 { 1.0 } else { media };
        p.set_fc_ref_y(if serie.is_empty() { -1.0 } else { y(base) });
        p.set_fc_ref(if self.medida == 0 { ["1.00, igual à sala", "1.00, média de um pro"][modelo_rating as usize].to_string() } else { format!("{}{suf}, sua média", casas(media, c)) }.into());
        *self.linha.borrow_mut() = [serie.iter().map(|x| y(x.1)).collect(), movel.iter().map(|x| y(*x)).collect()];
        p.set_fc_barras(trocar(p.get_fc_barras(), serie.iter().map(|(j, v)| ItemBarra { altura: y(*v), venceu: j.venceu, id: j.id.as_str().into(), titulo: titulo(j).into(), valor: format!("{}{suf}", casas(*v, c)).into() }).collect()));
        p.set_fc_versao(p.get_fc_versao().wrapping_add(1));

        p.set_fc_pontos(itens(analise::melhorar(if self.escopo == 0 { &l[..dez] } else { l }, l)));
        p.set_fc_escopo(self.escopo);
        p.set_fc_fortes(modelo(analise::fortes(l).into_iter().map(|(t, x)| ItemLeitura { boa: true, titulo: t.into(), texto: x.into() }).collect()));

        p.set_fc_pesam(modelo(analise::pesam(l).into_iter().map(|(t, x)| ItemLeitura { boa: true, titulo: t.into(), texto: x.into() }).collect()));
        p.set_fc_foco(foco.map_or_else(Default::default, |f| {
            // O treino conta todas as partidas, não só as do filtro.
            let a = treino::andamento(&f, tudo);
            let desde = plural(a.n, "partida desde que começou", "partidas desde que começou");
            ItemFoco {
                nota: if a.chegou { format!("Meta batida em {}. Escolha o próximo.", plural(a.n, "partida", "partidas")) } else if a.n == 0 { format!("Começa a contar na próxima partida. {}", f.dica) } else { format!("{desde}. {}", f.meta) }.into(),
                titulo: f.titulo.into(), antes: a.antes.into(), agora: a.agora.into(), alvo: a.alvo.into(), parte: a.parte, melhorou: a.melhorou, chegou: a.chegou,
            }
        }));

        // Comparar
        let par = |nome: &str, eu: f32, outro: f32, c: usize, suf: &str, inverso: bool| {
            let topo = eu.max(outro).max(0.001);
            let (a, b) = (casas(eu, c), casas(outro, c));
            let igual = a == b;
            ItemContra { nome: nome.into(), igual, ruim: !igual && (eu < outro) != inverso, eu: (a + suf).into(), sala: (b + suf).into(), parte_eu: eu / topo, parte_sala: outro / topo }
        };
        let lado_a_lado = |a: &[faceit::Partida], b: &[faceit::Partida]| {
            let (ra, rb) = (analise::resumir(a), analise::resumir(b));
            let mut v = if a.is_empty() || b.is_empty() { vec![] } else { vec![par("Rating", ra.rating, rb.rating, 2, "", false)] };
            v.extend(analise::metricas(a, &analise::GERAL).into_iter().zip(analise::metricas(b, &analise::GERAL)).filter_map(|(x, y)| { let (x, y) = (x.1?, y.1?); Some(par(x.nome, x.valor, y.valor, x.casas, x.sufixo, x.inverso)) }));
            v
        };
        p.set_fc_comparar_modo(self.comparar);
        p.set_fc_rival(self.rival.as_ref().map_or(String::new(), |r| r.nick.clone()).into());
        let com: Vec<_> = l.iter().filter_map(|x| x.detalhe.as_ref()).collect();
        let (linhas, nota) = match (self.comparar, &self.rival) {
            (0, _) => (
                analise::contra_a_sala(l).into_iter().map(|c| par(&c.nome.replace(" por round", " / round").replace("Primeiros abates a cada 10 rounds", "1º abate / 10 rounds"), c.eu, c.sala, c.casas, c.sufixo, c.inverso)).collect(),
                if com.is_empty() { String::new() } else { format!("Top 3 da sala em {} de {}", com.iter().filter(|d| d.posicao <= 3).count(), com.len()) },
            ),
            (1, _) => {
                let (v, d): (Vec<_>, Vec<_>) = l.iter().cloned().partition(|x| x.venceu);
                (lado_a_lado(&v, &d), format!("{} e {}", plural(v.len(), "vitória", "vitórias"), plural(d.len(), "derrota", "derrotas")))
            }
            (_, Some(r)) => {
                let dele = analise::filtrar(&r.partidas, &self.filtro, win::agora());
                (lado_a_lado(l, &dele), format!("{} partidas suas, {} de {} · ELO {}", l.len(), dele.len(), r.nick, r.elo))
            }
            _ => (vec![], String::new()),
        };
        p.set_fc_comparar(trocar(p.get_fc_comparar(), linhas));
        p.set_fc_comparar_nota(nota.into());

        let rec = analise::recordes(l);
        let em = |i: Option<usize>, nome: &str, valor: &dyn Fn(&faceit::Partida) -> String| i.map(|i| { let j = &l[i]; ItemRecorde { nome: nome.into(), valor: valor(j).into(), sub: format!("{}, {}", faceit::capitular(&j.mapa), quando(j.fim)).into(), id: j.id.as_str().into() } });
        let mut rs: Vec<ItemRecorde> = [
            em(rec.melhor, "Melhor rating", &|j| casas(analise::rating(j), 2)), em(rec.mais_mortes, "Mais abates", &|j| casas(j.mata, 0)), em(rec.mais_dano, "Melhor ADR", &|j| casas(j.adr.unwrap_or(0.0), 0)),
        ].into_iter().flatten().collect();
        rs.push(ItemRecorde { nome: "Vitórias seguidas".into(), valor: rec.sequencia.to_string().into(), sub: match rec.agora { a if a > 0 => format!("Agora: {}", plural(a as usize, "vitória", "vitórias")), a => format!("Agora: {}", plural(-a as usize, "derrota", "derrotas")) }.into(), id: "".into() });
        rs.push(ItemRecorde { nome: "Ace, 4K e 3K".into(), valor: format!("{:.0} · {:.0} · {:.0}", rec.aces, rec.quadras, rec.triplas).into(), sub: "Rounds".into(), id: "".into() });
        p.set_fc_recordes(modelo(rs));

        let rc = analise::recortar(l);
        let total = (l.iter().filter(|x| x.venceu).count() as f32, l.len() as f32);
        let item = |nome: &str, r: &analise::Resumo, ruim: bool, nota: &str| ItemStat {
            nome: nome.into(), n: r.n.to_string().into(), vitorias: format!("{:.0}%", r.vitorias).into(), parte: r.vitorias / 100.0,
            kd: casas(r.kd, 2).into(), adr: r.adr.map_or("—".into(), |x| casas(x, 0)).into(), rating: casas(r.rating, 2).into(), ruim, nota: nota.into(),
        };
        // Vermelho só quando a diferença para o resto dificilmente é sorte.
        let stats = |v: &[(String, analise::Resumo)]| modelo(v.iter().map(|(n, r)| {
            let aqui = ((r.vitorias / 100.0 * r.n as f32).round(), r.n as f32);
            item(n, r, analise::pior_taxa(aqui, (total.0 - aqui.0, total.1 - aqui.1)) >= 0.9, "")
        }).collect());
        p.set_fc_mapas(modelo(analise::mapas(l).iter().map(|m| {
            let nota = match m.veto { analise::Veto::Jogue => "Jogue", analise::Veto::Vete => "Vete", analise::Veto::Pouco => "Poucos dados", analise::Veto::Nada => "" };
            item(&faceit::capitular(&m.mapa), &m.r, m.veto == analise::Veto::Vete, nota)
        }).collect()));
        p.set_fc_mapas_leitura(analise::leitura_dos_mapas(l).into());
        p.set_fc_ordem(stats(&rc.ordem));
        p.set_fc_depois(stats(&rc.depois));
        p.set_fc_horas(stats(&rc.horas));
        p.set_fc_semana(stats(&rc.semana));
        p.set_fc_placar(stats(&rc.placar));
        p.set_fc_jogos(modelo(l.iter().take(100).map(|j| { let r = analise::rating(j); ItemJogo {
            mapa: faceit::capitular(&j.mapa).into(), sigla: sigla(&j.mapa).into(), placar: format!("{}:{}", j.placar.0, j.placar.1).into(), venceu: j.venceu,
            tom: if r >= 1.1 { 1 } else if r < 0.9 { -1 } else { 0 },
            rating: casas(r, 2).into(), kd: casas(j.mata / j.morre.max(1.0), 2).into(), numeros: format!("{:.0}-{:.0}", j.mata, j.morre).into(),
            adr: j.adr.map_or("—".into(), |x| format!("{x:.0}")).into(), hs: format!("{:.0}%", j.hs).into(), quando: quando(j.fim).into(),
            posicao: j.detalhe.as_ref().map_or("—".into(), |d| format!("{}º", d.posicao)).into(),
            fps: faceit::fps_de(j, &self.medicoes).map_or("—".into(), |m| format!("{:.0}", m.p1)).into(), id: j.id.as_str().into(),
        } }).collect()));
        self.mostrar_partida();
        self.mostrar_inicio();
    }

    /// A partida aberta: resumo, comparação com o normal da pessoa e a tabela dos dois times.
    fn mostrar_partida(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let abriu = !p.get_fc_aberta();
        let achou = self.perfil.as_ref().zip(self.aberta.as_ref()).and_then(|(f, id)| Some((f, f.partidas.iter().find(|x| x.id == *id)?)));
        p.set_fc_aberta(achou.is_some());
        let Some((f, j)) = achou else { return };
        let l = analise::filtrar(&f.partidas, &self.filtro, win::agora());
        let i = l.iter().position(|x| x.id == j.id);
        let leitura = partida::ler(j, &f.partidas);
        let d = j.detalhe.as_ref();
        let n = |k: &str| d.and_then(|d| d.eu.get(k)).copied().unwrap_or(0.0);
        let mut fatos = vec![("Abates e mortes", format!("{:.0}-{:.0}", j.mata, j.morre))];
        if let Some(a) = j.adr { fatos.push(("ADR", format!("{a:.0}"))) }
        if let Some(d) = d { fatos.push(("Em dano na sala", format!("{}º", d.posicao))) }
        if n("Entry Count") > 0.0 { fatos.push(("Primeiros duelos", format!("{:.0} de {:.0}", n("Entry Wins"), n("Entry Count")))) }
        let (x, y) = (n("1v1Wins") + n("1v2Wins"), n("1v1Count") + n("1v2Count"));
        if y > 0.0 { fatos.push(("Sozinho no fim", format!("{x:.0} de {y:.0}"))) }
        fatos.push(("Rounds com 3+", format!("{:.0}", j.triplas + j.quadras + j.aces)));
        if let Some(m) = faceit::fps_de(j, &self.medicoes) { fatos.push(("FPS médio e 1% low", format!("{:.0} e {:.0}", m.media, m.p1))) }
        p.set_fc_jogo(ItemPartida {
            id: j.id.as_str().into(), mapa: faceit::capitular(&j.mapa).into(), quando: quando(j.fim).into(), meus: j.placar.0.to_string().into(), deles: j.placar.1.to_string().into(), venceu: j.venceu,
            rating: format!("{:.2}", analise::rating(j)).into(), resumo: leitura.resumo.into(), link: sala_da(j).into(),
            tem_antes: i.is_some_and(|i| i + 1 < l.len()), tem_depois: i.is_some_and(|i| i > 0),
            extras: modelo(fatos.iter().skip(2).take(4).map(|(n, v)| ItemFato { nome: (*n).into(), valor: v.as_str().into() }).collect()),
            fatos: modelo(fatos.iter().take(2).map(|(n, v)| ItemFato { nome: (*n).into(), valor: v.as_str().into() }).collect()),
        });
        let lado = |v: Vec<(String, String)>, boa| modelo(v.into_iter().map(|(t, x)| ItemLeitura { boa, titulo: t.into(), texto: x.into() }).collect());
        p.set_fc_jogo_bem(lado(leitura.bem, true));
        p.set_fc_jogo_melhor(lado(leitura.melhor, false));
        p.set_fc_jogo_medidas(trocar(p.get_fc_jogo_medidas(), partida::medidas(j, &f.partidas).into_iter().map(|m| {
            // A referência fica no meio do trilho; o dobro dela, na ponta.
            let base = m.media.or(m.sala).unwrap_or(m.valor).abs().max(0.01);
            let x = |v: f32| (0.5 + (v / base - 1.0) * 0.5).clamp(0.02, 0.98);
            let pior = m.media.or(m.sala).is_some_and(|r| if m.inverso { m.valor > r * 1.08 } else { m.valor < r * 0.92 });
            let t = |v: Option<f32>| v.map_or("—".into(), |v| m.texto(v));
            ItemMedida {
                nome: if m.nome == "Rating" { "Rating estimado" } else { m.nome }.into(), valor: m.texto(m.valor).into(), media: t(m.media).into(), sala: t(m.sala).into(),
                valor_x: x(m.valor), media_x: m.media.map_or(-1.0, x), sala_x: m.sala.map_or(-1.0, x), tom: if pior { -1 } else { 0 },
            }
        }).collect()));
        // Raio-x: o meio do caminho é o normal da pessoa.
        let eixos = partida::raio_x(j, &f.partidas);
        *self.raio.borrow_mut() = eixos.iter().map(|x| x.ponta).collect();
        p.set_fc_raio(trocar(p.get_fc_raio(), eixos.iter().enumerate().map(|(i, x)| {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            ItemEixo { nome: x.nome.into(), valor: x.valor.as_str().into(), normal: x.normal.as_str().into(), x: s * x.ponta, y: -c * x.ponta, lx: s, ly: -c, ruim: x.ponta < partida::MEIO * 0.93, sem: x.valor.is_empty() }
        }).collect()));
        p.set_fc_raio_versao(p.get_fc_raio_versao().wrapping_add(1));
        let demo = self.jogo.as_ref().map_or(0, |g| if demo::pronta(&g.pasta, &demo::nome(&j.mapa, &j.id)) { 2 } else { self.demos.lock().unwrap().contains(&j.id) as i32 });
        p.set_fc_demo(demo);
        if abriu || p.get_fc_capa_de() != j.mapa.as_str() { p.set_fc_capa_de(j.mapa.as_str().into()); p.set_fc_capa(Default::default()); self.pintar_capa(1) }
        let tom = |r: f32| if r >= 1.1 { 1 } else if r < 0.9 { -1 } else { 0 };
        let times = d.map_or(&[][..], |d| &d.times);
        // Cada um contra os outros nove, com a mesma conta para todos.
        let todos_n: Vec<_> = times.iter().flat_map(|t| &t.jogadores).collect();
        let nota = |x: &faceit::Jogador| if x.eu { analise::rating(j) } else {
            let outros = analise::Numeros::media(todos_n.iter().filter(|y| !std::ptr::eq(**y, x)).map(|y| &y.n));
            analise::rating_de(p.get_fc_modelo() as u8, &x.n, Some(&outros))
        };
        let quem = |x: &faceit::Jogador, mvp: bool| {
            let q = self.pessoas.get(&x.id);
            ItemQuem {
                foto: q.and_then(|q| Some(q.1.as_ref()?[0].clone())).unwrap_or_default(), grande: q.filter(|_| mvp).and_then(|q| Some(q.1.as_ref()?[1].clone())).unwrap_or_default(), tem_foto: q.is_some_and(|q| q.1.is_some()), inicial: x.nick.chars().find(|c| c.is_alphanumeric()).map_or("?".into(), |c| c.to_uppercase().collect::<String>()).into(),
                verificado: q.is_some_and(|q| q.0.verificado), plano: q.map_or(0, |q| q.0.plano as i32), mvp,
            }
        };
        let maior = times.iter().map(|t| t.placar).max();
        let notas: Vec<sala::Nota> = times.iter().flat_map(|t| t.jogadores.iter().map(move |x| (t, x))).map(|(t, x)| (nota(x), Some(t.placar) == maior, x.n.adr)).collect();
        let mvp = sala::mvp(&notas).map(|i| (notas[i].0, todos_n[i]));
        let do_mvp = |x: &faceit::Jogador| mvp.is_some_and(|m| std::ptr::eq(m.1, x));
        p.set_fc_mvp(mvp.map_or_else(Default::default, |(r, x)| ItemMvp {
            tem: true, nick: x.nick.as_str().into(), eu: x.eu, quem: quem(x, true), rating: format!("{r:.2}").into(), kd: format!("{:.2}", x.n.mata / x.n.morre.max(1.0)).into(),
            kda: format!("{:.0}/{:.0}/{:.0}", x.n.mata, x.n.morre, x.n.assiste).into(),
            adr: format!("{:.0}", x.n.adr).into(), hs: format!("{:.0}%", x.hs).into(),
        }));
        let mut todos: Vec<_> = times.iter().flat_map(|t| t.jogadores.iter().map(move |x| (t.meu, x))).map(|(meu, x)| (nota(x), meu, x)).collect();
        todos.sort_by(|a, b| b.0.total_cmp(&a.0));
        let topo = todos.first().map_or(1.0, |x| x.0.max(0.1));
        p.set_fc_jogo_sala(modelo(todos.iter().map(|(r, meu, x)| ItemNaSala { quem: quem(x, do_mvp(x)), nick: x.nick.as_str().into(), rating: format!("{r:.2}").into(), parte: (r / topo).clamp(0.04, 1.0), eu: x.eu, meu: *meu }).collect()));
        p.set_fc_jogo_times(modelo(times.iter().map(|t| {
            let mut v: Vec<_> = t.jogadores.iter().map(|x| (nota(x), x)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            ItemTimeJogo {
                nome: t.nome.as_str().into(), placar: t.placar.to_string().into(), venceu: t.meu == j.venceu,
                jogadores: modelo(v.into_iter().map(|(r, x)| ItemJogador {
                    quem: quem(x, do_mvp(x)), nick: x.nick.as_str().into(), eu: x.eu, mata: format!("{:.0}", x.n.mata).into(), morre: format!("{:.0}", x.n.morre).into(), assiste: format!("{:.0}", x.n.assiste).into(),
                    adr: if x.n.adr > 0.0 { format!("{:.0}", x.n.adr) } else { "—".into() }.into(), hs: format!("{:.0}%", x.hs).into(), kd: format!("{:.2}", x.n.mata / x.n.morre.max(1.0)).into(), mvp: format!("{:.0}", x.mvps).into(),
                    rating: format!("{r:.2}").into(), tom: tom(r),
                }).collect()),
            }
        }).collect()));
    }

    /// Aba Pros da FACEIT: um card por profissional.
    fn mostrar_contas(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let busca = p.get_fc_contas_busca().trim().to_lowercase();
        p.set_fc_contas(trocar(p.get_fc_contas(), CONTAS.iter().enumerate().filter_map(|(i, c)| {
            let time = PROS.iter().find(|x| x.nome == c.nome).map_or("", |x| x.time);
            let foto = self.fotos_pros.get(i).cloned().flatten();
            [c.nome, c.nick, time].iter().any(|t| t.to_lowercase().contains(&busca)).then(|| ItemConta { i: i as i32, nome: c.nome.into(), time: time.into(), tem_foto: foto.is_some(), foto: foto.unwrap_or_default() })
        }).collect()));
    }

    /// Altura da foto no card, em pixels da tela
    fn alto_da_foto(&self) -> u32 {
        (176.0 * self.ui().window().scale_factor()).round().max(8.0) as u32
    }

    /// Pequena e grande, em pixels da tela: os lados de `Retrato` na interface.
    fn lados_das_fotos(&self) -> [u32; 2] {
        let k = self.ui().window().scale_factor();
        [28.0, 76.0].map(|l| (l * k).round().max(8.0) as u32)
    }

    pub fn mostrar_foto(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let l = (30.0 * ui.window().scale_factor()).round().max(8.0) as u32;
        let f = faceit::foto().and_then(|b| sala::redonda(&b, l));
        p.set_fc_tem_foto(f.is_some());
        if let Some(b) = f { p.set_fc_foto(foto_pronta(&b, l)) }
    }

    fn mostrar_steam(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let s = self.jogo.as_ref().map(Jogo::opcoes_steam).unwrap_or_default();
        p.set_steam_linhas(linhas(&s));
        p.set_steam_ruim(cs2::analisar(&s).iter().any(|a| a.veredito == Veredito::Evite));
        p.set_steam_limpa(cs2::linha_limpa(&s).into());
    }

    /// Relê o sistema: ajustes, histórico e placar.
    pub fn reler(&mut self) {
        self.contexto = contexto(self.jogo.as_ref());
        self.mostrar_ajustes();
        self.mostrar_historico();
        self.mostrar_placar();
        self.mostrar_perfis();
    }

    /// Os três perfis: qual está em uso e quanto falta para os outros.
    fn mostrar_perfis(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let (d, uso, notebook) = (Diario::abrir(), perfis::em_uso(&self.contexto), win::e_notebook());
        p.set_perfis(trocar(p.get_perfis(), PERFIS.iter().enumerate().map(|(i, x)| {
            let passos = perfis::passos(x, &self.contexto, &d);
            let textos = |v: &[&str]| modelo(v.iter().map(|t| SharedString::from(*t)).collect());
            let velho = p.get_perfis().row_data(i);
            ItemPerfil {
                nome: x.nome.into(), frase: x.frase.into(), n: perfis::itens(x, notebook).count().to_string().into(), em_uso: uso == Some(i), faltam: passos.len() as i32,
                reinicia: passos.iter().any(|q| matches!(q, Passo::Mudar(id, _) if ajustes::por_id(id).is_some_and(|a| a.reinicio))),
                muda: velho.as_ref().map_or_else(|| textos(x.muda), |v| v.muda.clone()), fica: velho.as_ref().map_or_else(|| textos(x.fica), |v| v.fica.clone()),
            }
        }).collect()));
        p.set_perfil_uso(uso.map_or(-1, |i| i as i32));
        p.set_pc_bom(uso.is_some());
        p.set_pc_texto(match uso {
            Some(i) => format!("PC otimizado, perfil {}", PERFIS[i].nome),
            None => format!("{} para o perfil Essencial", match perfis::passos(&PERFIS[0], &self.contexto, &d).len() { 1 => "Falta 1 mudança".into(), n => format!("Faltam {n} mudanças") }),
        }.into());
        p.set_tem_volta(d.registros.iter().any(|r| !r.desfeito) || turbo::feito().is_some());
    }

    // ------------------------------------------------------------- início

    /// O que o Início mostra da FACEIT, sem os filtros da aba dela.
    fn mostrar_inicio(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let l = self.perfil.as_ref().map_or(&[][..], |f| &f.partidas);
        let u = l.first();
        p.set_in_ultima(u.map_or(String::new(), |j| format!("Última partida: {}, {} por {} a {}", faceit::capitular(&j.mapa), if j.venceu { "vitória" } else { "derrota" }, j.placar.0, j.placar.1)).into());
        p.set_in_ultima_id(u.map_or("", |j| j.id.as_str()).into());
        let v: Vec<f32> = l.iter().take(26).rev().map(analise::rating).collect();
        let (min, max) = v.iter().fold((f32::MAX, f32::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
        let folga = ((max - min) * 0.1).max(0.05);
        let y = |x: f32| ((x - min + folga) / (max - min + 2.0 * folga)).clamp(0.0, 1.0);
        p.set_in_rating(u.map_or(String::new(), |j| format!("{:.2}", analise::rating(j))).into());
        p.set_in_ponta(v.last().map_or(-1.0, |x| y(*x)));
        p.set_in_media(if v.is_empty() { -1.0 } else { y(1.0) });
        *self.linha_inicio.borrow_mut() = [v.iter().map(|x| y(*x)).collect(), vec![]];
        p.set_in_versao(p.get_in_versao().wrapping_add(1));
        self.pintar_capa(0);
        self.pintar_mira();
    }

    /// Imagem de um mapa já no tamanho da tela, com o escuro que deixa o texto legível.
    /// 0 é o fundo do Início (último mapa jogado) e 1 é a partida aberta.
    fn pintar_capa(&self, qual: usize) {
        let ((l, a), Some(j)) = (self.tam_capas[qual], self.jogo.as_ref()) else { return };
        if l < 64 || a < 64 { return }
        let mapa = self.perfil.as_ref().and_then(|f| if qual == 0 { f.partidas.first() } else { f.partidas.iter().find(|x| Some(&x.id) == self.aberta.as_ref()) }).map_or("mirage".into(), |x| x.mapa.clone());
        let (pasta, claro) = (j.pasta.clone(), self.cfg.lock().unwrap().tema == 2);
        em_segundo_plano(move || visor::imagem_do_mapa(&pasta, &mapa, true).map(|i| (mapa.clone(), quadro::capa(&i, &mapa, l, a, qual == 0, claro))), move |e, r| {
            let ui = e.ui();
            let p = ui.global::<Ponte>();
            // Outra janela ou outra partida já foi pedida enquanto esta era feita.
            if e.tam_capas[qual] != (l, a) { return }
            let i = r.map(|(_, b)| slint::Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&b, l as u32, a as u32))).unwrap_or_default();
            if qual == 0 { p.set_in_capa(i) } else { p.set_fc_capa(i) }
        });
    }

    /// A sua mira num pedaço de mapa, no tamanho real.
    fn pintar_mira(&self) {
        let ((l, a), Some(j)) = (self.tam_capas[2], self.jogo.clone()) else { return };
        if l < 16 || a < 16 { return }
        let Some(m) = pros::mira_atual(&j) else { return };
        let t = self.tela_da_previa();
        em_segundo_plano(move || visor::imagem_do_mapa(&j.pasta, "inferno", false).map(|i| { let mut q = quadro::cenario(&i, &t, l, a, 2.0); quadro::riscar(&mut q, &m, &t, 2.0); q }), move |e, r| {
            if let Some(q) = r { e.ui().global::<Ponte>().set_in_mira(slint::Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&q.rgb, q.l as u32, q.a as u32))) }
        });
    }

    pub fn mostrar_placar(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let itens = placar::avaliar(&self.maquina, &self.contexto, self.jogo.as_ref(), &self.cfg.lock().unwrap());
        let de = |l: Lado| modelo(itens.iter().filter(|i| i.lado == l).map(|i| Checagem {
            nome: i.nome.as_str().into(), texto: i.texto.as_str().into(), acao: i.acao.into(), alvo: i.alvo.as_str().into(), contra: l == Lado::Contra,
        }).collect());
        p.set_favor(de(Lado::Favor));
        p.set_contra(de(Lado::Contra));
        p.set_avisos(de(Lado::Aviso));
    }

    pub fn mostrar_uso(&self, u: Uso) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let t = |x: f32| SharedString::from(format!("{x:.0}%"));
        p.set_cpu(t(u.cpu));
        p.set_cpu_v(u.cpu / 100.0);
        p.set_gpu(u.gpu.map_or("sem leitura".into(), t));
        p.set_gpu_v(u.gpu.unwrap_or(0.0) / 100.0);
        p.set_ram(t(u.ram));
        p.set_ram_v(u.ram / 100.0);
    }

    fn mostrar_ajustes(&mut self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let busca = p.get_busca().to_lowercase();
        let diario = Diario::abrir();
        let (mut v, mut admins, mut reinicios) = (vec![], 0, 0);
        let estados: Vec<_> = ajustes::CATALOGO.iter().map(|a| (a, a.estado(&self.contexto))).collect();
        // Um pedido que já virou realidade deixa de ser pendência.
        self.querer.retain(|id, q| estados.iter().any(|(a, e)| a.id == id && match e {
            EstadoAjuste::Ligado => !*q,
            EstadoAjuste::Desligado => *q,
            EstadoAjuste::Indisponivel(_) => false,
        }));
        for cat in Categoria::TODAS {
            let mut primeiro = true;
            for (a, e) in estados.iter().filter(|(a, _)| a.categoria == cat) {
                let ligado = *e == EstadoAjuste::Ligado;
                let querido = self.querer.get(a.id).copied().unwrap_or(ligado);
                if querido != ligado {
                    admins += a.admin as usize;
                    reinicios += a.reinicio as usize;
                }
                if self.ver < 3 && a.nivel > PERFIS[self.ver.max(0) as usize].nivel { continue }
                if !busca.is_empty() && !format!("{} {} {}", a.nome, a.resumo, a.detalhe).to_lowercase().contains(&busca) {
                    continue;
                }
                let nosso = diario.ativo(a.id).map(|i| &diario.registros[i]).filter(|r| r.ligou);
                let situacao = match (e, nosso) {
                    (EstadoAjuste::Indisponivel(m), _) => m.to_string(),
                    (EstadoAjuste::Ligado, Some(r)) => format!("Ligado pelo tab: {}. Desligar devolve o valor de antes.", quando(r.quando)),
                    (EstadoAjuste::Ligado, None) => "Já estava assim antes do tab. Desligar volta ao padrão do Windows.".into(),
                    (EstadoAjuste::Desligado, _) => "Desligado.".into(),
                };
                v.push(ItemAjuste {
                    id: a.id.into(),
                    grupo: if std::mem::take(&mut primeiro) { cat.nome().into() } else { "".into() },
                    nome: a.nome.into(), resumo: a.resumo.into(), detalhe: a.detalhe.into(), situacao: situacao.into(),
                    impacto: match a.impacto { Impacto::Alto => 3, Impacto::Medio => 2, Impacto::Baixo => 1, Impacto::Varia => 0 },
                    prova: ajustes::prova(a.id).map_or("Sem teste publicado no CS2 que mostre quanto rende.", |p| p).into(), medido: ajustes::prova(a.id).is_some(),
                    admin: a.admin, reinicio: a.reinicio, ligado, querido,
                    disponivel: !matches!(e, EstadoAjuste::Indisponivel(_)),
                });
            }
        }
        sincronizar(&self.lista_ajustes, v);
        let n = self.querer.len();
        let mut t = plural(n, "mudança para aplicar", "mudanças para aplicar");
        if admins > 0 && !win::elevado() {
            t += ". O Windows vai pedir sua permissão uma vez";
        }
        if reinicios > 0 {
            t += &format!(". {} depois de reiniciar", if reinicios == 1 { "1 só vale" } else { "Algumas só valem" });
        }
        p.set_pendentes(n as i32);
        p.set_pendentes_texto((t + ".").into());
        p.set_tem_perfil(!self.cfg.lock().unwrap().perfil.is_empty());
        p.set_ot_ver(self.ver);
    }

    fn mostrar_historico(&self) {
        let ui = self.ui();
        let d = Diario::abrir();
        let v = d.registros.iter().enumerate().rev().take(200).map(|(i, r)| {
            let a = ajustes::por_id(&r.ajuste);
            ItemHist {
                id: r.id as i32,
                nome: a.map_or(r.ajuste.as_str(), |a| a.nome).into(),
                quando: quando(r.quando).into(),
                texto: format!("{} · {}", if r.ligou { "Ligou" } else { "Desligou" }, plural(r.mudancas.len(), "valor alterado", "valores alterados")).into(),
                desfeito: r.desfeito,
                // Só o mais recente de cada ajuste: desfazer fora de ordem misturaria valores.
                pode: a.is_some() && d.ativo(&r.ajuste) == Some(i),
            }
        }).collect();
        ui.global::<Ponte>().set_historico(modelo(v));
    }

    // -------------------------------------------------------------- vídeo

    fn ler_video(&mut self) {
        self.video_salvo = self.jogo.as_ref().and_then(|j| Chaves::video(&j.arq_video()?));
        self.video = self.video_salvo.clone();
        self.mostrar_video();
    }

    fn mostrar_video(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        p.set_tem_video(self.video.is_some());
        let (Some(v), Some(s)) = (&self.video, &self.video_salvo) else { return };
        sincronizar(&self.lista_video, cs2::OPCOES.iter().map(|o| {
            let x = v.valores(o.chaves);
            ItemOpcao {
                nome: o.nome.into(), dica: o.dica.into(), custo: o.custo as i32,
                escolhas: modelo(o.escolhas.iter().map(|e| e.1.into()).collect()), custos: modelo(o.escolhas.iter().map(|e| o.medido(e.0).into()).collect()),
                atual: o.escolhas.iter().position(|e| Some(e.0) == x.as_deref()).map_or(-1, |i| i as i32),
                mudou: x != s.valores(o.chaves),
                pres: modelo(cs2::PREDEFINICOES.iter().map(|d| {
                    let q = o.chaves.iter().map(|c| d.valores.iter().find(|v| v.0 == *c).map(|v| v.1)).collect::<Option<Vec<_>>>().map(|v| v.join(","));
                    // Vazio: a predefinição não mexe nisso.
                    q.and_then(|q| o.escolhas.iter().find(|e| e.0 == q)).map_or("", |e| e.1).into()
                }).collect()),
            }
        }).collect());
        let i = cs2::PREDEFINICOES.iter().position(|d| v.bate(d));
        p.set_predef(i.map_or(-1, |i| i as i32));
        p.set_predef_resumo(i.map_or("Combinação sua. As predefinições não mexem na resolução.", |i| cs2::PREDEFINICOES[i].resumo).into());
        p.set_video_mudou(v != s);
    }

    // ------------------------------------------------------------- jogo

    pub fn jogando(&self, s: &Situacao) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        p.set_em_jogo(true);
        p.set_jogo_tempo(duracao(s.segundos).into());
    }

    fn argumentos(&self) -> String {
        let c = self.cfg.lock().unwrap();
        let mut a = c.args.trim().to_string();
        if c.usar_cfg && !a.contains("+exec tab") {
            a += " +exec tab";
        }
        if c.medir && !a.contains("-con_logfile") {
            a = format!("{a} {}", medidor::OPCOES);
        }
        a
    }

    fn salvar_tab_cfg(&self) -> Result<(), String> {
        let j = self.jogo.as_ref().ok_or("CS2 não encontrado")?;
        let c = self.cfg.lock().unwrap();
        win::gravar_atomico(&j.cfg.join(cs2::TAB_CFG), cs2::montar_cfg(&c.fps_max, c.telemetria, &c.cfg_extra).as_bytes())
    }
}

/// Três letras do mapa, como nos placares de campeonato.
fn sigla(mapa: &str) -> String {
    match mapa { "dust2" => "D2".into(), "inferno" => "INF".into(), "ancient" => "ANC".into(), "anubis" => "ANB".into(), m => m.chars().take(3).collect::<String>().to_uppercase() }
}

/// Onde está o primeiro número de um texto, quanto vale e quantas casas mostra.
fn primeiro_numero(t: &str) -> Option<(std::ops::Range<usize>, f32, usize)> {
    let ini = t.find(|c: char| c.is_ascii_digit())?;
    let fim = t[ini..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(t.len(), |f| ini + f);
    let n = t[ini..fim].trim_end_matches('.');
    Some((ini..ini + n.len(), n.parse().ok()?, n.split_once('.').map_or(0, |x| x.1.len())))
}

/// O mesmo texto com outro número no lugar, para o valor correr na tela sem mudar de formato.
fn com_numero(t: &str, v: f32) -> String {
    primeiro_numero(t).map_or(t.into(), |(onde, _, casas)| format!("{}{v:.casas$}{}", &t[..onde.start], &t[onde.end..]))
}

/// Nenhum dos dois ratings tem fórmula pública: a tela diz isso.
const DICAS_RATING: [&str; 2] = [
    "Estimativa do tab: a FACEIT não publica a fórmula nem entrega o rating dela na API. Mede quanto você mexeu na chance de ganhar cada round, comparado com os outros nove da sala. 1.00 é igual à sala.",
    "Estimativa do tab: a HLTV divulga as seis partes do 3.0, mas não os pesos, e a FACEIT não informa a compra de cada round. 1.00 é a média de um profissional.",
];

/// Desenho do gráfico em comandos de `Path`: 0 a linha, 1 a área embaixo dela, 2 a média móvel.
fn tracar(p: &[Vec<f32>; 2], qual: i32, l: f32, a: f32) -> String {
    let v = &p[(qual == 2) as usize];
    if v.len() < 2 || l <= 0.0 || a <= 0.0 {
        return String::new();
    }
    let passo = l / (v.len() - 1) as f32;
    let em = |i: usize| (i as f32 * passo, (1.0 - v[i]) * a);
    let mut s = format!("M {:.1} {:.1} ", em(0).0, em(0).1);
    // Curva que passa por todos os pontos sem criar pico entre eles.
    for i in 1..v.len() {
        let ((x0, y0), (x1, y1)) = (em(i - 1), em(i));
        let m = (x0 + x1) / 2.0;
        s += &format!("C {m:.1} {y0:.1} {m:.1} {y1:.1} {x1:.1} {y1:.1} ");
    }
    if qual == 1 {
        s += &format!("L {l:.1} {a:.1} L 0 {a:.1} Z");
    }
    s
}

/// Página da partida na FACEIT. Vazio se o código vier estranho.
fn sala_da(j: &faceit::Partida) -> String {
    if !j.id.is_empty() && j.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { format!("https://www.faceit.com/pt/cs2/room/{}", j.id) } else { String::new() }
}

fn virgula(x: f32) -> String {
    // Até três casas, sem zeros sobrando: 1,25 e 0,8, não 1,250.
    let s = format!("{:.3}", x);
    let s = if x.fract() == 0.0 { format!("{x:.0}") } else { s.trim_end_matches('0').trim_end_matches('.').into() };
    s.replace('.', ",")
}

fn item_mira(m: &Mira) -> ItemPro {
    ItemPro {
        comprimento: m.comprimento as i32, espessura: m.espessura as i32, vao: m.vao as i32, ponto: m.ponto,
        cor: slint::Color::from_argb_u8(m.cor[3], m.cor[0], m.cor[1], m.cor[2]), codigo: m.codigo().into(),
        ..Default::default()
    }
}

/// Foto, selo e assinatura de quem jogou a partida aberta e ainda não apareceu.
fn buscar_fotos(e: &mut Estado) {
    if !e.cfg.lock().unwrap().internet || faceit::chave().is_none() { return }
    let Some(d) = e.perfil.as_ref().zip(e.aberta.as_ref()).and_then(|(f, id)| f.partidas.iter().find(|x| x.id == *id)?.detalhe.clone()) else { return };
    let ids: Vec<String> = d.times.into_iter().flat_map(|t| t.jogadores).map(|j| j.id).filter(|i| !i.is_empty() && !e.pessoas.contains_key(i) && e.pedidos.insert(i.clone())).collect();
    if ids.is_empty() { return }
    let tam = e.lados_das_fotos();
    em_segundo_plano(move || sala::buscar(ids, tam), move |e, l| {
        for (id, p, fotos) in l { e.pessoas.insert(id, (p, fotos.map(|[a, b]| [foto_pronta(&a, tam[0]), foto_pronta(&b, tam[1])]))); }
        e.mostrar_partida();
    });
}

/// Foto de `sala::redonda` como a tela usa.
fn foto_pronta(b: &[u8], lado: u32) -> slint::Image {
    slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(b, lado, lado))
}

/// Contorno de seis pontas numa caixa de 400 por 400; 1 é a borda de fora.
fn hexagono(v: impl Iterator<Item = f32>) -> String {
    let s: String = v.enumerate().map(|(i, v)| {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        format!("{} {:.1} {:.1} ", if i == 0 { "M" } else { "L" }, 200.0 + 150.0 * v * s, 200.0 - 150.0 * v * c)
    }).collect();
    if s.is_empty() { s } else { s + "Z" }
}

/// Mostra os cards. As fotos são preparadas na primeira visita.
fn abrir_contas(e: &mut Estado) {
    e.mostrar_contas();
    if !e.fotos_pros.is_empty() { return }
    let alto = e.alto_da_foto();
    em_segundo_plano(move || contas::fotos(alto), |e, l| {
        e.fotos_pros = l.into_iter().map(|f| f.map(imagem)).collect();
        e.mostrar_contas();
    });
}

fn imagem((b, l, a): (Vec<u8>, u32, u32)) -> slint::Image {
    slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&b, l, a))
}

/// Abre a página da partida e espera a demo chegar em Downloads. Se ela já está na pasta do
/// CS2, copia o comando que a abre.
fn baixar_demo(e: &mut Estado) {
    let Some((id, nome)) = e.perfil.as_ref().zip(e.aberta.as_ref()).and_then(|(f, id)| f.partidas.iter().find(|x| x.id == *id)).map(|j| (j.id.clone(), demo::nome(&j.mapa, &j.id))) else { return };
    let Some(jogo) = e.jogo.as_ref().map(|j| j.pasta.clone()) else { e.recado("Instale o CS2 para assistir à demo.", true); return };
    if demo::pronta(&jogo, &nome) {
        if win::copiar(&demo::comando(&nome)) { e.recado("Comando copiado. Abra o console do CS2, cole e aperte Enter para assistir.", false) }
        return;
    }
    if !faceit::id_de_partida(&id) || id.len() < 10 { e.recado("Essa partida não tem página na FACEIT.", true); return }
    win::abrir(&format!("https://www.faceit.com/pt/cs2/room/{id}"));
    let Some(pasta) = win::downloads() else { return };
    { let mut d = e.demos.lock().unwrap(); if d.contains(&id) { return } d.push(id.clone()); }
    e.recado("Clique em Baixar demo na página que abriu. Quando ela chegar em Downloads, o tab deixa pronta para o CS2.", false);
    e.mostrar_partida();
    let (qual, n) = (id.clone(), nome.clone());
    em_segundo_plano(move || demo::esperar(&pasta, &jogo, &qual, &n, || false), move |e, r| {
        e.demos.lock().unwrap().retain(|x| *x != id);
        match r {
            Ok(()) => e.recado("Demo pronta. Na partida, clique em Assistir para copiar o comando do console.", false),
            Err(m) => e.recado(&format!("Demo: {m}."), true),
        }
        e.mostrar_partida();
    });
}

/// Abre a partida. A tabela dos times vem da FACEIT na primeira vez e depois fica guardada.
fn abrir_partida(e: &mut Estado, id: String) {
    let ui = e.ui();
    let p = ui.global::<Ponte>();
    let falta = e.perfil.as_ref().and_then(|f| f.partidas.iter().find(|x| x.id == id)).is_some_and(|x| x.detalhe.as_ref().is_none_or(|d| d.times.is_empty() || d.times.iter().flat_map(|t| &t.jogadores).any(|j| j.id.is_empty())));
    e.aberta = Some(id.clone());
    p.set_fc_jogo_erro("".into());
    p.set_fc_jogo_buscando(false);
    e.mostrar_partida();
    buscar_fotos(e);
    let Some(eu) = e.perfil.as_ref().map(|f| f.id.clone()).filter(|_| falta) else { return };
    if !e.cfg.lock().unwrap().internet { p.set_fc_jogo_erro("A internet está desligada nas Opções.".into()); return }
    if faceit::chave().is_none() { p.set_fc_jogo_erro("Conecte sua chave da FACEIT para ver a tabela.".into()); return }
    p.set_fc_jogo_buscando(true);
    let qual = id.clone();
    em_segundo_plano(move || faceit::buscar_detalhe(&qual, &eu), move |e, r| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        let atual = e.aberta.as_deref() == Some(id.as_str());
        if atual { p.set_fc_jogo_buscando(false) }
        match r {
            Ok(d) => {
                if let Some(x) = e.perfil.as_mut().and_then(|f| f.partidas.iter_mut().find(|x| x.id == id)) { x.detalhe = Some(d) }
                if atual { e.mostrar_partida(); buscar_fotos(e) }
            }
            Err(m) if atual => p.set_fc_jogo_erro(format!("Não deu certo: {m}.").into()),
            Err(_) => {}
        }
    });
}

/// Busca na FACEIT. Sem `forcar`, aproveita o que tem até dez minutos.
fn atualizar_faceit(e: &mut Estado, forcar: bool) {
    let ui = e.ui();
    let p = ui.global::<Ponte>();
    if faceit::chave().is_none() || p.get_fc_estado() == 1 || !e.cfg.lock().unwrap().internet {
        return;
    }
    if !forcar && e.perfil.as_ref().is_some_and(|f| win::agora().saturating_sub(f.lido) < 600 && f.partidas.iter().any(|p| p.detalhe.is_some())) {
        return;
    }
    p.set_fc_estado(1);
    p.set_fc_erro("".into());
    let nick = e.cfg.lock().unwrap().nick.clone();
    let conta = e.jogo.as_ref().and_then(|j| faceit::steam64(&j.conta.as_ref()?.file_name()?.to_string_lossy()));
    em_segundo_plano(move || faceit::buscar(&nick, conta), |e, r| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        match r {
            Ok(f) => {
                e.perfil = Some(f);
                e.mostrar_faceit();
                e.mostrar_foto();
            }
            Err(m) => {
                p.set_fc_erro(format!("Não deu certo: {m}.").into());
                p.set_fc_estado(if e.perfil.is_some() { 2 } else { 0 });
            }
        }
    });
}

// ------------------------------------------------------------------ ligação

/// Acesso ao estado a partir de um retorno de outro fio.
pub fn com_estado(f: impl FnOnce(&mut Estado)) {
    if let Some(e) = ESTADO.with_borrow(|e| e.clone()) {
        f(&mut e.borrow_mut());
    }
}

/// Faz `trabalho` fora da tela e entrega o resultado em `depois`, já de volta nela.
fn em_segundo_plano<T: Send + 'static>(trabalho: impl FnOnce() -> T + Send + 'static, depois: impl FnOnce(&mut Estado, T) + Send + 'static) {
    std::thread::spawn(move || {
        let r = trabalho();
        let _ = slint::invoke_from_event_loop(move || com_estado(|e| depois(e, r)));
    });
}

/// Trava só o que o CS2 regravaria ao sair.
fn liberado(e: &Estado) -> bool {
    match anticheat::jogo_fechado() {
        Ok(()) => true,
        Err(m) => {
            e.recado(&m, true);
            false
        }
    }
}

fn aplicar_passos(e: &Estado, passos: Vec<Passo>, sucesso: String) {
    if passos.is_empty() || e.ui().global::<Ponte>().get_ocupado() {
        return;
    }
    e.ui().global::<Ponte>().set_ocupado(true);
    let c = e.contexto.clone();
    em_segundo_plano(
        move || ajustes::executar(passos, &c),
        move |e, erros| {
            e.ui().global::<Ponte>().set_ocupado(false);
            e.reler();
            if erros.is_empty() { e.recado(&sucesso, false) } else { e.recado(&format!("Nem tudo deu certo. {}.", erros.join(". ")), true) }
        },
    );
}

fn medir_cache(e: &Estado) {
    let j = e.jogo.clone();
    em_segundo_plano(
        move || cs2::pastas_cache(j.as_ref()).iter().map(|p| cs2::tamanho(p)).sum::<u64>(),
        |e, n| e.ui().global::<Ponte>().set_cache(format!("{} guardados pelo driver, pelo DirectX e pela Steam.", gb(n)).into()),
    );
}

pub fn tratar_evento(ev: Evento) {
    com_estado(|e| {
        let ui = e.ui();
        match ev {
            Evento::Uso(u) => e.mostrar_uso(u),
            Evento::Jogando(s) => e.jogando(&s),
            Evento::Anticheat(a) => ui.global::<Ponte>().set_anticheat(a.unwrap_or("").into()),
            Evento::Comecou => {
                if e.cfg.lock().unwrap().esconder {
                    crate::esconder(&ui);
                }
            }
            Evento::Terminou(n) => {
                ui.global::<Ponte>().set_em_jogo(false);
                e.medicoes = medidor::abrir();
                e.ler_video();
                e.reler();
                if n > 0 { e.mostrar_faceit() }
                e.recado("Sessão encerrada, tudo de volta ao normal.", false);
            }
        }
    });
}

pub fn montar(ui: &App, cfg: Arc<Mutex<Config>>, ordens: Sender<Ordem>, jogo: Option<Jogo>, maquina: Maquina, medicoes: Vec<Medicao>) -> Rc<RefCell<Estado>> {
    let e = Rc::new(RefCell::new(Estado {
        ui: ui.as_weak(), cfg, ordens, jogo, maquina, medicoes,
        contexto: Default::default(), querer: Default::default(), video: None, video_salvo: None,
        lista_ajustes: Default::default(), lista_video: Default::default(),
        perfil: None, escopo: 0, filtro: Default::default(), comparar: 0, rival: None, linha: Default::default(), medida: 0, aberta: None,
        ver: 3, linha_inicio: Default::default(), raio: Default::default(), demos: Default::default(), fotos_pros: vec![], pessoas: Default::default(), pedidos: Default::default(), tam_capas: Default::default(), visor: Default::default(),
    }));
    ESTADO.with_borrow_mut(|x| *x = Some(e.clone()));
    let p = ui.global::<Ponte>();

    // Cada retorno da tela pega o estado, faz uma coisa e solta.
    macro_rules! ao {
        ($quando:ident, |$e:ident $(, $a:ident)*| $corpo:expr) => {{
            let w = Rc::downgrade(&e);
            p.$quando(move |$($a),*| {
                let Some(x) = w.upgrade() else { return Default::default() };
                #[allow(unused_mut)]
                let mut $e = x.borrow_mut();
                $corpo
            });
        }};
    }

    ao!(on_fechar_recado, |e| e.recado("", false));
    ao!(on_abrir_link, |_e, l| if l.starts_with("https://") { win::abrir(&l) });
    ao!(on_abrir_dados, |_e| {
        let _ = std::fs::create_dir_all(win::pasta_dados());
        win::abrir(&win::pasta_dados().to_string_lossy());
    });
    ao!(on_jogar, |e| {
        let Some(j) = e.jogo.clone() else { return };
        if e.cfg.lock().unwrap().usar_cfg && let Err(m) = e.salvar_tab_cfg() {
            e.recado(&format!("Não consegui gravar o tab.cfg: {m}"), true);
            return;
        }
        let a = e.argumentos();
        e.recado("Abrindo o CS2 pela Steam…", false);
        em_segundo_plano(move || j.iniciar(&a), move |e, r| match r {
            Err(m) => e.recado(&m, true),
            Ok(()) => {}
        });
    });

    ao!(on_rever, |e| e.reler());
    ao!(on_resolver, |e, alvo| {
        let ui = e.ui();
        if let Some(id) = alvo.strip_prefix("ajuste:") {
            aplicar_passos(&e, vec![Passo::Mudar(id.into(), true)], "Ligado. Dá para desfazer em Otimização, Histórico.".into());
        } else if let Some(n) = alvo.strip_prefix("cs2:") {
            ui.set_aba_cs2(n.parse().unwrap_or(0));
            // Trocar de página chama de volta este estado: espera soltar.
            let w = ui.as_weak();
            slint::Timer::single_shot(Default::default(), move || if let Some(u) = w.upgrade() { u.global::<Ponte>().set_pagina(2) });
        } else if let Some(c) = alvo.strip_prefix("copiar:") {
            if win::copiar(c) { e.recado("Comando copiado. Abra o Terminal como administrador, cole, aperte Enter e reinicie o PC.", false) }
        } else if alvo == "steam:gravacao" {
            win::abrir("steam://open/settings");
        } else if alvo.starts_with("ms-settings:") || alvo.starts_with("windowsdefender:") {
            win::abrir(&alvo);
        }
    });

    ao!(on_buscar, |e, _t| e.mostrar_ajustes());
    ao!(on_querer, |e, id| {
        let real = ajustes::por_id(&id).is_some_and(|a| a.estado(&e.contexto) == EstadoAjuste::Ligado);
        let novo = !e.querer.get(id.as_str()).copied().unwrap_or(real);
        e.querer.insert(id.into(), novo);
        e.mostrar_ajustes();
    });
    ao!(on_por_perfil, |e, i| {
        let Some(x) = PERFIS.get(i as usize) else { return };
        let v = perfis::passos(x, &e.contexto, &Diario::abrir());
        if v.is_empty() { e.recado(&format!("O perfil {} já está ligado.", x.nome), false) }
        let reinicia = v.iter().any(|q| matches!(q, Passo::Mudar(id, _) if ajustes::por_id(id).is_some_and(|a| a.reinicio)));
        e.querer.clear();
        aplicar_passos(&e, v, format!("Perfil {} ligado.{}", x.nome, if reinicia { " Reinicie o PC para valer tudo." } else { "" }));
    });
    ao!(on_ver_perfil, |e, i| { e.ver = i.clamp(0, 3); e.mostrar_ajustes(); });
    ao!(on_usar_perfil, |e, _n| {
        let meu = e.cfg.lock().unwrap().perfil.clone();
        for a in ajustes::CATALOGO { e.querer.insert(a.id.into(), meu.iter().any(|m| m == a.id)); }
        e.ver = 3;
        e.mostrar_ajustes();
        if e.querer.is_empty() { e.recado("Seu PC já está com esse perfil inteiro.", false) }
    });
    ao!(on_salvar_perfil, |e| {
        let v: Vec<String> = ajustes::CATALOGO.iter()
            .filter(|a| e.querer.get(a.id).copied().unwrap_or_else(|| a.estado(&e.contexto) == EstadoAjuste::Ligado))
            .map(|a| a.id.into()).collect();
        let n = v.len();
        e.mudar_cfg(|c| c.perfil = v);
        e.mostrar_ajustes();
        e.recado(&format!("Meu perfil guardado com {}.", plural(n, "ajuste ligado", "ajustes ligados")), false);
    });
    ao!(on_descartar, |e| { e.querer.clear(); e.mostrar_ajustes(); });
    ao!(on_aplicar, |e| {
        let v: Vec<_> = e.querer.iter().map(|(k, v)| Passo::Mudar(k.clone(), *v)).collect();
        let reinicia = e.querer.keys().any(|k| ajustes::por_id(k).is_some_and(|a| a.reinicio));
        let t = format!("{}.{}", plural(v.len(), "ajuste aplicado", "ajustes aplicados"), if reinicia { " Reinicie o PC para valer tudo." } else { "" });
        aplicar_passos(&e, v, t);
    });
    ao!(on_desfazer, |e, id| aplicar_passos(&e, vec![Passo::Desfazer(id as u64)], "Desfeito.".into()));
    ao!(on_desfazer_tudo, |e| {
        let v: Vec<_> = Diario::abrir().registros.iter().rev().filter(|r| !r.desfeito).map(|r| Passo::Desfazer(r.id)).collect();
        let ocupado = e.ui().global::<Ponte>().get_ocupado();
        if turbo::feito().is_some() && !ocupado {
            // Quem usou o botão das versões antigas tem também o plano e o vídeo para devolver.
            if !liberado(&e) { return }
            e.ui().global::<Ponte>().set_ocupado(true);
            let (c, j) = (e.contexto.clone(), e.jogo.clone());
            em_segundo_plano(move || { let mut r = turbo::desfazer(&c, j.as_ref()); let resto = Diario::abrir().registros.iter().rev().filter(|r| !r.desfeito).map(|r| Passo::Desfazer(r.id)).collect(); r.extend(ajustes::executar(resto, &c)); r }, |e, erros| {
                e.ui().global::<Ponte>().set_ocupado(false);
                e.ler_video();
                e.reler();
                if erros.is_empty() { e.recado("Tudo que o tab mudou voltou ao que era.", false) } else { e.recado(&format!("Nem tudo deu certo. {}.", erros.join(". ")), true) }
            });
            return;
        }
        if v.is_empty() { e.recado("Não há nada para desfazer.", false) }
        aplicar_passos(&e, v, "Tudo que o tab mudou voltou ao que era.".into());
    });

    ao!(on_por_opcao, |e, qual| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        match qual.as_str() {
            "medir" => { p.set_medir(!p.get_medir()); e.mudar_cfg(|c| c.medir = p.get_medir()) }
            "esconder" => { p.set_esconder(!p.get_esconder()); e.mudar_cfg(|c| c.esconder = p.get_esconder()) }
            "bandeja" => { p.set_bandeja(!p.get_bandeja()); e.mudar_cfg(|c| c.bandeja = p.get_bandeja()) }
            "internet" => { p.set_internet(!p.get_internet()); e.mudar_cfg(|c| c.internet = p.get_internet()) }
            "telemetria" => { p.set_telemetria(!p.get_telemetria()); e.mudar_cfg(|c| c.telemetria = p.get_telemetria()) }
            "usar-cfg" => { p.set_usar_cfg(!p.get_usar_cfg()); e.mudar_cfg(|c| c.usar_cfg = p.get_usar_cfg()) }
            "compacto" => { let t = ui.global::<Tema>(); t.set_compacto(!t.get_compacto()); e.mudar_cfg(|c| c.compacto = t.get_compacto()) }
            "economia" => { p.set_economia(!p.get_economia()); e.mudar_cfg(|c| c.economia = p.get_economia()) }
            "inicio" => match win::iniciar_com_windows(!p.get_inicio()) {
                Ok(()) => p.set_inicio(!p.get_inicio()),
                Err(m) => e.recado(&format!("O Windows não deixou: {m}"), true),
            },
            _ => {}
        }
    });

    ao!(on_por_movimento, |e, i| { e.ui().global::<Tema>().set_movimento(i.clamp(0, 2)); e.mudar_cfg(|c| c.movimento = i.clamp(0, 2) as u8) });
    ao!(on_por_lateral, |e, s| { e.ui().global::<Tema>().set_nomes(s); e.mudar_cfg(|c| c.lateral = s) });

    ao!(on_por_video, |e, i, j| {
        let Some(o) = cs2::OPCOES.get(i as usize) else { return };
        let Some((v, _)) = o.escolhas.get(j as usize) else { return };
        if let Some(x) = &mut e.video {
            o.chaves.iter().zip(v.split(',')).for_each(|(c, v)| x.trocar(c, v));
        }
        e.mostrar_video();
    });
    ao!(on_por_predef, |e, i| {
        if let (Some(x), Some(d)) = (&mut e.video, cs2::PREDEFINICOES.get(i as usize)) { x.aplicar(d) }
        e.mostrar_video();
    });
    ao!(on_desfazer_video, |e| { e.video = e.video_salvo.clone(); e.mostrar_video(); });
    ao!(on_salvar_video, |e| {
        let Some(arq) = e.jogo.as_ref().and_then(Jogo::arq_video) else { return };
        if !liberado(&e) { return }
        match e.video.as_ref().map(|v| v.salvar(&arq)) {
            Some(Ok(())) => {
                if let (Some(de), Some(para)) = (&e.video_salvo, &e.video) {
                    let trocas: Vec<_> = cs2::OPCOES.iter().flat_map(|o| o.chaves).filter_map(|k| {
                        let (a, b) = (de.valor(k)?, para.valor(k)?);
                        (a != b).then(|| (k.to_string(), a.to_string(), b.to_string()))
                    }).collect();
                    pros::acompanhar(&trocas);
                }
                e.video_salvo = e.video.clone();
                e.mostrar_video();
                e.mostrar_placar();
                e.recado("Vídeo salvo. O arquivo anterior está em backups, na pasta de dados.", false);
            }
            Some(Err(m)) => e.recado(&format!("Não salvei o vídeo: {m}"), true),
            None => {}
        }
    });
    ao!(on_copiar, |e, t| if win::copiar(&t) { e.recado(if t.starts_with("CS") { "Código copiado. No CS2: Configurações, Mira, Compartilhar ou importar." } else { "Copiado. Cole em Steam, CS2, Propriedades, Opções de inicialização." }, false) });
    ao!(on_por_args, |e, t| {
        e.mudar_cfg(|c| c.args = t.to_string());
        e.ui().global::<Ponte>().set_args_linhas(linhas(&t));
    });
    ao!(on_por_fps, |e, t| {
        e.ui().global::<Ponte>().set_fps_max(t.clone());
        if t.trim().parse::<u32>().is_ok() { e.mudar_cfg(|c| c.fps_max = t.trim().into()) }
    });
    ao!(on_por_extra, |e, t| e.mudar_cfg(|c| c.cfg_extra = t.to_string()));
    ao!(on_salvar_cfg, |e| match e.salvar_tab_cfg() {
        Ok(()) => e.recado("tab.cfg salvo. Vale na próxima vez que abrir pelo botão Jogar.", false),
        Err(m) => e.recado(&format!("Não consegui gravar o tab.cfg: {m}"), true),
    });
    ao!(on_limpar_cache, |e| {
        if !liberado(&e) { return }
        e.ui().global::<Ponte>().set_ocupado(true);
        let j = e.jogo.clone();
        em_segundo_plano(
            move || cs2::pastas_cache(j.as_ref()).iter().map(|p| cs2::esvaziar(p)).sum::<u64>(),
            |e, n| {
                e.ui().global::<Ponte>().set_ocupado(false);
                e.recado(&format!("{} liberados. Arquivos em uso ficaram.", gb(n)), false);
                medir_cache(e);
            },
        );
    });

    ao!(on_pedir_capa, |e, qual, l, a| {
        let (i, novo) = (qual.clamp(0, 2) as usize, ((l.max(0.0) as usize).min(5120), (a.max(0.0) as usize).min(2880)));
        if e.tam_capas[i] == novo { return }
        e.tam_capas[i] = novo;
        if i == 2 { e.pintar_mira() } else { e.pintar_capa(i) }
    });
    ao!(on_fc_baixar_demo, |e| baixar_demo(&mut e));
    ao!(on_fc_contas_abrir, |e| abrir_contas(&mut e));
    ao!(on_fc_contas_filtrar, |e| e.mostrar_contas());
    ao!(on_fc_pro_site, |_e, i| if let Some(c) = usize::try_from(i).ok().and_then(|i| CONTAS.get(i)) { win::abrir(&contas::pagina(c)) });

    previa::ligar(ui, &e);

    ao!(on_escolher_pro, |e, i| {
        e.ui().global::<Ponte>().set_pro(i.clamp(0, PROS.len() as i32 - 1));
        e.mostrar_pros();
    });
    ao!(on_pros_filtrar, |e| e.mostrar_pros());
    ao!(on_parte_pro, |e, q| {
        e.mudar_cfg(|c| {
            let p = &mut c.partes;
            match q.as_str() { "mira" => p.mira ^= true, "sens" => p.sens ^= true, "visao" => p.visao ^= true, "video" => p.video ^= true, "tela" => p.resolucao ^= true, _ => {} }
        });
        e.mostrar_pros();
    });
    ao!(on_por_dpi, |e, t| {
        let d = t.trim().parse::<u32>().ok().filter(|d| (100..=32000).contains(d));
        if d.is_some() || t.trim().is_empty() {
            e.mudar_cfg(|c| c.dpi = d);
            e.mostrar_pros();
        }
    });
    // Sensibilidade e mira podem ter mudado no jogo desde a última visita.
    ao!(on_pros_abrir, |e| {
        if e.jogo.as_mut().is_some_and(|j| j.rever_conta()) { e.ler_video(); e.mostrar_video(); }
        e.mostrar_pros();
    });
    ao!(on_usar_pro, |e| {
        if !liberado(&e) { return }
        let Some(j) = e.jogo.clone() else { return };
        let (partes, dpi) = { let c = e.cfg.lock().unwrap(); (c.partes, c.dpi) };
        if partes.sens && dpi.is_none() { e.recado("Escreva o DPI do seu mouse no alto da lista para converter a sensibilidade.", true); return }
        let x = &PROS[(e.ui().global::<Ponte>().get_pro().max(0) as usize).min(PROS.len() - 1)];
        let r = pros::usar(&j, x, partes, dpi.unwrap_or(800));
        e.depois_da_troca(r, &format!("Config de {} pronta para a próxima vez que o CS2 abrir. A sua está guardada.", x.nome));
    });
    ao!(on_voltar_minha, |e| {
        if !liberado(&e) { return }
        let Some(j) = e.jogo.clone() else { return };
        let r = pros::voltar(&j);
        e.depois_da_troca(r, "Sua config voltou como estava.");
    });
    ao!(on_por_codigo, |e, t| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        let altura = e.video.as_ref().and_then(|v| v.valor("defaultresheight")?.parse().ok()).unwrap_or(1080);
        let r = mira::ler(&t, altura);
        p.set_colada_erro(match &r { Err(m) if t.trim().len() >= 25 => *m, _ => "" }.into());
        p.set_colada(r.map(|m| item_mira(&m)).unwrap_or_default());
    });
    ao!(on_usar_codigo, |e| {
        if !liberado(&e) { return }
        let Some(j) = e.jogo.clone() else { return };
        let r = pros::usar_codigo(&j, &e.ui().global::<Ponte>().get_codigo_colado());
        e.depois_da_troca(r, "Mira trocada. Vale na próxima vez que o CS2 abrir.");
    });

    ao!(on_fc_conectar, |e| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        let c = p.get_fc_chave();
        let r = if c.trim().is_empty() && faceit::chave().is_none() { Err("Cole a sua chave primeiro.".into()) } else if c.trim().is_empty() { Ok(()) } else { faceit::guardar_chave(&c) };
        if let Err(m) = r {
            p.set_fc_erro(m.into());
            return;
        }
        p.set_fc_chave("".into()); // não fica à toa na memória da tela
        let nick = p.get_fc_nick_pedido().trim().to_string();
        e.mudar_cfg(|c| c.nick = nick);
        atualizar_faceit(&mut e, true);
    });
    ao!(on_fc_por_modelo, |e, i| { e.mudar_cfg(|c| c.rating = i.clamp(0, 1) as u8); e.mostrar_faceit(); });
    ao!(on_fc_treinar, |e, id| {
        let foco = e.perfil.as_ref().filter(|_| !id.is_empty()).and_then(|f| {
            let l = analise::filtrar(&f.partidas, &e.filtro, win::agora());
            let trecho = if e.escopo == 0 { &l[..l.len().min(10)] } else { &l[..] };
            analise::melhorar(trecho, &l).into_iter().find(|x| x.id == id.as_str())
                .map(|x| treino::Foco { id: x.id, titulo: x.titulo, dica: x.dica.into(), meta: x.meta, desde: win::agora(), antes: x.de, alvo: x.ate })
        });
        e.mudar_cfg(|c| c.foco = foco);
        e.mostrar_faceit();
    });
    ao!(on_fc_abrir, |e, id| abrir_partida(&mut e, id.to_string()));
    ao!(on_fc_fechar, |e| if e.aberta.take().is_some() { e.mostrar_partida() });
    ao!(on_fc_vizinha, |e, passo| {
        let novo = e.perfil.as_ref().zip(e.aberta.as_ref()).and_then(|(f, id)| {
            let l = analise::filtrar(&f.partidas, &e.filtro, win::agora());
            let i = l.iter().position(|x| x.id == *id)? as i32 + passo;
            l.get(usize::try_from(i).ok()?).map(|x| x.id.clone())
        });
        if let Some(id) = novo { abrir_partida(&mut e, id) }
    });
    ao!(on_fc_por_escopo, |e, i| { e.escopo = i; e.mostrar_faceit(); });
    ao!(on_fc_por_medida, |e, i| { e.medida = (i.max(0) as usize).min(analise::MEDIDAS.len() - 1); e.mostrar_faceit(); });
    ao!(on_fc_filtrar, |e, qual, i| {
        let Some(f) = &e.perfil else { return };
        let escolhido = |g: &dyn Fn(&faceit::Partida) -> String| {
            let mut v: Vec<String> = f.partidas.iter().map(g).filter(|x| !x.is_empty()).collect();
            v.sort();
            v.dedup();
            (i > 0).then(|| v.get(i as usize - 1).cloned()).flatten().unwrap_or_default()
        };
        match qual {
            0 => e.filtro.modo = escolhido(&|x| x.modo.clone()),
            1 => e.filtro.mapa = escolhido(&|x| x.mapa.clone()),
            _ => e.filtro.tempo = (i.max(0) as usize).min(analise::TEMPOS.len() - 1),
        }
        e.mostrar_faceit();
    });
    ao!(on_fc_por_comparar, |e, i| { e.comparar = i; e.mostrar_faceit(); });
    ao!(on_fc_procurar, |e, nick| {
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        if nick.trim().is_empty() || p.get_fc_rival_buscando() { return }
        e.comparar = 2;
        p.set_fc_comparar_modo(2);
        if !e.cfg.lock().unwrap().internet {
            p.set_fc_rival_erro("A internet está desligada nas Opções.".into());
            return;
        }
        p.set_fc_rival_erro("".into());
        p.set_fc_rival_buscando(true);
        let nick = nick.to_string();
        em_segundo_plano(move || faceit::buscar_rival(&nick), |e, r| {
            let ui = e.ui();
            let p = ui.global::<Ponte>();
            p.set_fc_rival_buscando(false);
            match r {
                Ok(f) => { e.rival = Some(f); e.mostrar_faceit(); }
                Err(m) => p.set_fc_rival_erro(format!("Não deu certo: {m}.").into()),
            }
        });
    });
    let (linha, inicio, raio) = (e.borrow().linha.clone(), e.borrow().linha_inicio.clone(), e.borrow().raio.clone());
    p.on_in_linha(move |qual, l, a, _| tracar(&inicio.borrow(), qual, l, a).into());
    p.on_fc_raio_forma(move |g, _| hexagono(raio.borrow().iter().map(|v| v * g)).into());
    p.on_fc_grade(|v| hexagono(std::iter::repeat_n(v, 6)).into());
    p.on_fc_linha(move |qual, l, a, _| tracar(&linha.borrow(), qual, l, a).into());
    p.on_numero(|t| primeiro_numero(&t).map_or(0.0, |(_, v, _)| v));
    p.on_como(|t, v| com_numero(&t, v).into());
    ao!(on_fc_atualizar, |e, f| atualizar_faceit(&mut e, f));
    ao!(on_fc_esquecer, |e| {
        let r = faceit::esquecer();
        (e.perfil, e.rival) = (None, None);
        e.pessoas.clear();
        e.pedidos.clear();
        e.mostrar_faceit();
        e.mostrar_foto();
        match r { Ok(()) => e.recado("Chave e dados da FACEIT apagados deste PC.", false), Err(m) => e.recado(&format!("Não consegui apagar a chave: {m}"), true) }
    });
    ao!(on_por_tema, |e, i| {
        let ui = e.ui();
        ui.global::<Tema>().set_nome(i);
        e.mudar_cfg(|c| c.tema = i);
        crate::pintar_titulo(&ui);
    });

    e.borrow_mut().mostrar_tudo();
    medir_cache(&e.borrow());
    e
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grafico_vira_tracado() {
        let p = [vec![0.0, 1.0, 0.5], vec![0.5, 0.5, 0.5]];
        assert_eq!(tracar(&p, 0, 100.0, 40.0), "M 0.0 40.0 C 25.0 40.0 25.0 0.0 50.0 0.0 C 75.0 0.0 75.0 20.0 100.0 20.0 ");
        assert!(tracar(&p, 1, 100.0, 40.0).ends_with("L 100.0 40.0 L 0 40.0 Z") && tracar(&p, 2, 100.0, 40.0).starts_with("M 0.0 20.0"));
        assert_eq!(tracar(&[vec![1.0], vec![]], 0, 100.0, 40.0), "");
        assert_eq!((com_numero("73%", 12.4), com_numero("1.32", 0.5), com_numero("—", 3.0), com_numero("ELO 1374.", 9.0)), ("12%".into(), "0.50".into(), "—".into(), "ELO 9.".into()));
        assert_eq!((primeiro_numero("73.5%").map(|x| x.1), primeiro_numero("1.2.3").is_none(), primeiro_numero("").is_none()), (Some(73.5), true, true));
        assert_eq!((sigla("dust2"), sigla("mirage")), ("D2".into(), "MIR".into()));
    }

    #[test]
    fn textos() {
        assert_eq!((duracao(65), duracao(3725)), ("1:05".into(), "1:02:05".into()));
        assert_eq!(hexagono([1.0; 6].into_iter()), "M 200.0 50.0 L 329.9 125.0 L 329.9 275.0 L 200.0 350.0 L 70.1 275.0 L 70.1 125.0 Z");
        assert_eq!(hexagono(std::iter::empty()), "");
    }
}
