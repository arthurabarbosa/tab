//! Camada fina sobre a API do Windows. Todo `unsafe` de uso geral mora aqui.

use serde::{Deserialize, Serialize};
use std::{ffi::c_void, mem, os::windows::process::CommandExt, path::PathBuf, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{
        Diagnostics::ToolHelp::*, Registry::*, SystemInformation::*, Threading::*,
    },
    UI::{Accessibility::STICKYKEYS, Shell::*, WindowsAndMessaging::*},
};

pub const SEM_JANELA: u32 = 0x0800_0000;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn de_wide(b: &[u16]) -> String {
    let fim = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..fim])
}

pub fn erro(cod: u32) -> String {
    match cod {
        ERROR_ACCESS_DENIED => "precisa de administrador".into(),
        _ => std::io::Error::from_raw_os_error(cod as i32).to_string(),
    }
}

// ---------------------------------------------------------------- registro

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Raiz {
    Usuario,
    Maquina,
}

/// Um valor do registro. `Ausente` é informação: desfazer pode significar apagar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Valor {
    Ausente,
    Num(u32),
    Texto(String),
}

fn hkey(r: Raiz) -> HKEY {
    match r {
        Raiz::Usuario => HKEY_CURRENT_USER,
        Raiz::Maquina => HKEY_LOCAL_MACHINE,
    }
}

pub fn reg_ler(raiz: Raiz, caminho: &str, nome: &str) -> Valor {
    let (c, n) = (wide(caminho), wide(nome));
    unsafe {
        let mut tipo = 0;
        let mut tam = 0u32;
        let f = RRF_RT_REG_DWORD | RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        if RegGetValueW(hkey(raiz), c.as_ptr(), n.as_ptr(), f, &mut tipo, ptr::null_mut(), &mut tam) != 0 {
            return Valor::Ausente;
        }
        let mut buf = vec![0u16; tam as usize / 2 + 2];
        tam = (buf.len() * 2) as u32;
        if RegGetValueW(hkey(raiz), c.as_ptr(), n.as_ptr(), f, &mut tipo, buf.as_mut_ptr() as _, &mut tam) != 0 {
            return Valor::Ausente;
        }
        match tipo {
            REG_DWORD => Valor::Num(buf[0] as u32 | (buf[1] as u32) << 16),
            _ => Valor::Texto(de_wide(&buf)),
        }
    }
}

pub fn reg_num(raiz: Raiz, caminho: &str, nome: &str) -> Option<u32> {
    match reg_ler(raiz, caminho, nome) {
        Valor::Num(n) => Some(n),
        _ => None,
    }
}

pub fn reg_texto(raiz: Raiz, caminho: &str, nome: &str) -> Option<String> {
    match reg_ler(raiz, caminho, nome) {
        Valor::Texto(t) => Some(t),
        _ => None,
    }
}

pub fn reg_gravar(raiz: Raiz, caminho: &str, nome: &str, valor: &Valor) -> Result<(), String> {
    let (c, n) = (wide(caminho), wide(nome));
    let r = unsafe {
        match valor {
            Valor::Num(v) => RegSetKeyValueW(hkey(raiz), c.as_ptr(), n.as_ptr(), REG_DWORD, v as *const u32 as _, 4),
            Valor::Texto(t) => {
                let t = wide(t);
                RegSetKeyValueW(hkey(raiz), c.as_ptr(), n.as_ptr(), REG_SZ, t.as_ptr() as _, (t.len() * 2) as u32)
            }
            Valor::Ausente => match RegDeleteKeyValueW(hkey(raiz), c.as_ptr(), n.as_ptr()) {
                ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => 0,
                r => r,
            },
        }
    };
    if r == 0 { Ok(()) } else { Err(erro(r)) }
}

// --------------------------------------------------------------- processos

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub nome: String,
}

pub fn processos() -> Vec<Proc> {
    let mut v = Vec::with_capacity(256);
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return v;
        }
        let mut e: PROCESSENTRY32W = mem::zeroed();
        e.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(h, &mut e);
        while ok != 0 {
            v.push(Proc { pid: e.th32ProcessID, nome: de_wide(&e.szExeFile).to_lowercase() });
            ok = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
    }
    v
}

pub fn pid_de(nome: &str) -> Option<u32> {
    processos().into_iter().find(|p| p.nome == nome).map(|p| p.pid)
}

