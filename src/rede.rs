//! Pedidos HTTPS pelo próprio Windows, sem navegador e sem biblioteca de rede.

use crate::win::wide;
use std::ptr;
use windows_sys::Win32::Networking::WinHttp::*;

const LIMITE: usize = 4 * 1024 * 1024;

/// Com cabeçalho extra. O erro traz o código HTTP, ou 0 se nem houve resposta.
pub fn baixar_com(host: &str, caminho: &str, cabecalho: &str) -> Result<Vec<u8>, (u32, String)> {
    struct H(*mut core::ffi::c_void);
    impl Drop for H {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }
    let falha = || (0, "sem resposta da internet".to_string());
    let cab = wide(cabecalho);
    unsafe {
        let s = H(WinHttpOpen(wide(concat!("tab/", env!("CARGO_PKG_VERSION"))).as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, ptr::null(), ptr::null(), 0));
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10_000);
        let descompactar = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        WinHttpSetOption(s.0, WINHTTP_OPTION_DECOMPRESSION, &descompactar as *const _ as _, 4);
        let c = H(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0));
        let r = H(WinHttpOpenRequest(c.0, wide("GET").as_ptr(), wide(caminho).as_ptr(), ptr::null(), ptr::null(), ptr::null(), WINHTTP_FLAG_SECURE));
        if r.0.is_null() || WinHttpSendRequest(r.0, if cabecalho.is_empty() { ptr::null() } else { cab.as_ptr() }, if cabecalho.is_empty() { 0 } else { u32::MAX }, ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, ptr::null_mut()) == 0 {
            return Err(falha());
        }
        let (mut cod, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, ptr::null(), &mut cod as *mut _ as _, &mut n, ptr::null_mut());
        if cod != 200 {
            return Err((cod, String::new()));
        }
        let mut b = vec![];
        loop {
            let mut p = [0u8; 16384];
            let mut n = 0;
            if WinHttpReadData(r.0, p.as_mut_ptr() as _, p.len() as u32, &mut n) == 0 {
                return Err(falha());
            }
            if n == 0 {
                return Ok(b);
            }
            b.extend_from_slice(&p[..n as usize]);
            if b.len() > LIMITE {
                return Err((0, "resposta grande demais".into()));
            }
        }
    }
}
