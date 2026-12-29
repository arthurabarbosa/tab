//! Aba Mira: a prévia montada em etapas e o editor. Só a etapa que mudou é refeita, para a
//! imagem acompanhar a barrinha sem atraso.

use super::*;
use crate::{
    editor::{self, Edicao},
    quadro::{self, Atlas, Quadro, Radar, Recorte},
    vpk::{Capturas, Imagem},
    visor::{self, Tela},
};

/// O que precisa ser refeito. Cada etapa parte da anterior.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Desde {
    Cenario = 0,
    Inimigo = 1,
    Arma = 2,
    Hud = 3,
    Mira = 4,
}

/// Fração da imagem inteira que fica guardada para a miniatura de cada mapa.
const MIOLO: f32 = 0.16;

pub struct Visor {
    fonte: i32,
    tela: i32,
    esticado: bool,
    mapa: usize,
    area: usize,
    capturas: Option<Arc<Capturas>>,
    areas: Vec<Vec<String>>,
    /// Centro de cada mapa, com e sem inimigo
    miolos: Vec<[Imagem; 2]>,
    /// Altura do inimigo na primeira área de cada mapa e na que está aberta. Nada: não se desenha
    altos: Vec<Option<f32>>,
    alto: Option<f32>,
    boneco: Option<(Recorte, (f32, f32))>,
    /// Pedido mais recente de imagem: resposta atrasada de outro mapa é ignorada.
    pedido: u64,

    /// Como está no CS2, e como está na tela
    base: Option<Edicao>,
    agora: Option<Edicao>,
    inimigo: bool,
    arma: bool,
    hud: bool,

    /// Tamanhos em pixels da tela: prévia, lupa e miniatura
    tam: (usize, usize),
    lupa: (usize, usize),
    mini: (usize, usize),
    zoom: f32,
    fundo: Option<Imagem>,
    radar: Option<Radar>,
    atlas: Option<Atlas>,
    peca: Option<Recorte>,
    etapas: [Quadro; 4],
    minis: Vec<Quadro>,
}

impl Default for Visor {
    fn default() -> Self {
        Visor {
            fonte: 0, tela: -1, esticado: true, mapa: 0, area: 0, capturas: None, areas: vec![], miolos: vec![], altos: vec![], alto: None, boneco: None, pedido: 0,
            base: None, agora: None, inimigo: true, arma: true, hud: true,
            tam: (0, 0), lupa: (0, 0), mini: (0, 0), zoom: 0.4, fundo: None, radar: None, atlas: None, peca: None, etapas: Default::default(), minis: vec![],
        }
    }
}

fn quadro_img(q: &Quadro) -> slint::Image {
    slint::Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&q.rgb, q.l as u32, q.a as u32))
}

fn miolo(i: &Imagem) -> Imagem {
    let (l, a) = ((i.largura as f32 * MIOLO) as usize, (i.altura as f32 * MIOLO) as usize);
    let (x, y) = ((i.largura as usize - l) / 2, (i.altura as usize - a) / 2);
    Imagem { largura: l as u32, altura: a as u32, rgb: (y..y + a).flat_map(|j| { let k = (j * i.largura as usize + x) * 3; i.rgb[k..k + l * 3].iter().copied() }).collect() }
}

impl Estado {
    fn telas(&self) -> (Vec<(u32, u32)>, (u32, u32)) {
        let n = |k: &str| self.video_salvo.as_ref().and_then(|v| v.valor(k)?.parse::<u32>().ok());
        let minha = (n("defaultres").unwrap_or(1920), n("defaultresheight").unwrap_or(1080));
        // Resoluções do jogo, com a da pessoa primeiro se for diferente das comuns.
        let mut telas: Vec<(u32, u32)> = cs2::OPCOES[0].escolhas.iter().filter_map(|e| { let mut v = e.0.split(',').map(|x| x.parse().ok()); Some((v.next()??, v.next()??)) }).collect();
        if !telas.contains(&minha) { telas.insert(0, minha) }
        (telas, minha)
    }

    pub(super) fn tela_da_previa(&self) -> Tela {
        let (telas, minha) = self.telas();
        let m = self.maquina.tela;
        Tela {
            jogo: telas.get(self.visor.tela.max(0) as usize).copied().unwrap_or(minha),
            monitor: if m.largura > 0 && m.altura > 0 { (m.largura, m.altura) } else { (1920, 1080) },
            esticado: self.visor.esticado,
        }
    }