/// Handle que se fecha sozinho.
pub struct Alca(pub HANDLE);
impl Drop for Alca {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn abrir_processo(pid: u32, acesso: u32) -> Option<Alca> {
    let h = unsafe { OpenProcess(acesso, 0, pid) };
    (!h.is_null()).then_some(Alca(h))
}

/// Quando o processo nasceu. Com o PID, identifica um processo mesmo se o número for reciclado.
pub fn nascimento(pid: u32) -> Option<u64> {
    let h = abrir_processo(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    unsafe {
        let mut t: [FILETIME; 4] = mem::zeroed();
        let [a, b, c, d] = &mut t;
        (GetProcessTimes(h.0, a, b, c, d) != 0)
            .then(|| (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64)
    }
}

/// Liga ou desliga o modo de eficiência (o mesmo do Gerenciador de Tarefas).
pub fn eficiencia(pid: u32, ligar: bool, prioridade: u32) -> bool {
    let Some(h) = abrir_processo(pid, PROCESS_SET_INFORMATION) else { return false };
    let e = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if ligar { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if ligar { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    unsafe {
        let a = SetPriorityClass(h.0, prioridade);
        let b = SetProcessInformation(h.0, ProcessPowerThrottling, &e as *const _ as _, mem::size_of_val(&e) as u32);
        a != 0 && b != 0
    }
}

pub fn prioridade(pid: u32) -> Option<u32> {
    let h = abrir_processo(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let p = unsafe { GetPriorityClass(h.0) };
    (p != 0).then_some(p)
}

/// Pede para fechar, como clicar no X. Nunca mata o processo.
pub fn pedir_fechamento(pid: u32) {
    unsafe extern "system" fn cb(h: HWND, alvo: LPARAM) -> i32 {
        let mut p = 0;
        unsafe {
            GetWindowThreadProcessId(h, &mut p);
            if p == alvo as u32 && IsWindowVisible(h) != 0 {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    unsafe { EnumWindows(Some(cb), pid as LPARAM) };
}

// --------------------------------------------------------------- elevação

pub fn elevado() -> bool {
    use windows_sys::Win32::Security::*;
    unsafe {
        let mut t = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 {
            return false;
        }
        let t = Alca(t);
        let mut e: TOKEN_ELEVATION = mem::zeroed();
        let mut n = 0;
        GetTokenInformation(t.0, TokenElevation, &mut e as *mut _ as _, mem::size_of_val(&e) as u32, &mut n) != 0
            && e.TokenIsElevated != 0
    }
}

/// Roda este mesmo executável como administrador. Mostra o aviso do Windows uma vez.
/// Com `esperar`, volta só depois que ele terminar.
pub fn rodar_elevado(args: &str, esperar: bool) -> Result<(), String> {
    let exe = wide(&std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy());
    let (verbo, args) = (wide("runas"), wide(args));
    unsafe {
        let mut i: SHELLEXECUTEINFOW = mem::zeroed();
        i.cbSize = mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS;
        i.lpVerb = verbo.as_ptr();
        i.lpFile = exe.as_ptr();
        i.lpParameters = args.as_ptr();
        i.nShow = if esperar { SW_HIDE } else { SW_SHOWNORMAL };
        if ShellExecuteExW(&mut i) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => "você cancelou o pedido de administrador".into(),
                e => erro(e),
            });
        }
        if !i.hProcess.is_null() {
            let h = Alca(i.hProcess);
            if esperar {
                WaitForSingleObject(h.0, 60_000);
                let mut cod = 0;
                GetExitCodeProcess(h.0, &mut cod);
                if cod != 0 {
                    return Err(format!("o ajudante terminou com o código {cod}"));
                }
            }
        }
    }
    Ok(())
}

/// Abre um link, pasta ou `ms-settings:` no programa padrão.
pub fn abrir(alvo: &str) {
    let (v, a) = (wide("open"), wide(alvo));
    unsafe { ShellExecuteW(ptr::null_mut(), v.as_ptr(), a.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL) };
}

pub fn comando(exe: &str) -> std::process::Command {
    let mut c = std::process::Command::new(exe);
    c.creation_flags(SEM_JANELA);
    c
}

// ---------------------------------------------------------------- sistema

pub fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Data e hora locais: (ano, mês, dia, hora, minuto).
pub fn data_local(unix: u64) -> (u16, u16, u16, u16, u16) {
    use windows_sys::Win32::System::Time::*;
    let ft = (unix + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    unsafe {
        let (mut utc, mut loc) = (mem::zeroed(), mem::zeroed());
        FileTimeToSystemTime(&ft, &mut utc);
        SystemTimeToTzSpecificLocalTime(ptr::null(), &utc, &mut loc);
        (loc.wYear, loc.wMonth, loc.wDay, loc.wHour, loc.wMinute)
    }
}

/// Data local para segundos desde 1970.
pub fn unix_local(ano: i64, mes: i64, dia: i64, h: i64, m: i64, s: i64) -> Option<u64> {
    use windows_sys::Win32::System::Time::*;
    let l = SYSTEMTIME { wYear: ano as u16, wMonth: mes as u16, wDayOfWeek: 0, wDay: dia as u16, wHour: h as u16, wMinute: m as u16, wSecond: s as u16, wMilliseconds: 0 };
    unsafe {
        let (mut u, mut f) = (mem::zeroed(), mem::zeroed());
        (TzSpecificLocalTimeToSystemTime(ptr::null(), &l, &mut u) != 0 && SystemTimeToFileTime(&u, &mut f) != 0)
            .then(|| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000_000 - 11_644_473_600)
    }
}

pub fn e_notebook() -> bool {
    use windows_sys::Win32::System::Power::*;
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = mem::zeroed();
        // 128 = sem bateria, 255 = o Windows não sabe
        GetSystemPowerStatus(&mut s) != 0 && s.BatteryFlag & 128 == 0
    }
}

pub fn memoria() -> (u64, u64) {
    unsafe {
        let mut m: MEMORYSTATUSEX = mem::zeroed();
        m.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
    }
}

/// Tempos acumulados da CPU: (ocioso, total).
pub fn tempos_cpu() -> (u64, u64) {
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    unsafe {
        let mut t: [FILETIME; 3] = mem::zeroed();
        let [a, b, c] = &mut t;
        GetSystemTimes(a, b, c);
        (n(t[0]), n(t[1]) + n(t[2]))
    }
}

/// (livre, total) em bytes.
pub fn espaco(pasta: &str) -> Option<(u64, u64)> {
    let p = wide(pasta);
    let (mut livre, mut total) = (0, 0);
    (unsafe { GetDiskFreeSpaceExW(p.as_ptr(), &mut livre, &mut total, ptr::null_mut()) } != 0).then_some((livre, total))
}

/// `Some(true)` se o disco da letra não tem partes móveis.
pub fn e_ssd(letra: char) -> Option<bool> {
    use windows_sys::Win32::System::{IO::DeviceIoControl, Ioctl::*};
    let p = wide(&format!("\\\\.\\{letra}:"));
    unsafe {
        let h = CreateFileW(p.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let h = Alca(h);
        let q = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut d: DEVICE_SEEK_PENALTY_DESCRIPTOR = mem::zeroed();
        let mut n = 0;
        let ok = DeviceIoControl(
            h.0, IOCTL_STORAGE_QUERY_PROPERTY,
            &q as *const _ as _, mem::size_of_val(&q) as u32,
            &mut d as *mut _ as _, mem::size_of_val(&d) as u32,
            &mut n, ptr::null_mut(),
        );
        (ok != 0).then_some(!d.IncursSeekPenalty)
    }
}

/// Tabela SMBIOS crua, de onde sai a velocidade real da memória.
pub fn smbios() -> Vec<u8> {
    unsafe {
        let n = GetSystemFirmwareTable(0x5253_4D42, 0, ptr::null_mut(), 0);
        let mut b = vec![0u8; n as usize];
        GetSystemFirmwareTable(0x5253_4D42, 0, b.as_mut_ptr(), n);
        b
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tela {
    pub largura: u32,
    pub altura: u32,
    pub hz: u32,
    pub hz_max: u32,
}

/// Monitor principal: modo atual e a maior taxa que ele aceita nessa resolução.
pub fn tela() -> Tela {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let mut m: DEVMODEW = mem::zeroed();
        m.dmSize = mem::size_of::<DEVMODEW>() as u16;
        EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut m);
        let mut t = Tela { largura: m.dmPelsWidth, altura: m.dmPelsHeight, hz: m.dmDisplayFrequency, hz_max: m.dmDisplayFrequency };
        let mut i = 0;
        while EnumDisplaySettingsW(ptr::null(), i, &mut m) != 0 {
            if m.dmPelsWidth == t.largura && m.dmPelsHeight == t.altura {
                t.hz_max = t.hz_max.max(m.dmDisplayFrequency);
            }
            i += 1;
        }
        t
    }
}

// ----------------------------------------------- avisar o Windows na hora

/// Relê do registro e aplica a aceleração do mouse sem precisar sair da conta.
pub fn aplicar_mouse() {
    let l = |n: &str| reg_texto(Raiz::Usuario, "Control Panel\\Mouse", n).and_then(|t| t.parse().ok()).unwrap_or(0i32);
    let mut v = [l("MouseThreshold1"), l("MouseThreshold2"), l("MouseSpeed")];
    unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, v.as_mut_ptr() as *mut c_void, SPIF_SENDCHANGE) };
}

/// Quanto custa ler o relógio, em nanossegundos. Pelo processador são dezenas; quando o Windows
/// foi forçado a usar o relógio da placa-mãe, a Microsoft fala em 800 a 1000.
pub fn custo_do_relogio() -> f32 {
    let volta = || { let i = std::time::Instant::now(); let mut t = 0i64; for _ in 0..4000 { unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut t) }; std::hint::black_box(t); } i.elapsed().as_nanos() as f32 / 4000.0 };
    // A menor de cinco: o resto é o Windows dando a vez a outro programa.
    (0..5).map(|_| volta()).fold(f32::MAX, f32::min)
}

/// Compilação e revisão do Windows: (26100, 4351).
pub fn versao() -> (u32, u32) {
    let nt = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    (reg_texto(Raiz::Maquina, nt, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0), reg_num(Raiz::Maquina, nt, "UBR").unwrap_or(0))
}

pub fn aplicar_animacao() {
    let v = reg_texto(Raiz::Usuario, "Control Panel\\Desktop\\WindowMetrics", "MinAnimate").and_then(|t| t.parse().ok()).unwrap_or(1);
    let mut a = ANIMATIONINFO { cbSize: mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: v };
    unsafe { SystemParametersInfoW(SPI_SETANIMATION, a.cbSize, &mut a as *mut _ as _, SPIF_SENDCHANGE) };
}

/// Pasta de downloads da pessoa, onde quer que ela esteja.
pub fn downloads() -> Option<PathBuf> {
    let mut p: *mut u16 = ptr::null_mut();
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, ptr::null_mut(), &mut p) == 0 && !p.is_null();
        let r = ok.then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))) });
        windows_sys::Win32::System::Com::CoTaskMemFree(p as _);
        r
    }
}

