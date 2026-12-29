//! Planos de energia do Windows.

use crate::win::{de_wide, erro};
use std::{mem, ptr};
use windows_sys::{Win32::Foundation::LocalFree, Win32::System::Power::*, core::GUID};

pub const EQUILIBRADO: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const ECONOMIA: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
pub const ALTO: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[derive(Clone, Debug, PartialEq)]
pub struct Plano {
    pub id: String,
    pub nome: String,
}

pub fn texto(g: &GUID) -> String {
    let d = g.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

pub fn guid(s: &str) -> Option<GUID> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    (h.len() == 32).then(|| u128::from_str_radix(&h, 16).ok().map(GUID::from_u128)).flatten()
}

pub fn ativo() -> Option<String> {
    unsafe {
        let mut p: *mut GUID = ptr::null_mut();
        if PowerGetActiveScheme(ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let t = texto(&*p);
        LocalFree(p as _);
        Some(t)
    }
}

pub fn ativar(id: &str) -> Result<(), String> {
    let g = guid(id).ok_or("plano inválido")?;
    match unsafe { PowerSetActiveScheme(ptr::null_mut(), &g) } {
        0 => Ok(()),
        e => Err(erro(e)),
    }
}

pub fn planos() -> Vec<Plano> {
    let mut v = vec![];
    unsafe {
        for i in 0.. {
            let mut g: GUID = mem::zeroed();
            let mut n = mem::size_of::<GUID>() as u32;
            if PowerEnumerate(ptr::null_mut(), ptr::null(), ptr::null(), ACCESS_SCHEME, i, &mut g as *mut _ as _, &mut n) != 0 {
                break;
            }
            let mut nome = [0u16; 256];
            let mut n = 512;
            PowerReadFriendlyName(ptr::null_mut(), &g, ptr::null(), ptr::null(), nome.as_mut_ptr() as _, &mut n);
            v.push(Plano { id: texto(&g), nome: de_wide(&nome) });
        }
    }
    v
}

pub fn ler(plano: &str, sub: &str, conf: &str) -> Option<u32> {
    let (p, s, c) = (guid(plano)?, guid(sub)?, guid(conf)?);
    let mut v = 0;
    (unsafe { PowerReadACValueIndex(ptr::null_mut(), &p, &s, &c, &mut v) } == 0).then_some(v)
}

/// Só mexe no valor "na tomada". Se o plano estiver ativo, reativa para valer na hora.
pub fn gravar(plano: &str, sub: &str, conf: &str, valor: u32) -> Result<(), String> {
    let (Some(p), Some(s), Some(c)) = (guid(plano), guid(sub), guid(conf)) else { return Err("plano inválido".into()) };
    match unsafe { PowerWriteACValueIndex(ptr::null_mut(), &p, &s, &c, valor) } {
        0 if ativo().as_deref() == Some(plano) => ativar(plano),
        0 => Ok(()),
        e => Err(erro(e)),
    }
}