    /// Lê de novo a config do CS2, sem jogar fora o que a pessoa mexeu e não salvou.
    fn preparar_edicao(&mut self) {
        let mexeu = self.visor.agora.is_some() && self.visor.agora != self.visor.base;
        if mexeu { return }
        let mira = self.jogo.as_ref().and_then(pros::mira_atual).unwrap_or_else(|| PROS[0].mira());
        let e = Edicao::do_jogo(self.jogo.as_ref(), mira);
        (self.visor.base, self.visor.agora, self.visor.fonte) = (Some(e.clone()), Some(e), 0);
    }

    pub fn mostrar_visor(&mut self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let (telas, minha) = self.telas();
        if self.visor.tela < 0 { self.visor.tela = telas.iter().position(|t| *t == minha).unwrap_or(0) as i32 }
        self.visor.tela = self.visor.tela.min(telas.len() as i32 - 1);
        if self.visor.agora.is_none() { self.preparar_edicao() }
        let t = self.tela_da_previa();
        let mut fontes: Vec<SharedString> = vec!["Sua mira".into()];
        fontes.extend(PROS.iter().map(|x| SharedString::from(x.nome)));
        p.set_mv_fontes(trocar(p.get_mv_fontes(), fontes));
        p.set_mv_telas(trocar(p.get_mv_telas(), telas.iter().map(|t| format!("{}×{}", t.0, t.1).into()).collect()));
        p.set_mv_tela(self.visor.tela);
        p.set_mv_4por3((t.jogo.0 * t.monitor.1).abs_diff(t.jogo.1 * t.monitor.0) > t.monitor.0);
        p.set_mv_esticado(t.esticado);
        p.set_mv_monitor_l(t.monitor.0 as f32);
        p.set_mv_dpi(ui.window().scale_factor());
        p.set_mv_mapa(self.visor.mapa as i32);
        p.set_mv_area(self.visor.area as i32);
        p.set_mv_areas(self.visor.areas.get(self.visor.mapa).map_or(0, |a| a.len()) as i32);
        p.set_mv_inimigo(self.visor.inimigo);
        p.set_mv_arma(self.visor.arma);
        p.set_mv_hud(self.visor.hud);
        self.compor(Desde::Cenario);
        self.compor_minis();
        self.mostrar_editor();
    }

    /// Os controles da aba aberta e o que dá para fazer com eles.
    fn mostrar_editor(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let (Some(a), Some(b)) = (&self.visor.agora, &self.visor.base) else { return };
        let grupo = |velho: ModelRc<ItemControle>, aba: i32| { let v: Vec<ItemControle> = a.controles(aba).into_iter().enumerate().map(|(i, c)| {
            // As listas não mudam enquanto o controle é o mesmo: manter o modelo não pisca a paleta.
            let igual = velho.row_data(i).filter(|x| x.id == c.id && x.itens.row_count() == c.itens.len() && x.cores.row_count() == c.cores.len());
            ItemControle {
                id: c.id.into(), tipo: c.tipo as i32, nome: c.nome.into(), dica: c.dica.into(), v: c.v, min: c.min, max: c.max, passo: c.passo, texto: c.texto().into(),
                itens: igual.as_ref().map_or_else(|| modelo(c.itens.iter().map(|x| (*x).into()).collect()), |x| x.itens.clone()),
                cores: igual.as_ref().map_or_else(|| modelo(c.cores.iter().map(|x| slint::Color::from_rgb_u8(x[0], x[1], x[2])).collect()), |x| x.cores.clone()),
            }
        }).collect(); trocar(velho, v) };
        p.set_mv_c_mira(grupo(p.get_mv_c_mira(), 0));
        p.set_mv_c_hud(grupo(p.get_mv_c_hud(), 1));
        p.set_mv_c_arma(grupo(p.get_mv_c_arma(), 2));
        p.set_mv_fonte(self.visor.fonte);
        p.set_mv_mudou(a != b);
        p.set_mv_codigo(a.mira.codigo().into());
    }

    fn com_inimigo_proprio(&self) -> bool {
        self.visor.areas.get(self.visor.mapa).and_then(|a| a.get(self.visor.area)).is_some_and(|n| n.starts_with("mira:"))
    }