pub fn aplicar_teclas_aderencia() {
    let f = reg_texto(Raiz::Usuario, "Control Panel\\Accessibility\\StickyKeys", "Flags").and_then(|t| t.parse().ok());
    let mut s = STICKYKEYS { cbSize: mem::size_of::<STICKYKEYS>() as u32, dwFlags: f.unwrap_or(510) };
    unsafe { SystemParametersInfoW(SPI_SETSTICKYKEYS, s.cbSize, &mut s as *mut _ as _, SPIF_SENDCHANGE) };
}

pub fn pasta_dados() -> PathBuf {
    if cfg!(test) {
        // Testes nunca encostam nos dados de verdade.
        return std::env::temp_dir().join(format!("tab-teste-{}", std::process::id()));
    }
    if let Some(p) = std::env::var_os("TAB_DADOS") {
        return p.into();
    }
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("tab")
}

/// Grava num arquivo temporário e troca de nome: queda de energia não deixa arquivo pela metade.
pub fn gravar_atomico(caminho: &std::path::Path, conteudo: &[u8]) -> Result<(), String> {
    if let Some(p) = caminho.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut tmp = caminho.as_os_str().to_owned();
    tmp.push(".novo");
    std::fs::write(&tmp, conteudo).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, caminho).map_err(|e| e.to_string())
}

