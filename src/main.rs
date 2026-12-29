#![cfg_attr(not(test), windows_subsystem = "windows")]

mod ajustes;
mod analise;
mod anticheat;
#[cfg(feature = "captura")]
mod captura;
mod config;
mod contas;
mod cs2;
mod demo;
mod editor;
mod energia;
mod faceit;
mod medidor;
mod mira;
mod motor;
mod placar;
mod partida;
mod perfis;
mod pros;
mod quadro;
mod rede;
mod sala;
mod sessao;
mod sistema;
mod tela;
mod treino;
mod turbo;
mod visor;
mod vpk;
mod win;

slint::include_modules!();

use config::Config;
use motor::Ordem;
use std::sync::{Arc, Mutex, mpsc};

fn janela(ui: &App) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let h = ui.window().window_handle();
    match h.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get() as _),
        _ => None,
    }
}

pub fn pintar_titulo(ui: &App) {
    if let Some(h) = janela(ui) {
        let t = ui.global::<Tema>();
        let n = |c: slint::Color| (c.red() as u32) << 16 | (c.green() as u32) << 8 | c.blue() as u32;
        win::pintar_titulo(h, n(t.get_fundo()), n(t.get_apoio()), t.get_nome() != 2);
    }
}

fn avisar_visivel(v: bool) {
    tela::com_estado(|e| { let _ = e.ordens.send(Ordem::Visivel(v)); });
}

fn mostrar(ui: &App) {
    let _ = ui.show();
    // A janela só existe para o Windows depois de uma volta do laço de eventos.
    let w = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(10), move || {
        if let Some(ui) = w.upgrade() {
            pintar_titulo(&ui);
            if let Some(h) = janela(&ui) {
                win::trazer_para_frente(h);
            }
            // Só agora a janela sabe a escala do monitor em que abriu.
            ui.global::<Ponte>().set_mv_dpi(ui.window().scale_factor());
            tela::com_estado(|e| e.mostrar_foto());
            avisar_visivel(true);
        }
    });
}

/// Guarda o tamanho para a próxima vez. A posição fica com o Windows: um monitor pode ter saído.
fn lembrar_janela(ui: &App, cfg: &Mutex<Config>) {
    let w = ui.window();
    if w.is_minimized() { return }
    let t = w.size().to_logical(w.scale_factor());
    let mut c = cfg.lock().unwrap();
    let antes = c.janela;
    // Maximizada, o tamanho de antes é o que importa.
    c.janela = Some(if w.is_maximized() { (antes.map_or(1240.0, |a| a.0), antes.map_or(800.0, |a| a.1), true) } else { (t.width, t.height, false) });
    if c.janela != antes { let _ = c.salvar(); }
}

/// Pode ser chamado com o estado em uso: só avisa o motor na próxima volta.
pub fn esconder(ui: &App) {
    let _ = ui.hide();
    slint::Timer::single_shot(Default::default(), || avisar_visivel(false));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tem = |a: &str| args.iter().any(|x| x == a);

    if args.first().is_some_and(|a| a == "--ajudante") {
        // Lado elevado: aplica o que foi pedido e sai, sem janela.
        let Some(pasta) = args.get(1) else { std::process::exit(2) };
        unsafe { std::env::set_var("TAB_DADOS", pasta) };
        let jogo = cs2::localizar();
        let c = ajustes::Contexto {
            cs2_exe: jogo.map(|j| j.exe.to_string_lossy().into()),
            plano_ativo: energia::ativo(),
            planos: energia::planos().into_iter().map(|p| p.id).collect(),
        };
        std::process::exit(ajustes::ajudante(&args[2..], &c));
    }
    #[cfg(feature = "captura")]
    if args.first().is_some_and(|a| a == "--capturar") {
        return captura::rodar(&args[1..]);
    }

    let Some(instancia) = win::Instancia::unica(if tem("--aguardar") { 8000 } else { 0 }) else { return };
    let ui = App::new().expect("não foi possível criar a janela");
    let cfg = Arc::new(Mutex::new(Config::abrir()));
    let (tx, rx) = mpsc::channel();
    let jogo = cs2::localizar();
    let retrato = tela::retrato(jogo.clone());
    let pasta = jogo.as_ref().map(|j| j.pasta.clone());
    let _estado = tela::montar(&ui, cfg.clone(), tx.clone(), jogo, sistema::maquina(), medidor::abrir());

    let motor = {
        let cfg = cfg.clone();
        std::thread::spawn(move || {
            motor::rodar(cfg, rx, pasta, retrato, anticheat::situacao, |ev| {
                let _ = slint::invoke_from_event_loop(move || tela::tratar_evento(ev));
            })
        })
    };

    let bandeja = Bandeja::new().ok();
    if let Some(b) = &bandeja {
        let w = ui.as_weak();
        b.on_mostrar(move || if let Some(u) = w.upgrade() { mostrar(&u) });
        let w = ui.as_weak();
        b.on_jogar(move || if let Some(u) = w.upgrade() { u.global::<Ponte>().invoke_jogar() });
        b.on_sair(|| { let _ = slint::quit_event_loop(); });
        let _ = b.show();
    }
    let (w, c, tem_bandeja) = (ui.as_weak(), cfg.clone(), bandeja.is_some());
    ui.window().on_close_requested(move || {
        if let Some(u) = w.upgrade() { lembrar_janela(&u, &c) }
        if tem_bandeja && c.lock().unwrap().bandeja {
            if let Some(u) = w.upgrade() { esconder(&u) }
        } else {
            let _ = slint::quit_event_loop();
        }
        slint::CloseRequestResponse::HideWindow
    });
    let w = ui.as_weak();
    instancia.ao_chamar(move || { let _ = w.upgrade_in_event_loop(|u| mostrar(&u)); });

    if let Some((l, a, cheia)) = cfg.lock().unwrap().janela.filter(|j| (600.0..8000.0).contains(&j.0) && (400.0..5000.0).contains(&j.1)) {
        ui.window().set_size(slint::LogicalSize::new(l, a));
        ui.window().set_maximized(cheia);
    }
    if !tem("--bandeja") {
        mostrar(&ui);
    }
    let _ = slint::run_event_loop_until_quit();
    // Espera o motor devolver plano de energia e prioridades antes de sair.
    let _ = tx.send(Ordem::Sair);
    let _ = motor.join();
}
