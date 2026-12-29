//! Ferramenta de desenvolvimento: desenha cada tela num PNG sem abrir janela.
//! `tab --capturar <pasta> [largura altura]`. Lê a máquina de verdade; só as medições são de exemplo.

use crate::{medidor::Medicao, *};
use slint::{
    PhysicalSize, Rgb8Pixel,
    platform::{Platform, PlatformError, WindowAdapter, software_renderer::{MinimalSoftwareWindow, RepaintBufferType}},
};
use std::{cell::RefCell, collections::VecDeque, path::Path, rc::Rc, time::{Duration, Instant}};

type Fila = Arc<Mutex<VecDeque<Box<dyn FnOnce() + Send>>>>;
struct Falsa { janela: Rc<MinimalSoftwareWindow>, inicio: Instant, fila: Fila }
struct Carteiro(Fila);

impl slint::platform::EventLoopProxy for Carteiro {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> { Ok(()) }
    fn invoke_from_event_loop(&self, f: Box<dyn FnOnce() + Send>) -> Result<(), slint::EventLoopError> {
        self.0.lock().unwrap().push_back(f);
        Ok(())
    }
}

impl Platform for Falsa {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> { Ok(self.janela.clone()) }
    fn duration_since_start(&self) -> Duration { self.inicio.elapsed() }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> { Some(Box::new(Carteiro(self.fila.clone()))) }
}

fn exemplo(media: f32, p1: f32, mapa: &str, ajustes: &[&str], video: &str, dias: u64) -> Medicao {
    Medicao {
        quando: win::agora() - dias * 86400, segundos: 2300, mapa: mapa.into(), media, p1, quadros: (media * 2300.0) as u32,
        ajustes: ajustes.iter().map(|s| s.to_string()).collect(), video: video.into(),
    }
}