pub fn ler_json<T: serde::de::DeserializeOwned>(nome: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(pasta_dados().join(nome)).ok()?).ok()
}

pub fn gravar_json<T: Serialize>(nome: &str, v: &T) -> Result<(), String> {
    gravar_atomico(&pasta_dados().join(nome), &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?)
}

// ----------------------------------------------------- janela e instância

pub fn copiar(texto: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    const TEXTO_UNICODE: u32 = 13;
    let t = wide(texto);
    unsafe {
        if OpenClipboard(ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        let p = GlobalLock(g) as *mut u16;
        let mut ok = false;
        if !p.is_null() {
            ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
            GlobalUnlock(g);
            // A partir daqui a memória é do Windows.
            ok = !SetClipboardData(TEXTO_UNICODE, g).is_null();
        }
        CloseClipboard();
        ok
    }
}

/// Barra de título na cor do app. `cor` em 0xRRGGBB.
pub fn pintar_titulo(h: HWND, cor: u32, texto: u32, escuro: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let bgr = |c: u32| (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF;
    for (a, v) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, escuro as u32),
        (DWMWA_CAPTION_COLOR, bgr(cor)),
        (DWMWA_TEXT_COLOR, bgr(texto)),
    ] {
        unsafe { DwmSetWindowAttribute(h, a as _, &v as *const u32 as _, 4) };
    }
}