    fn compor(&mut self, desde: Desde) {
        let t = self.tela_da_previa();
        let ui = self.ui();
        let v = &mut self.visor;
        let (Some(e), Some(f)) = (&v.agora, &v.fundo) else { return };
        let (l, a) = v.tam;
        if l < 8 || a < 8 { return }
        let boneco = v.boneco.as_ref().filter(|_| v.inimigo).zip(v.alto);
        if desde <= Desde::Cenario { v.etapas[0] = quadro::cenario(f, &t, l, a, v.zoom) }
        if desde <= Desde::Inimigo {
            v.etapas[1] = v.etapas[0].clone();
            if let Some(((r, c), h)) = boneco { v.etapas[1].inimigo(r, *c, h) }
        }
        if desde <= Desde::Arma {
            v.etapas[2] = v.etapas[1].clone();
            if v.arma {
                let r = v.peca.get_or_insert_with(|| visor::arma().unwrap_or_default());
                quadro::arma(&mut v.etapas[2], r, e.visao, e.esquerda);
            }
        }
        if desde <= Desde::Hud {
            v.etapas[3] = v.etapas[2].clone();
            if v.atlas.is_none() { v.atlas = Atlas::abrir() }
            if let Some(m) = v.atlas.as_ref().filter(|_| v.hud) {
                quadro::hud(&mut v.etapas[3], m, &e.hud, v.radar.as_ref(), visor::MAPAS[v.mapa].2);
            }
        }
        let mut q = v.etapas[3].clone();
        quadro::riscar(&mut q, &e.mira, &t, v.zoom);
        let p = ui.global::<Ponte>();
        p.set_mv_quadro(quadro_img(&q));
        if v.lupa.0 > 8 {
            let vezes = (8.0 * p.get_mv_dpi()).round().max(4.0) as usize;
            p.set_mv_lupa(quadro_img(&quadro::lupa(f, boneco.map(|((r, c), h)| (r, *c, h)), &e.mira, &t, v.lupa.0, v.lupa.1, vezes)));
        }
    }

    /// As miniaturas mostram a mira no tamanho real, no centro de cada mapa.
    fn compor_minis(&mut self) {
        let t = self.tela_da_previa();
        let v = &mut self.visor;
        let (l, a) = v.mini;
        if l < 8 || a < 8 { return }
        v.minis = v.miolos.iter().zip(&v.altos).map(|(m, alto)| {
            let mut q = quadro::cenario(&m[!v.inimigo as usize], &t, l, a, MIOLO);
            if let Some(((r, c), h)) = v.boneco.as_ref().filter(|_| v.inimigo).zip(*alto) { q.inimigo(r, *c, h / MIOLO) }
            q
        }).collect();
        self.mostrar_minis();
    }

    fn mostrar_minis(&self) {
        let ui = self.ui();
        let p = ui.global::<Ponte>();
        let Some(e) = &self.visor.agora else { return };
        let t = self.tela_da_previa();
        let v = self.visor.minis.iter().zip(visor::MAPAS).map(|(q, m)| {
            let c = quadro::contraste(e.mira.cor, q);
            let mut q = q.clone();
            quadro::riscar(&mut q, &e.mira, &t, 1.0);
            ItemMapa { nome: faceit::capitular(if m.0 == "cbble" { "cobble" } else { m.0 }).into(), centro: quadro_img(&q), contraste: c }
        }).collect();
        p.set_mv_mapas(trocar(p.get_mv_mapas(), v));
    }

    /// Lê a captura em outro fio e só a mantém enquanto a página está aberta.
    fn buscar_fundo(&mut self) {
        let Some(c) = self.visor.capturas.clone() else { return };
        let Some(nome) = self.visor.areas.get(self.visor.mapa).and_then(|a| a.get(self.visor.area)).cloned() else { return };
        self.visor.pedido += 1;
        let (pedido, mapa, limpa) = (self.visor.pedido, visor::MAPAS[self.visor.mapa].0, !self.visor.inimigo);
        em_segundo_plano(move || {
            let radar = std::thread::scope(|s| {
                let r = s.spawn(|| c.radar(mapa).map(|r| Radar::novo(r.0, r.1, r.2, c.plano(mapa))));
                let mut i = c.imagem(&nome)?;
                if limpa && nome.starts_with("mira:") { quadro::sem_inimigo(mapa, &mut i); }
                let (i, alto) = visor::enquadrar(&nome, i);
                Some((i, alto, r.join().ok().flatten()))
            });
            radar
        }, move |e, r| {
            let Some((i, alto, radar)) = r.filter(|_| e.visor.pedido == pedido) else { return };
            let ui = e.ui();
            let p = ui.global::<Ponte>();
            // A imagem anterior some por cima da nova
            p.set_mv_antes(p.get_mv_quadro());
            (e.visor.fundo, e.visor.alto, e.visor.radar) = (Some(i), alto, radar);
            e.compor(Desde::Cenario);
            p.set_mv_troca(p.get_mv_troca().wrapping_add(1));
        });
    }

    /// Depois de editar: refaz a partir da etapa certa.
    fn editou(&mut self, desde: Desde) {
        self.compor(desde);
        if desde == Desde::Mira { self.mostrar_minis() }
        self.mostrar_editor();
    }
}