pub fn rodar(args: &[String]) {
    let pasta = Path::new(args.first().expect("pasta"));
    let n = |i: usize, p: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(p);
    let (l, a) = (n(1, 1240), n(2, 800));
    std::fs::create_dir_all(pasta).unwrap();
    // Dados numa pasta própria, para nunca encostar nos do usuário.
    unsafe { std::env::set_var("TAB_DADOS", pasta.join("dados")) };
    let janela = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let fila = Fila::default();
    slint::platform::set_platform(Box::new(Falsa { janela: janela.clone(), inicio: Instant::now(), fila: fila.clone() })).unwrap();
    let ui = App::new().unwrap();
    let (tx, _rx) = mpsc::channel();
    let video = "Sombras=Baixa;Suavização=MSAA 2×";
    let mut med = vec![
        exemplo(229.0, 118.0, "ancient", &["usb"], "Sombras=Alta;Suavização=MSAA 2×", 3),
        exemplo(241.0, 127.0, "nuke", &["usb"], video, 2),
        exemplo(275.0, 164.0, "mirage", &["usb", "gravacao", "pcie"], video, 0),
    ];
    for i in 0..9 {
        med.insert(0, exemplo(215.0 + (i * 37 % 60) as f32, 105.0 + (i * 23 % 40) as f32, "inferno", &["usb"], video, 4 + i));
    }
    let estado = tela::montar(&ui, Arc::new(Mutex::new(Config::default())), tx, cs2::localizar(), sistema::maquina(), med);
    janela.set_size(PhysicalSize::new(l, a));
    ui.show().unwrap();
    let mut sensor = sistema::Sensor::novo();

    let andar = |ms: u64| {
        let fim = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < fim {
            loop {
                let f = fila.lock().unwrap().pop_front();
                match f { Some(f) => f(), None => break }
            }
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(8));
        }
    };
    let custo = RefCell::new(vec![]);
    let foto = |nome: &str| {
        andar(if ui.global::<Tema>().get_anima() { 40 } else { 140 });
        let mut b = vec![Rgb8Pixel::default(); (l * a) as usize];
        janela.request_redraw();
        let t = Instant::now();
        janela.draw_if_needed(|r| { r.render(&mut b, l as usize); });
        custo.borrow_mut().push(format!("{nome}: {:.1} ms", t.elapsed().as_secs_f32() * 1000.0));
        let f = std::fs::File::create(pasta.join(format!("{nome}.png"))).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), l, a);
        e.set_color(png::ColorType::Rgb);
        let bytes: Vec<u8> = b.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        e.write_header().unwrap().write_image_data(&bytes).unwrap();
    };
    let p = ui.global::<Ponte>();
    andar(300);
    estado.borrow().mostrar_uso(sensor.ler());
    ui.global::<Tema>().set_movimento(0);
    let so = std::env::var("TAB_SO").unwrap_or_default();
    let quer = |q: &str| so.is_empty() || so == q;
    let real = std::env::var("TAB_PERFIL").ok().and_then(|a| serde_json::from_slice::<faceit::Perfil>(&std::fs::read(a).ok()?).ok());
    let demo = || faceit::Perfil { id: "x".into(), nick: "exemplo".into(), nivel: 8, elo: 1712, partidas: faceit::exemplo(60), lido: win::agora(), ..Default::default() };
    let por = |f: Option<faceit::Perfil>| { let mut e = estado.borrow_mut(); e.perfil = f; e.mostrar_faceit(); };
    use slint::Model;

    if quer("inicio") {
        andar(900);
        foto("0-inicio-sem-conta");
        por(Some(real.clone().unwrap_or_else(demo)));
        andar(1500);
        foto("0-inicio");
    }
    por(Some(demo()));
    if quer("otimiza") {
        p.set_pagina(1);
        foto("1-otimiza");
        p.invoke_ver_perfil(2);
        ui.set_aba_ajustes(1);
        foto("1-otimiza-lista");
        let id = p.get_ajustes().row_data(1).unwrap().id;
        p.invoke_querer(id);
        foto("1-otimiza-pendente");
        p.invoke_descartar();
        ui.set_aba_ajustes(2);
        foto("1-otimiza-historico");
        ui.set_aba_ajustes(0);
        // O que só aparece quando há problema no PC
        p.set_contra(slint::ModelRc::new(slint::VecModel::from(vec![Checagem { nome: "Steam gravando as partidas".into(), texto: "Gravar em segundo plano tirou 6% do FPS médio.".into(), acao: "Abrir a Steam".into(), ..Default::default() }])));
        foto("1-otimiza-contra");
        p.invoke_rever();
        p.set_pagina(2);
        foto("2-video");
        p.invoke_por_predef(3);
        foto("2-video-mudou");
        p.invoke_desfazer_video();
        for (i, n) in ["inicializacao", "comandos", "cache"].iter().enumerate() { ui.set_aba_cs2(i as i32 + 1); foto(&format!("2-video-{n}")); }
        ui.set_aba_cs2(0);
        p.set_pagina(3);
        foto("3-pros");
        p.set_pros_busca("furia".into());
        p.set_pros_modo(1);
        p.invoke_pros_filtrar();
        foto("3-pros-busca");
        p.set_pros_busca("".into());
        p.set_pros_modo(0);
        p.invoke_pros_filtrar();
        p.set_pagina(6);
        for i in 0..6 { ui.set_aba_opcoes(i); foto(&format!("6-opcoes{i}")); }
        ui.set_aba_opcoes(0);
        for (i, n) in [(1, "grafite"), (2, "claro")] {
            ui.global::<Tema>().set_nome(i);
            for (pg, t) in [(1, "otimiza"), (2, "video"), (3, "pros"), (6, "opcoes")] { p.set_pagina(pg); foto(&format!("t-{n}-{t}")); }
        }
        ui.global::<Tema>().set_nome(0);
        ui.global::<Tema>().set_nomes(true);
        p.set_pagina(1);
        foto("t-nomes");
        ui.global::<Tema>().set_nomes(false);
    }
    if quer("mira") {
        p.set_pagina(4);
        foto("4-mira");
        for _ in 0..100 { andar(100); if p.get_mv_estado().is_empty() { break } }
        andar(1500);
        foto("4-mira");
        for (i, n) in [(2, "inferno"), (6, "overpass"), (0, "mirage")] { p.invoke_mv_por_mapa(i); andar(2500); foto(&format!("4-mapa-{n}")); }
        p.invoke_mv_mostrar("inimigo".into());
        andar(1200);
        foto("4-mira-sem-inimigo");
        // Toda opção do HUD precisa mudar alguma coisa na prévia.
        let quadro = || p.get_mv_quadro().to_rgb8().map(|b| b.as_bytes().to_vec()).unwrap_or_default();
        for (id, v) in [("radar-gira", 0.0), ("radar-centro", 1.0), ("radar-soma", 0.0), ("radar-desfoca", 0.0), ("radar-quadrado", 1.0), ("radar-fundo", 0.2), ("radar-zoom", 0.8), ("radar-tam", 1.3), ("hud-cor", 6.0), ("hud-escala", 0.9), ("zona-x", 0.8), ("zona-y", 0.85)] {
            p.invoke_mv_desfazer();
            let antes = quadro();
            let ja = p.get_mv_c_hud().iter().find(|c| c.id == id).unwrap().v;
            p.invoke_mv_mudar(id.into(), if (ja - v).abs() < 0.01 { 1.0 - v } else { v });
            let n = antes.iter().zip(quadro()).filter(|(a, b)| a.abs_diff(*b) > 4).count();
            println!("{id}: {n} bytes mudaram");
            assert!(n > 300, "{id} não muda a prévia");
            if id.starts_with("radar") { foto(&format!("4-{id}")) }
        }
        p.invoke_mv_desfazer();
        p.invoke_mv_mostrar("inimigo".into());
        p.invoke_mv_mudar("mao".into(), 1.0);
        p.set_mv_modo(1);
        p.invoke_mv_por_mapa(6);
        andar(1500);
        foto("4-mira-real");
        foto("4-mira-real");
        p.set_mv_modo(2);
        foto("4-mira-lupa");
        p.set_mv_modo(0);
        foto("4-mira-volta");
        let t = Instant::now();
        for i in 0..20 { p.invoke_mv_mudar("tamanho".into(), i as f32) }
        let mira = t.elapsed() / 20;
        let t = Instant::now();
        for i in 0..20 { p.invoke_mv_mudar("hud-escala".into(), 0.9 + i as f32 * 0.01) }
        let hud = t.elapsed() / 20;
        let t = Instant::now();
        for i in 0..20 { p.invoke_mv_mudar("arma-x".into(), i as f32 * 0.1) }
        println!("por passo: mira {mira:?}, hud {hud:?}, arma {:?}", t.elapsed() / 20);
        p.invoke_mv_desfazer();
    }
    if quer("faceit") {
        p.set_pagina(5);
        foto("5-faceit");
        for (i, n) in ["partidas", "mira", "mapas", "comparar"].iter().enumerate() { ui.set_aba_faceit(i as i32 + 1); foto(&format!("5-faceit-{n}")); }
        ui.set_aba_faceit(5);
        foto("5-pros-vazio");
        andar(1200);
        foto("5-pros");
        p.set_fc_contas_busca("fal".into()); p.invoke_fc_contas_filtrar(); andar(600); foto("5-pros-busca");
        assert_eq!(p.get_fc_contas().row_count(), 2);
        p.set_fc_contas_busca("".into()); p.invoke_fc_contas_filtrar();
        ui.set_aba_faceit(0);
        let abrir = |i: usize| { let id = p.get_fc_jogos().row_data(i).unwrap().id; p.invoke_fc_abrir(id); andar(2600); };
        { // Fotos, selos e assinaturas
            let mut e = estado.borrow_mut();
            let ids = e.perfil.as_ref().unwrap().partidas[2].detalhe.as_ref().unwrap().times.iter().flat_map(|t| &t.jogadores).map(|j| j.id.clone()).collect();
            e.pessoas_de_exemplo(ids);
        }
        p.invoke_fc_por_modelo(0);
        abrir(2);
        foto("5-partida-0"); andar(2000); foto("5-partida");
        if let Some(r) = &real { por(Some(r.clone())); abrir(0); foto("5-partida-real"); por(Some(demo())); }
        p.invoke_fc_fechar();
        por(None);
        foto("5-conectar");
        por(Some(demo()));
    }
    if quer("uso") {
        // Uso de verdade: mouse e teclado chegando pela janela.
        use slint::platform::{Key, PointerEventButton, WindowEvent as W};
        let solta = |x: f32, y: f32, aperta: bool| {
            let position = slint::LogicalPosition::new(x, y);
            janela.window().dispatch_event(W::PointerMoved { position });
            janela.window().dispatch_event(if aperta { W::PointerPressed { position, button: PointerEventButton::Left } } else { W::PointerReleased { position, button: PointerEventButton::Left } });
        };
        let clique = |x: f32, y: f32| { solta(x, y, true); solta(x, y, false); andar(80); };
        let tecla = |t: slint::SharedString| {
            janela.window().dispatch_event(W::KeyPressed { text: t.clone() });
            janela.window().dispatch_event(W::KeyReleased { text: t });
            andar(60);
        };
        janela.window().dispatch_event(W::WindowActiveChanged(true));
        p.set_pagina(0);
        foto("u-0");
        for (i, y) in [100.0, 147.0, 194.0, 241.0, 288.0, 335.0].iter().enumerate() { clique(36.0, *y); assert_eq!(p.get_pagina(), i as i32, "a lateral não respondeu"); }
        janela.window().dispatch_event(W::KeyPressed { text: Key::Control.into() });
        tecla("2".into());
        janela.window().dispatch_event(W::KeyReleased { text: Key::Control.into() });
        assert_eq!(p.get_pagina(), 1, "Ctrl+2 deveria abrir Otimização");
        p.set_pagina(5);
        let id = p.get_fc_jogos().row_data(0).unwrap().id;
        p.invoke_fc_abrir(id);
        foto("u-partida"); andar(1500); foto("u-partida");
        tecla(Key::Escape.into());
        assert!(!p.get_fc_aberta(), "Esc não fechou a partida");
        if (l, a) == (1240, 800) {
            p.set_pagina(3);
            foto("u-pros");
            clique(400.0, 180.0 + 58.0 + 30.0);
            foto("u-pros-aberto");
            p.set_pagina(2);
            foto("u-video");
            clique(445.0, 251.0); // Suavização
            foto("u-video-custos");
            tecla(Key::Escape.into());
            p.invoke_ver_perfil(3);
            ui.set_aba_ajustes(1);
            p.set_pagina(1);
            foto("u-lista");
            clique(700.0, 154.0);
            foto("u-lista-aberta");
            ui.set_aba_ajustes(0);
            // Animações quadro a quadro: a página sai antes de a outra entrar
            ui.global::<Tema>().set_movimento(2);
            andar(1500);
            for (pg, n) in [(1, "otimiza"), (5, "faceit"), (0, "inicio")] {
                p.set_pagina(pg);
                for i in 0..6 { foto(&format!("z-{n}{i}")); andar(70); }
                andar(1500);
                foto(&format!("z-{n}-fim"));
            }
            ui.global::<Tema>().set_movimento(0);
        }
    }
    std::fs::write(pasta.join("custo.txt"), custo.borrow().join("\n")).unwrap();
}