pub fn trazer_para_frente(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

/// Garante um tab só. Quem chega depois acorda o primeiro e sai.
pub struct Instancia {
    _trava: Alca,
    sinal: Alca,
}

impl Instancia {
    pub fn unica(esperar_ms: u32) -> Option<Instancia> {
        use windows_sys::Win32::Security::{Authorization::*, SECURITY_ATTRIBUTES};
        unsafe {
            // Usuário da sessão e nível médio: sem isso, um tab aberto como administrador
            // não poderia ser chamado de volta por um clique comum no ícone.
            let mut s = SECURITY_ATTRIBUTES { nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: ptr::null_mut(), bInheritHandle: 0 };
            ConvertStringSecurityDescriptorToSecurityDescriptorW(wide("D:(A;;GA;;;IU)(A;;GA;;;BA)(A;;GA;;;SY)S:(ML;;NW;;;ME)").as_ptr(), 1, &mut s.lpSecurityDescriptor, ptr::null_mut());
            let sinal = Alca(CreateEventW(&s, 0, 0, wide("tab-mostrar").as_ptr()));
            let trava = Alca(CreateMutexW(&s, 0, wide("tab-instancia").as_ptr()));
            LocalFree(s.lpSecurityDescriptor);
            match WaitForSingleObject(trava.0, esperar_ms) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Instancia { _trava: trava, sinal }),
                _ => {
                    SetEvent(sinal.0);
                    None
                }
            }
        }
    }

    /// Chama `f` sempre que outra instância tentar abrir.
    pub fn ao_chamar(&self, f: impl Fn() + Send + 'static) {
        let h = self.sinal.0 as usize;
        std::thread::spawn(move || {
            while unsafe { WaitForSingleObject(h as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
                f();
            }
        });
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn inicia_com_windows() -> bool {
    reg_ler(Raiz::Usuario, RUN, "tab") != Valor::Ausente
}

pub fn iniciar_com_windows(sim: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let v = if sim { Valor::Texto(format!("\"{}\" --bandeja", exe.display())) } else { Valor::Ausente };
    reg_gravar(Raiz::Usuario, RUN, "tab", &v)
}

// ----------------------------------------------------------------- segredo

/// Cifra com a conta do Windows (DPAPI): copiar o arquivo para outro PC não adianta.
fn dpapi(dados: &[u8], cifrar: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::*;
    let ent = CRYPT_INTEGER_BLOB { cbData: dados.len() as u32, pbData: dados.as_ptr() as *mut u8 };
    unsafe {
        let mut sai: CRYPT_INTEGER_BLOB = mem::zeroed();
        let n = ptr::null();
        let ok = if cifrar {
            CryptProtectData(&ent, n, ptr::null(), ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sai)
        } else {
            CryptUnprotectData(&ent, ptr::null_mut(), ptr::null(), ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sai)
        };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(sai.pbData, sai.cbData as usize).to_vec();
        LocalFree(sai.pbData as _);
        Some(v)
    }
}

pub fn guardar_segredo(nome: &str, valor: &str) -> Result<(), String> {
    let arq = pasta_dados().join(nome);
    if valor.is_empty() {
        return match std::fs::remove_file(arq) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    gravar_atomico(&arq, &dpapi(valor.as_bytes(), true).ok_or("o Windows não conseguiu cifrar a chave")?)
}

pub fn ler_segredo(nome: &str) -> Option<String> {
    String::from_utf8(dpapi(&std::fs::read(pasta_dados().join(nome)).ok()?, false)?).ok()
}