type Aberto = (Arc<Capturas>, Vec<Vec<String>>, Vec<([Imagem; 2], Option<f32>)>, Option<(Recorte, (f32, f32))>);

/// Abre o pacote do jogo e o centro de cada mapa. Dois mapas por fio, para não pesar.
fn abrir_mapas(pasta: &std::path::Path) -> Option<Aberto> {
    let c = Capturas::abrir(pasta)?;
    let areas: Vec<Vec<String>> = visor::MAPAS.iter().map(|m| {
        visor::areas_boas(m.0, m.1, c.areas(m.0))
    }).collect();
    let boneco = std::sync::Mutex::new(None);
    let um = |(m, a): (&(&str, &str, (f32, f32, f32)), &Vec<String>)| {
        let vazio = || Imagem { largura: 2, altura: 2, rgb: vec![30; 12] };
        let Some(mut i) = a.first().and_then(|n| c.imagem(n)) else { return ([vazio(), vazio()], None) };
        let alto;
        (i, alto) = visor::enquadrar(&a[0], i);
        let com = miolo(&i);
        if m.0 == "ancient" { *boneco.lock().unwrap() = quadro::recortar_inimigo(&i) }
        if a[0].starts_with("mira:") { quadro::sem_inimigo(m.0, &mut i); }
        ([com, miolo(&i)], alto)
    };
    let pares: Vec<_> = visor::MAPAS.iter().zip(&areas).collect();
    let miolos = std::thread::scope(|s| {
        let fios: Vec<_> = pares.chunks(3).map(|l| { let um = &um; s.spawn(move || l.iter().map(|x| um(*x)).collect::<Vec<_>>()) }).collect();
        fios.into_iter().flat_map(|f| f.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    (miolos.len() == areas.len()).then(|| (Arc::new(c), areas, miolos, boneco.into_inner().ok().flatten()))
}

pub fn ligar(ui: &App, estado: &Rc<RefCell<Estado>>) {
    let p = ui.global::<Ponte>();
    macro_rules! ao {
        ($nome:ident, |$e:ident $(, $arg:ident)*| $corpo:expr) => {{
            let w = Rc::downgrade(estado);
            p.$nome(move |$($arg),*| {
                let Some(x) = w.upgrade() else { return Default::default() };
                #[allow(unused_mut)]
                let mut $e = x.borrow_mut();
                $corpo
            });
        }};
    }

    ao!(on_mv_abrir, |e| {
        e.preparar_edicao();
        e.mostrar_visor();
        if e.visor.capturas.is_some() {
            e.buscar_fundo();
            return;
        }
        let Some(j) = e.jogo.clone() else {
            e.ui().global::<Ponte>().set_mv_estado("Instale o CS2 para ver os mapas".into());
            return;
        };
        e.ui().global::<Ponte>().set_mv_estado("Abrindo os mapas do seu CS2…".into());
        em_segundo_plano(move || abrir_mapas(&j.pasta), |e, r| match r {
            Some((c, a, m, b)) => {
                (e.visor.capturas, e.visor.areas, e.visor.boneco) = (Some(c), a, b);
                (e.visor.miolos, e.visor.altos) = m.into_iter().unzip();
                e.ui().global::<Ponte>().set_mv_estado("".into());
                e.mostrar_visor();
                if e.ui().global::<Ponte>().get_pagina() == 4 { e.buscar_fundo() }
            }
            None => e.ui().global::<Ponte>().set_mv_estado("Não consegui ler as imagens do CS2".into()),
        });
    });
    ao!(on_mv_fechar, |e| {
        // Onze megabytes por mapa: não ficam na memória à toa.
        let v = &mut e.visor;
        v.pedido += 1;
        (v.fundo, v.radar, v.peca, v.etapas) = (None, None, None, Default::default());
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        p.set_mv_quadro(Default::default());
        p.set_mv_antes(Default::default());
    });
    ao!(on_mv_ver, |e, l, a, zoom| {
        let novo = ((l.max(0.0) as usize).min(4096), (a.max(0.0) as usize).min(4096));
        if novo != e.visor.tam || (zoom - e.visor.zoom).abs() > 1e-4 {
            (e.visor.tam, e.visor.zoom) = (novo, zoom.clamp(0.05, 8.0));
            e.compor(Desde::Cenario);
        }
    });
    ao!(on_mv_pequenas, |e, ll, la, ml, ma| {
        let n = |v: f32| (v.max(0.0) as usize).min(1024);
        let (lupa, mini) = ((n(ll), n(la)), (n(ml), n(ma)));
        if lupa != e.visor.lupa { e.visor.lupa = lupa; e.compor(Desde::Mira) }
        if mini != e.visor.mini { e.visor.mini = mini; e.compor_minis() }
    });
    ao!(on_mv_por_fonte, |e, i| {
        e.visor.fonte = i.clamp(0, PROS.len() as i32);
        if e.visor.agora.is_none() { e.preparar_edicao(); e.visor.fonte = i.clamp(0, PROS.len() as i32) }
        // Só a mira troca: o HUD e a arma continuam os da pessoa.
        let m = match e.visor.fonte { 0 => e.visor.base.as_ref().map(|b| b.mira.clone()), n => PROS.get(n as usize - 1).map(|x| x.mira()) };
        if let (Some(a), Some(m)) = (e.visor.agora.as_mut(), m) { a.mira = m }
        e.editou(Desde::Mira);
    });
    ao!(on_mv_por_tela, |e, i| { e.visor.tela = i; e.mostrar_visor(); });
    ao!(on_mv_por_esticado, |e, s| { e.visor.esticado = s; e.mostrar_visor(); });
    ao!(on_mv_mostrar, |e, o_que| {
        match o_que.as_str() {
            "inimigo" => { e.visor.inimigo ^= true; e.compor_minis(); if e.com_inimigo_proprio() { e.buscar_fundo() } else { e.compor(Desde::Inimigo) } }
            "arma" => { e.visor.arma ^= true; e.compor(Desde::Arma) }
            _ => { e.visor.hud ^= true; e.compor(Desde::Hud) }
        }
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        p.set_mv_inimigo(e.visor.inimigo);
        p.set_mv_arma(e.visor.arma);
        p.set_mv_hud(e.visor.hud);
    });
    ao!(on_mv_por_mapa, |e, i| if (i as usize) < e.visor.areas.len() {
        (e.visor.mapa, e.visor.area) = (i as usize, 0);
        let ui = e.ui();
        let p = ui.global::<Ponte>();
        p.set_mv_mapa(i);
        p.set_mv_area(0);
        p.set_mv_areas(e.visor.areas[i as usize].len() as i32);
        e.buscar_fundo();
    });
    ao!(on_mv_outra_area, |e| {
        let n = e.visor.areas.get(e.visor.mapa).map_or(1, |a| a.len().max(1));
        e.visor.area = (e.visor.area + 1) % n;
        e.ui().global::<Ponte>().set_mv_area(e.visor.area as i32);
        e.buscar_fundo();
    });

    ao!(on_mv_mudar, |e, id, v| {
        let grupo = (0..3).find(|g| e.visor.agora.as_ref().is_some_and(|a| a.controles(*g).iter().any(|c| c.id == id.as_str()))).unwrap_or(0);
        if e.visor.agora.as_mut().is_some_and(|a| a.mudar(&id, v)) {
            // Editar o que está escondido não faria sentido.
            if grupo == 1 { e.visor.hud = true }
            if grupo == 2 { e.visor.arma = true }
            let ui = e.ui();
            ui.global::<Ponte>().set_mv_arma(e.visor.arma);
            ui.global::<Ponte>().set_mv_hud(e.visor.hud);
            e.editou([Desde::Mira, Desde::Hud, Desde::Arma][grupo as usize]);
        }
    });
    ao!(on_mv_desfazer, |e| {
        e.visor.agora = e.visor.base.clone();
        e.visor.fonte = 0;
        e.mostrar_editor();
        e.compor(Desde::Arma);
        e.mostrar_minis();
    });
    ao!(on_mv_salvar, |e| {
        if !liberado(&e) { return }
        let (Some(j), Some(a), Some(b)) = (e.jogo.clone(), e.visor.agora.clone(), e.visor.base.clone()) else { return };
        match editor::gravar(&j, &a, &b) {
            Ok(()) => {
                (e.visor.base, e.visor.fonte) = (Some(a), 0);
                e.mostrar_editor();
                e.mostrar_pros();
                e.recado("Salvo no CS2. Vale na próxima vez que o jogo abrir; os arquivos anteriores estão em backups.", false);
            }
            Err(m) => e.recado(&m, true),
        }
    });
    ao!(on_mv_comandos, |e| {
        let (Some(a), Some(b)) = (&e.visor.agora, &e.visor.base) else { return };
        let t = a.comandos(b);
        if win::copiar(&t) { e.recado("Comandos copiados. Abra o console do CS2, cole e aperte Enter: muda na hora, até no meio da partida.", false) }
    });
    p.on_ler_numero(|t| t.trim().replace(',', ".").parse().unwrap_or(f32::NAN));
}
