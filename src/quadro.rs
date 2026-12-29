//! Monta a prévia da mira do jeito que o monitor mostraria, já no tamanho exato da janela:
//! cenário, inimigo, arma, HUD e mira. É uma imagem dentro do tab; nada vai para cima do jogo.
//!
//! O HUD usa as medidas e cores dos arquivos de interface do CS2, numa tela de 1080 de altura.

use crate::{
    mira::Mira,
    visor::{self, Forma, Tela},
    vpk::Imagem,
};

// ------------------------------------------------------------- amostragem

/// Para cada pixel de destino: onde começa na origem e quanto pesa cada vizinho.
/// Reduzir usa Lanczos, que não serrilha; ampliar usa Catmull-Rom, que não cria halo.
fn pesos(ini: f32, passo: f32, n: usize) -> (usize, Vec<i32>, Vec<f32>) {
    let (raio, larg) = if passo > 1.0 { (3.0 * passo, passo) } else { (2.0, 1.0) };
    let nucleo = |x: f32| {
        let x = (x / larg).abs();
        if passo > 1.0 {
            if x < 1e-4 { 1.0 } else if x >= 3.0 { 0.0 } else { let p = std::f32::consts::PI * x; 3.0 * p.sin() * (p / 3.0).sin() / (p * p) }
        } else if x < 1.0 { 1.5 * x * x * x - 2.5 * x * x + 1.0 } else if x < 2.0 { -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0 } else { 0.0 }
    };
    let taps = raio.ceil() as usize * 2 + 1;
    let (mut onde, mut w) = (Vec::with_capacity(n), Vec::with_capacity(n * taps));
    for i in 0..n {
        let c = ini + (i as f32 + 0.5) * passo;
        let p = (c - raio).floor() as i32;
        onde.push(p);
        let j = w.len();
        w.extend((0..taps).map(|t| nucleo((p + t as i32) as f32 + 0.5 - c)));
        let s: f32 = w[j..].iter().sum();
        w[j..].iter_mut().for_each(|x| *x /= s);
    }
    (taps, onde, w)
}

/// Leva o retângulo `r` (x, y, largura, altura) da origem para `dl` por `da` pixels.
pub fn amostrar<const C: usize>(src: &[u8], sl: usize, sa: usize, r: [f32; 4], dl: usize, da: usize) -> Vec<u8> {
    if dl == 0 || da == 0 || sl == 0 || sa == 0 {
        return vec![];
    }
    let (nx, ix, wx) = pesos(r[0], r[2] / dl as f32, dl);
    let (ny, iy, wy) = pesos(r[1], r[3] / da as f32, da);
    let prende = |v: i32, m: usize| v.clamp(0, m as i32 - 1) as usize;
    let (de, ate) = (prende(iy[0], sa), prende(iy[da - 1] + ny as i32, sa));
    let mut meio = vec![0f32; (ate - de + 1) * dl * C];
    let deitar = |(j, linha): (usize, &mut [f32])| {
        let s = &src[(de + j) * sl * C..(de + j + 1) * sl * C];
        for (x, o) in linha.chunks_exact_mut(C).enumerate() {
            let (w, p) = (&wx[x * nx..(x + 1) * nx], ix[x]);
            let mut soma = [0f32; C];
            if p >= 0 && p as usize + nx <= sl {
                for (w, q) in w.iter().zip(s[p as usize * C..].chunks_exact(C)) {
                    for c in 0..C { soma[c] += w * q[c] as f32 }
                }
            } else {
                for (t, w) in w.iter().enumerate() {
                    let q = prende(p + t as i32, sl) * C;
                    for c in 0..C { soma[c] += w * s[q + c] as f32 }
                }
            }
            o.copy_from_slice(&soma);
        }
    };
    let mut fora = vec![0u8; dl * da * C];
    let erguer = |meio: &[f32], (y, linha): (usize, &mut [u8])| {
        let mut soma = vec![0f32; dl * C];
        for (t, w) in wy[y * ny..(y + 1) * ny].iter().enumerate() {
            if *w == 0.0 { continue }
            let j = prende(iy[y] + t as i32, sa) - de;
            for (s, v) in soma.iter_mut().zip(&meio[j * dl * C..(j + 1) * dl * C]) { *s += w * v }
        }
        for (o, s) in linha.iter_mut().zip(&soma) { *o = (s + 0.5).clamp(0.0, 255.0) as u8 }
    };
    // Imagem grande divide em quatro fios; pequena não compensa.
    let fios = if dl * (ate - de) > 200_000 { 4 } else { 1 };
    if fios == 1 {
        meio.chunks_exact_mut(dl * C).enumerate().for_each(deitar);
        fora.chunks_exact_mut(dl * C).enumerate().for_each(|x| erguer(&meio, x));
    } else {
        let parte = |n: usize| n.div_ceil(fios);
        let (pm, pf) = (parte(ate - de + 1), parte(da));
        std::thread::scope(|s| {
            for (i, b) in meio.chunks_mut(pm * dl * C).enumerate() {
                let deitar = &deitar;
                s.spawn(move || b.chunks_exact_mut(dl * C).enumerate().for_each(|(j, l)| deitar((i * pm + j, l))));
            }
        });
        std::thread::scope(|s| {
            for (i, b) in fora.chunks_mut(pf * dl * C).enumerate() {
                let (erguer, meio) = (&erguer, &meio);
                s.spawn(move || b.chunks_exact_mut(dl * C).enumerate().for_each(|(j, l)| erguer(meio, (i * pf + j, l))));
            }
        });
    }
    fora
}

/// Imagem com transparência, já multiplicada pelo alfa.
#[derive(Clone, Default)]
pub struct Recorte {
    pub l: usize,
    pub a: usize,
    pub px: Vec<u8>,
}

impl Recorte {
    pub fn de_rgba(l: usize, a: usize, mut px: Vec<u8>) -> Recorte {
        for p in px.chunks_exact_mut(4) {
            let k = p[3] as u32;
            for c in 0..3 { p[c] = ((p[c] as u32 * k + 127) / 255) as u8 }
        }
        Recorte { l, a, px }
    }
    fn no_tamanho(&self, l: usize, a: usize) -> Recorte {
        Recorte { l, a, px: amostrar::<4>(&self.px, self.l, self.a, [0.0, 0.0, self.l as f32, self.a as f32], l, a) }
    }
}

// ------------------------------------------------------------------- tela

/// A imagem em construção. `sx` e `sy` levam uma tela de 1080 de altura para os pixels daqui.
#[derive(Clone, Default)]
pub struct Quadro {
    pub l: usize,
    pub a: usize,
    pub rgb: Vec<u8>,
    gx: f32,
    gy: f32,
    sx: f32,
    sy: f32,
    /// Largura do jogo numa tela de 1080 de altura
    pub w: f32,
    /// Área do jogo aqui dentro: x0, y0, x1, y1
    area: [i32; 4],
    luz: [f32; 3],
}

/// Preenche `l` por `a` pixels com o miolo do monitor, `k` pixels daqui por pixel do monitor.
pub fn cenario(fundo: &Imagem, t: &Tela, l: usize, a: usize, k: f32) -> Quadro {
    let (al, aa) = (t.area().0 * k, t.area().1 * k);
    let (gx, gy) = ((l as f32 - al) / 2.0, (a as f32 - aa) / 2.0);
    let area = [gx.round().max(0.0) as i32, gy.round().max(0.0) as i32, (gx + al).round().min(l as f32) as i32, (gy + aa).round().min(a as f32) as i32];
    let w = 1080.0 * t.jogo.0 as f32 / t.jogo.1 as f32;
    let mut q = Quadro { l, a, rgb: vec![0; l * a * 3], gx, gy, sx: al / w, sy: aa / 1080.0, w, area, luz: [0.42; 3] };
    let (dl, da) = ((area[2] - area[0]).max(0) as usize, (area[3] - area[1]).max(0) as usize);
    if fundo.largura < 2 || dl == 0 || da == 0 {
        return q;
    }
    // Em 4:3 o CS2 corta as laterais da imagem 16:9.
    let (fl, fa) = (fundo.largura as f32, fundo.altura as f32);
    let usa = fl * t.recorte();
    let r = [(fl - usa) / 2.0 + (area[0] as f32 - gx) * usa / al, (area[1] as f32 - gy) * fa / aa, dl as f32 * usa / al, da as f32 * fa / aa];
    let b = amostrar::<3>(&fundo.rgb, fundo.largura as usize, fundo.altura as usize, r, dl, da);
    for (y, linha) in b.chunks_exact(dl * 3).enumerate() {
        let i = ((y + area[1] as usize) * l + area[0] as usize) * 3;
        q.rgb[i..i + dl * 3].copy_from_slice(linha);
    }
    // A luz que chega na arma: o chão perto dela.
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for y in (fundo.altura as usize / 2..fundo.altura as usize).step_by(16) {
        for x in (0..fundo.largura as usize).step_by(16) {
            let i = (y * fundo.largura as usize + x) * 3;
            for c in 0..3 { s[c] += fundo.rgb[i + c] as f32 }
            n += 255.0;
        }
    }
    q.luz = s.map(|v| v / n.max(1.0));
    q
}

type Cor = [f32; 3];
fn cor(h: u32) -> Cor {
    [(h >> 16 & 255) as f32, (h >> 8 & 255) as f32, (h & 255) as f32]
}

impl Quadro {
    fn mistura(&mut self, x: i32, y: i32, c: Cor, alfa: f32) {
        if alfa <= 0.002 || x < self.area[0] || y < self.area[1] || x >= self.area[2] || y >= self.area[3] { return }
        let i = (y as usize * self.l + x as usize) * 3;
        for k in 0..3 { let p = &mut self.rgb[i + k]; *p = (*p as f32 + (c[k] - *p as f32) * alfa.min(1.0) + 0.5) as u8 }
    }

    /// Pixels daqui que uma caixa da tela de 1080 toca.
    fn caixa(&self, x: f32, y: f32, l: f32, a: f32) -> [i32; 4] {
        [
            ((self.gx + x * self.sx).floor() as i32).max(self.area[0]), ((self.gy + y * self.sy).floor() as i32).max(self.area[1]),
            ((self.gx + (x + l) * self.sx).ceil() as i32).min(self.area[2]), ((self.gy + (y + a) * self.sy).ceil() as i32).min(self.area[3]),
        ]
    }

    /// Retângulo com borda suave; o alfa vai de `alfa.0` em cima (ou à esquerda) até `alfa.1`.
    fn ret(&mut self, x: f32, y: f32, l: f32, a: f32, c: Cor, alfa: (f32, f32), deitado: bool) {
        let b = self.caixa(x, y, l, a);
        let (x0, y0, x1, y1) = (self.gx + x * self.sx, self.gy + y * self.sy, self.gx + (x + l) * self.sx, self.gy + (y + a) * self.sy);
        for j in b[1]..b[3] {
            let cy = ((j + 1) as f32).min(y1) - (j as f32).max(y0);
            for i in b[0]..b[2] {
                let cx = ((i + 1) as f32).min(x1) - (i as f32).max(x0);
                let t = if deitado { (i as f32 + 0.5 - x0) / (x1 - x0) } else { (j as f32 + 0.5 - y0) / (y1 - y0) }.clamp(0.0, 1.0);
                self.mistura(i, j, c, cx.max(0.0) * cy.max(0.0) * (alfa.0 + (alfa.1 - alfa.0) * t));
            }
        }
    }

    fn mascara(&mut self, m: &Atlas, r: [usize; 3], x: f32, y: f32, a: f32, c: Cor, alfa: f32) -> f32 {
        let l = a * r[1] as f32 / r[2] as f32;
        let (dl, da) = ((l * self.sx).round().max(1.0) as usize, (a * self.sy).round().max(1.0) as usize);
        let (px, py) = ((self.gx + x * self.sx).round() as i32, (self.gy + y * self.sy).round() as i32);
        if dl < 4000 && da < 4000 && px < self.area[2] && py < self.area[3] && px + dl as i32 > self.area[0] && py + da as i32 > self.area[1] {
            // Recorta antes: o vizinho no atlas não pode vazar para a borda da peça.
            let peca: Vec<u8> = (0..r[2]).flat_map(|j| m.px[j * m.l + r[0]..j * m.l + r[0] + r[1]].iter().copied()).collect();
            let b = amostrar::<1>(&peca, r[1], r[2], [0.0, 0.0, r[1] as f32, r[2] as f32], dl, da);
            for (i, v) in b.iter().enumerate().filter(|x| *x.1 > 2) {
                self.mistura(px + (i % dl) as i32, py + (i / dl) as i32, c, *v as f32 / 255.0 * alfa);
            }
        }
        l
    }

    /// Texto com os algarismos do HUD. Devolve a largura.
    fn texto(&mut self, m: &Atlas, t: &str, x: f32, y: f32, a: f32, c: Cor, alfa: f32) -> f32 {
        let mut p = x;
        for s in t.chars() {
            let Some(g) = PECAS.iter().find(|g| g.0 == s) else { p += a * 0.32; continue };
            let (ga, gy) = match s { '$' => (a * 1.17, -a * 0.085), ':' => (a * 0.70, a * 0.16), _ => (a, 0.0) };
            p += self.mascara(m, [g.1, g.2, g.3], p, y + gy, ga, c, alfa) + a * 0.09;
        }
        p - x - a * 0.09
    }

    fn colar(&mut self, r: &Recorte, x: i32, y: i32, tom: Cor) {
        for (i, p) in r.px.chunks_exact(4).enumerate().filter(|p| p.1[3] > 0) {
            let (px, py) = (x + (i % r.l) as i32, y + (i / r.l) as i32);
            if px < self.area[0] || py < self.area[1] || px >= self.area[2] || py >= self.area[3] { continue }
            let (j, k) = ((py as usize * self.l + px as usize) * 3, 1.0 - p[3] as f32 / 255.0);
            for c in 0..3 { self.rgb[j + c] = (self.rgb[j + c] as f32 * k + p[c] as f32 * tom[c] + 0.5).min(255.0) as u8 }
        }
    }

    /// O inimigo com a cabeça no ponto da mira, `alto` pixels numa tela de 1080.
    pub fn inimigo(&mut self, r: &Recorte, cabeca: (f32, f32), alto: f32) {
        if r.a == 0 { return }
        let l = alto * r.l as f32 / r.a as f32;
        let p = r.no_tamanho((l * self.sx).round().max(1.0) as usize, (alto * self.sy).round().max(1.0) as usize);
        let m = (self.luz[0] + self.luz[1] + self.luz[2]) / 3.0;
        let tom = self.luz.map(|c| (0.72 + 0.62 * m) * (0.75 + 0.25 * c / m.max(0.05)));
        let (cx, cy) = (self.gx + (self.w / 2.0 - l * cabeca.0) * self.sx, self.gy + (540.0 - alto * cabeca.1) * self.sy);
        // Sombra de contato, para os pés não parecerem soltos
        let (mx, my, rx, ry) = (cx + p.l as f32 * 0.5, cy + p.a as f32 * 0.985, p.l as f32 * 0.62, (p.a as f32 * 0.035).max(1.0));
        for y in (my - ry) as i32..=(my + ry) as i32 {
            for x in (mx - rx) as i32..=(mx + rx) as i32 {
                let d = ((x as f32 - mx) / rx).hypot((y as f32 - my) / ry);
                self.mistura(x, y, [8.0, 8.0, 10.0], 0.5 * (1.0 - d).max(0.0));
            }
        }
        self.colar(&p, cx.round() as i32, cy.round() as i32, tom);
    }
}

// ------------------------------------------------------------------- arma

/// Captura da AK em primeira pessoa numa tela de 1080, na mão esquerda, com fov 68 e
/// deslocamento 2.5, 0, -1.5. Canto da peça na tela em que ela foi feita.
const CANTO: (f32, f32) = (49.0, 619.0);
/// Pixels da imagem para cada pixel da tela em que a captura foi feita.
const DENSA: f32 = 2.0;
const BASE: [f32; 4] = [68.0, 2.5, 0.0, -1.5];

/// Distância focal, em pixels de uma tela de 1080, para um viewmodel_fov.
fn foco(fov: f32) -> f32 {
    540.0 / ((fov / 2.0).to_radians().tan() * 0.75)
}

/// Quão longe do olho está cada ponto da captura, em unidades do jogo: a coronha perto, o cano longe.
fn fundura(u: f32, v: f32) -> f32 {
    let v = v.min(1.0);
    let t = (0.66 * u + 0.60 * (1.0 - v)).clamp(0.0, 1.0);
    let braco = ((u - 0.70) / 0.30).clamp(0.0, 1.0) * ((v - 0.35) / 0.65).clamp(0.0, 1.0);
    13.0 + 21.0 * t - 9.0 * braco
}

/// Ponto da captura levado para outra posição de arma, a partir do centro da tela.
pub fn projetar(u: f32, v: f32, l: f32, a: f32, visao: [f32; 4]) -> (f32, f32) {
    let d = fundura(u, v);
    let (f0, f1) = (foco(BASE[0]), foco(visao[0].clamp(54.0, 68.0)));
    let (x, y) = ((CANTO.0 + u * l - 960.0) * d / f0, (CANTO.1 + v * a - 540.0) * d / f0);
    // Na mão esquerda, x positivo afasta a arma para a esquerda.
    let (x, y) = (x - (visao[1].clamp(-2.5, 2.5) - BASE[1]), y - (visao[3].clamp(-2.0, 2.0) - BASE[3]));
    let d = (d + visao[2].clamp(-2.0, 2.0) - BASE[2]).max(4.0);
    (x * f1 / d, y * f1 / d)
}

/// Desenha a arma com perspectiva: cada pedaço anda conforme a distância dele.
pub fn arma(q: &mut Quadro, r: &Recorte, visao: [f32; 4], esquerda: bool) {
    if r.a == 0 { return }
    // Perto do tamanho final, para a leitura bilinear não serrilhar.
    // Fica com o dobro dos pixels da tela, e cada pixel dela é a média de quatro leituras.
    let e = q.sy.max(q.sx).clamp(0.05, 1.0);
    // Reduzir a imagem custa mais que o resto junto; enquanto a barrinha anda, o tamanho é o mesmo.
    thread_local! { static PRONTA: std::cell::RefCell<Option<(u32, usize, std::rc::Rc<Recorte>)>> = const { std::cell::RefCell::new(None) }; }
    let chave = (e.to_bits(), r.l * r.a);
    let s = PRONTA.with_borrow_mut(|g| match g {
        Some((k, n, s)) if (*k, *n) == chave => s.clone(),
        _ => {
            let s = std::rc::Rc::new(if e < 0.98 { r.no_tamanho((r.l as f32 * e) as usize, (r.a as f32 * e) as usize) } else { r.clone() });
            *g = Some((chave.0, chave.1, s.clone()));
            s
        }
    });
    let m = (q.luz[0] + q.luz[1] + q.luz[2]) / 3.0;
    let tom = q.luz.map(|c| ((0.66 + 0.72 * m) * (0.78 + 0.22 * c / m.max(0.05))).clamp(0.5, 1.18));
    const NU: usize = 26;
    const NV: usize = 40;
    const ATE: f32 = 2.0; // a captura acaba na borda da tela; daqui para baixo ela é continuada
    let (rl, ra) = (r.l as f32 / DENSA, r.a as f32 / DENSA);
    let meio = q.w / 2.0;
    let ponto = |i: usize, j: usize| {
        let (u, v) = (i as f32 / NU as f32, j as f32 / NV as f32 * ATE);
        let p = projetar(u, v, rl, ra, visao);
        let x = if esquerda { p.0 } else { -p.0 };
        // Coronha segue para fora e para a esquerda; o braço, para a direita.
        let passa = (v - 1.0).max(0.0);
        let anda = if u > 0.62 { -0.42 } else { 0.62 };
        (q.gx + (meio + x) * q.sx, q.gy + (540.0 + p.1) * q.sy, (u + anda * passa).clamp(0.004, 0.996) * s.l as f32, v.min(0.994) * s.a as f32)
    };
    let malha: Vec<_> = (0..=NV).flat_map(|j| (0..=NU).map(move |i| (i, j))).map(|(i, j)| ponto(i, j)).collect();
    let um = |x: f32, y: f32| {
        let (x, y) = ((x - 0.5).clamp(0.0, s.l as f32 - 1.001), (y - 0.5).clamp(0.0, s.a as f32 - 1.001));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let p = |i: usize, j: usize, c: usize| s.px[(j * s.l + i) * 4 + c] as f32;
        std::array::from_fn::<f32, 4, _>(|c| (p(i, j, c) * (1.0 - fx) + p(i + 1, j, c) * fx) * (1.0 - fy) + (p(i, j + 1, c) * (1.0 - fx) + p(i + 1, j + 1, c) * fx) * fy)
    };
    let quatro = e * DENSA > 1.3 * q.sy.max(q.sx);
    let ler = |x: f32, y: f32| {
        if !quatro { return um(x, y) }
        let v = [um(x - 0.5, y - 0.5), um(x + 0.5, y - 0.5), um(x - 0.5, y + 0.5), um(x + 0.5, y + 0.5)];
        std::array::from_fn::<f32, 4, _>(|c| (v[0][c] + v[1][c] + v[2][c] + v[3][c]) / 4.0)
    };
    let mut feito = vec![false; q.l * q.a];
    let mut tri = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), c: (f32, f32, f32, f32)| {
        let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
        if area.abs() < 1e-3 { return }
        let x0 = (a.0.min(b.0).min(c.0).floor() as i32).max(q.area[0]);
        let x1 = (a.0.max(b.0).max(c.0).ceil() as i32).min(q.area[2]);
        let y0 = (a.1.min(b.1).min(c.1).floor() as i32).max(q.area[1]);
        let y1 = (a.1.max(b.1).max(c.1).ceil() as i32).min(q.area[3]);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w1 = ((px - a.0) * (c.1 - a.1) - (c.0 - a.0) * (py - a.1)) / area;
                let w2 = ((b.0 - a.0) * (py - a.1) - (px - a.0) * (b.1 - a.1)) / area;
                let w0 = 1.0 - w1 - w2;
                let j = y as usize * q.l + x as usize;
                // Pixels na divisa de dois triângulos são pintados uma vez só.
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 || feito[j] { continue }
                feito[j] = true;
                let p = ler(a.2 * w0 + b.2 * w1 + c.2 * w2, a.3 * w0 + b.3 * w1 + c.3 * w2);
                if p[3] < 1.0 { continue }
                let k = 1.0 - p[3] / 255.0;
                for c in 0..3 { let o = &mut q.rgb[j * 3 + c]; *o = (*o as f32 * k + p[c] * tom[c] + 0.5).min(255.0) as u8 }
            }
        }
    };
    for j in 0..NV {
        for i in 0..NU {
            let p = |i: usize, j: usize| malha[j * (NU + 1) + i];
            tri(p(i, j), p(i + 1, j), p(i, j + 1));
            tri(p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
        }
    }
}

// -------------------------------------------------------------------- hud

/// O que o CS2 deixa ajustar no HUD, com os nomes e limites do menu do jogo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hud {
    pub escala: f32,
    /// 0 a 12, como em `cl_hud_color`
    pub cor: u8,
    pub radar: f32,
    pub zoom: f32,
    pub fundo: f32,
    pub gira: bool,
    pub centro: bool,
    pub soma: bool,
    pub desfoca: bool,
    pub quadrado: bool,
    pub zona_x: f32,
    pub zona_y: f32,
}

impl Default for Hud {
    fn default() -> Self {
        Hud { escala: 1.0, cor: 0, radar: 1.0, zoom: 0.7, fundo: 0.6, gira: true, centro: true, soma: false, desfoca: true, quadrado: false, zona_x: 1.0, zona_y: 1.0 }
    }
}

/// (nome no jogo, cor). A 0 e a 12 seguem o time; aqui o jogador é terrorista.
pub const CORES: [(&str, u32); 13] = [
    ("Cor da equipe", 0xeabe54), ("Branco", 0xe8e8e8), ("Branco brilhante", 0xffffff), ("Azul-claro", 0x96c8ff), ("Azul", 0x2478ff), ("Roxo", 0xc864ff), ("Vermelho", 0xff2924),
    ("Laranja", 0xff7124), ("Amarelo", 0xfff724), ("Verde", 0x3eff24), ("Turquesa", 0x70ffdb), ("Rosa", 0xff9ccd), ("Cor do aliado", 0xf8f62d),
];
const CT: u32 = 0x96c8fa;
const TR: u32 = 0xeabe54;

/// Algarismos do HUD e o emblema, em tons de cinza.
pub struct Atlas {
    l: usize,
    px: Vec<u8>,
}
/// (peça, x, largura, altura) dentro do atlas
const PECAS: [(char, usize, usize, usize); 9] = [
    ('1', 0, 54, 86), ('0', 58, 56, 86), ('5', 118, 58, 96), ('9', 180, 58, 96), (':', 242, 21, 66), ('3', 267, 57, 96), ('$', 328, 44, 97), ('6', 376, 48, 77), ('T', 428, 203, 192),
];

impl Atlas {
    pub fn abrir() -> Option<Atlas> {
        let mut l = png::Decoder::new(std::io::Cursor::new(include_bytes!("../ui/hud.png"))).read_info().ok()?;
        let mut px = vec![0; l.output_buffer_size()?];
        let i = l.next_frame(&mut px).ok()?;
        // O resto de ruído do recorte some.
        px.iter_mut().for_each(|p| *p = (p.saturating_sub(24) as u32 * 255 / 231) as u8);
        (i.color_type == png::ColorType::Grayscale).then_some(Atlas { l: i.width as usize, px })
    }
}

/// Mapa do radar em RGBA, com cópias cada vez menores para a redução não serrilhar.
pub struct Radar {
    niveis: Vec<Recorte>,
    dados: Plano,
}

/// O que o jogo guarda sobre o mapa do radar: unidades do mundo por pixel e os dois bombsites.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plano {
    pub escala: f32,
    pub a: Option<(f32, f32)>,
    pub b: Option<(f32, f32)>,
}

/// Quantas unidades do mundo cabem na largura do radar redondo com `cl_radar_scale` em 1.
/// Medido numa captura do jogo, na Ancient, com o radar em 0.4.
const ALCANCE: f32 = 2832.0;

impl Radar {
    pub fn novo(l: usize, a: usize, rgba: Vec<u8>, dados: Plano) -> Radar {
        let mut v = vec![Recorte::de_rgba(l, a, rgba)];
        while v.last().is_some_and(|u| u.l > 96) {
            let u = v.last().unwrap();
            let n = u.no_tamanho(u.l / 2, u.a / 2);
            v.push(n);
        }
        Radar { niveis: v, dados }
    }
    fn ler(&self, x: f32, y: f32, passo: f32) -> [f32; 4] {
        let n = (passo.max(1.0).log2().round() as usize).min(self.niveis.len() - 1);
        let r = &self.niveis[n];
        let (x, y) = (x * r.l as f32 - 0.5, y * r.a as f32 - 0.5);
        let (i, j, fx, fy) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
        let p = |i: i32, j: i32, c: usize| if i < 0 || j < 0 || i >= r.l as i32 || j >= r.a as i32 { 0.0 } else { r.px[(j as usize * r.l + i as usize) * 4 + c] as f32 };
        std::array::from_fn(|c| (p(i, j, c) * (1.0 - fx) + p(i + 1, j, c) * fx) * (1.0 - fy) + (p(i, j + 1, c) * (1.0 - fx) + p(i + 1, j + 1, c) * fx) * fy)
    }
}

/// `onde` é a posição do jogador no mapa (0 a 1) e para onde ele olha, em graus.
pub fn hud(q: &mut Quadro, m: &Atlas, h: &Hud, radar: Option<&Radar>, onde: (f32, f32, f32)) {
    let e = h.escala.clamp(0.5, 1.5);
    let c = cor(CORES[(h.cor as usize).min(12)].1);
    let preto = [0.0; 3];
    // Escurece o pé da tela
    q.ret(0.0, 780.0, q.w, 300.0, preto, (0.0, 0.8), false);
    let (mx, my) = (q.w * (1.0 - h.zona_x.clamp(0.0, 1.0)) / 2.0, 1080.0 * (1.0 - h.zona_y.clamp(0.0, 1.0)) / 2.0);
    let (esq, topo, pe, meio) = (mx, my, 1080.0 - my, q.w / 2.0);

    desenhar_radar(q, h, radar, onde, (esq, topo), c, e * h.radar.clamp(0.5, 1.6));

    // Dinheiro
    q.texto(m, "$3650", esq + 17.0 * e, pe - 58.0 * e, 25.5 * e, c, 0.96);

    // Vida, emblema e munição
    let y = pe - 64.0 * e;
    q.texto(m, "100", meio - 296.0 * e, y, 27.6 * e, c, 1.0);
    q.ret(meio - 297.0 * e, y + 33.0 * e, 63.0 * e, 6.0 * e, c, (1.0, 1.0), false);
    q.texto(m, "30", meio + 236.0 * e, y, 27.6 * e, c, 1.0);
    q.texto(m, "90", meio + 284.0 * e, y + 9.0 * e, 17.5 * e, c, 0.78);
    q.ret(meio + 235.0 * e, y + 33.0 * e, 38.0 * e, 6.0 * e, c, (1.0, 1.0), false);
    q.ret(meio - 216.0 * e, pe - 50.5 * e, 185.0 * e, e, c, (0.0, 0.75), true);
    q.ret(meio + 31.0 * e, pe - 50.5 * e, 185.0 * e, e, c, (0.75, 0.0), true);
    let t = PECAS[8];
    q.mascara(m, [t.1, t.2, t.3], meio - 32.7 * e, pe - 81.0 * e, 61.8 * e, cor(TR), 1.0);

    // Placar do alto
    let bloco = |q: &mut Quadro, x: f32, y: f32, l: f32, a: f32, some: bool| {
        q.ret(meio + x * e, topo + y * e, l * e, a * e * if some { 0.55 } else { 1.0 }, preto, (0.72, 0.72), false);
        if some { q.ret(meio + x * e, topo + (y + a * 0.55) * e, l * e, a * e * 0.45, preto, (0.72, 0.0), false) }
    };
    bloco(q, -97.0, 4.0, 54.0, 62.0, true);
    bloco(q, 43.0, 4.0, 54.0, 62.0, true);
    bloco(q, -41.0, 4.0, 82.0, 32.0, false);
    bloco(q, -41.0, 38.0, 40.0, 32.0, true);
    bloco(q, 1.0, 38.0, 40.0, 32.0, true);
    let centrado = |q: &mut Quadro, t: &str, x: f32, y: f32, a: f32, c: Cor| {
        let l: f32 = t.chars().filter_map(|s| PECAS.iter().find(|g| g.0 == s)).map(|g| if g.0 == ':' { a * 0.70 * g.2 as f32 / g.3 as f32 } else { a * g.2 as f32 / g.3 as f32 } + a * 0.09).sum::<f32>() - a * 0.09;
        q.texto(m, t, meio + x * e - l * e / 2.0, topo + y * e, a * e, c, 0.97);
    };
    centrado(q, "1:35", 0.0, 10.5, 18.6, cor(0xffffff));
    centrado(q, "5", -70.0, 13.0, 25.0, cor(CT));
    centrado(q, "5", 70.0, 13.0, 25.0, cor(TR));
    centrado(q, "9", -21.0, 44.5, 18.6, cor(CT));
    centrado(q, "6", 21.0, 44.5, 18.6, cor(TR));
}

/// Painel de 300 por 300 no canto, com o círculo de 250 no meio.
fn desenhar_radar(q: &mut Quadro, h: &Hud, radar: Option<&Radar>, onde: (f32, f32, f32), canto: (f32, f32), c: Cor, e: f32) {
    let (cx, cy) = (canto.0 + 150.0 * e, canto.1 + 150.0 * e);
    let raio = if h.quadrado { 145.0 } else { 125.0 } * e;
    let b = q.caixa(cx - raio - 1.0, cy - raio - 1.0, 2.0 * raio + 2.0, 2.0 * raio + 2.0);
    let (bl, ba) = ((b[2] - b[0]).max(0) as usize, (b[3] - b[1]).max(0) as usize);
    if bl == 0 || ba == 0 { return }
    // O jogo desfoca o que está atrás do radar.
    let borrao = h.desfoca.then(|| {
        let mut p: Vec<u8> = (0..ba).flat_map(|j| { let i = ((b[1] as usize + j) * q.l + b[0] as usize) * 3; q.rgb[i..i + bl * 3].iter().copied() }).collect();
        let n = (18.0 * q.sy * e).max(2.0);
        let (pl, pa) = (((bl as f32 / n) as usize).max(2), ((ba as f32 / n) as usize).max(2));
        p = amostrar::<3>(&p, bl, ba, [0.0, 0.0, bl as f32, ba as f32], pl, pa);
        amostrar::<3>(&p, pl, pa, [0.0, 0.0, pl as f32, pa as f32], bl, ba)
    });
    // Lado do mapa inteiro, em pixels da interface. No quadrado ele cabe todo.
    let lado = if h.quadrado { 290.0 } else { radar.map_or(5.0, |r| r.dados.escala) * 1024.0 * 250.0 * h.zoom.clamp(0.25, 1.0) / ALCANCE };
    let ang = if h.gira && !h.quadrado { onde.2.to_radians() } else { 0.0 };
    let (sen, cos) = ang.sin_cos();
    // Sem centralizar no jogador, quanto mais mapa cabe, mais o radar mostra o mapa inteiro.
    let segue = if h.centro { 1.0 } else { (1.0 - 125.0 / lado).clamp(0.0, 1.0) };
    let foca = |v: f32| if h.quadrado { 0.5 } else { 0.5 + (v - 0.5) * segue };
    let (fx, fy) = (foca(onde.0), foca(onde.1));
    let suave = q.sx.min(q.sy);
    let passo = 1024.0 / (q.sy * e * lado);
    for j in 0..ba {
        for i in 0..bl {
            let (x, y) = (((b[0] as usize + i) as f32 + 0.5 - q.gx) / q.sx - cx, ((b[1] as usize + j) as f32 + 0.5 - q.gy) / q.sy - cy);
            let d = if h.quadrado { x.abs().max(y.abs()) } else { x.hypot(y) };
            let dentro = ((raio - d) * suave + 0.5).clamp(0.0, 1.0);
            if dentro <= 0.0 { continue }
            let k = ((b[1] as usize + j) * q.l + b[0] as usize + i) * 3;
            let mut p: Cor = std::array::from_fn(|c| borrao.as_ref().map_or(q.rgb[k + c], |f| f[(j * bl + i) * 3 + c]) as f32 * (1.0 - h.fundo.clamp(0.0, 1.0)));
            if let Some(r) = radar {
                let (u, v) = (x / e / lado, y / e / lado);
                let o = r.ler(fx + u * cos - v * sen, fy + u * sen + v * cos, passo);
                let a = if h.soma { 1.0 } else { 1.0 - o[3] / 255.0 };
                for c in 0..3 { p[c] = (p[c] * a + o[c]).min(255.0) }
            }
            let (px, py) = (b[0] + i as i32, b[1] + j as i32);
            q.mistura(px, py, p, dentro);
            let borda = 1.0 - ((d - (raio - 0.6)).abs() * suave - 0.45 * suave.max(0.5)).clamp(0.0, 1.0);
            q.mistura(px, py, c, borda * dentro * 0.95);
        }
    }
    // De um ponto do mapa (0 a 1) para a tela
    let na_tela = |u: f32, v: f32| { let (dx, dy) = ((u - fx) * lado * e, (v - fy) * lado * e); (cx + dx * cos + dy * sen, cy - dx * sen + dy * cos) };
    let cabe = |x: f32, y: f32, folga: f32| if h.quadrado { (x - cx).abs().max((y - cy).abs()) < raio - folga * e } else { (x - cx).hypot(y - cy) < raio - folga * e };
    if let Some(r) = radar {
        for (onde, letra) in [(r.dados.a, &LETRA_A[..]), (r.dados.b, &LETRA_B[..])] {
            let Some((x, y)) = onde.map(|p| na_tela(p.0, p.1)).filter(|p| cabe(p.0, p.1, 5.0)) else { continue };
            q.riscos(letra, (x, y), 12.0 * e, 4.6, cor(0x111111), 0.75);
            q.riscos(letra, (x, y), 12.0 * e, 2.5, cor(0xffcc00), 0.8);
        }
    }
    // A seta de fora aponta o norte do mapa.
    if !h.quadrado { q.seta((cx - sen * 141.0 * e, cy - cos * 141.0 * e), -ang, e) }

    let olha = if h.gira && !h.quadrado { 0.0 } else { onde.2.to_radians() };
    let (px, py) = na_tela(onde.0, onde.1);
    // O cone do que você vê
    let (ms, mc) = olha.sin_cos();
    let b = q.caixa(px - 60.0 * e, py - 60.0 * e, 120.0 * e, 120.0 * e);
    for j in b[1]..b[3] {
        for i in b[0]..b[2] {
            let (x, y) = (((i as f32 + 0.5 - q.gx) / q.sx - px) / e, ((j as f32 + 0.5 - q.gy) / q.sy - py) / e);
            if !cabe(px + x * e, py + y * e, 0.0) { continue }
            let (x, y) = (x * mc + y * ms, -x * ms + y * mc);
            if y < 0.0 && x.abs() < -y * 1.0 { q.mistura(i, j, [255.0; 3], 0.24 * (1.0 - x.hypot(y) / 52.0).max(0.0)) }
        }
    }
    // Os aliados ficam em volta, sempre em cima do mapa, e você por último.
    if let Some(r) = radar {
        for (n, c) in [0x39a7f0, 0x0f9f7a, 0xf08024, 0xa03cc8].into_iter().enumerate() {
            let volta = |k: usize| { let (g, d) = ((n as f32 * 97.0 + k as f32 * 31.0 + onde.2).to_radians(), 0.055 + 0.03 * n as f32 + 0.004 * k as f32); (onde.0 + d * g.cos(), onde.1 + d * g.sin()) };
            let Some((u, v)) = (0..24).map(volta).find(|p| r.ler(p.0, p.1, 4.0)[3] > 235.0) else { continue };
            let (x, y) = na_tela(u, v);
            if cabe(x, y, 6.0) { q.jogador((x, y), olha + (n as f32 * 70.0 - 100.0).to_radians(), cor(c), e) }
        }
    }
    q.jogador((px, py), olha, cor(0xf7e03c), e);
}

type Risco = ((f32, f32), (f32, f32));
/// Letras dos bombsites em traços, numa caixa de 0.7 por 1 com o meio em zero.
const LETRA_A: [Risco; 3] = [((-0.32, 0.5), (-0.05, -0.5)), ((-0.05, -0.5), (0.05, -0.5)), ((-0.2, 0.2), (0.2, 0.2))];
const LETRA_B: [Risco; 9] = [
    ((-0.28, -0.5), (-0.28, 0.5)), ((-0.28, -0.5), (0.14, -0.5)), ((0.14, -0.5), (0.25, -0.38)), ((0.25, -0.38), (0.25, -0.14)), ((0.25, -0.14), (0.14, 0.0)),
    ((-0.28, 0.0), (0.14, 0.0)), ((0.14, 0.0), (0.27, 0.13)), ((0.27, 0.13), (0.27, 0.38)), ((0.27, 0.38), (-0.28, 0.5)),
];

impl Quadro {
    /// Pinta em volta de um ponto da tela de 1080: `dist` diz a que distância da forma se está.
    fn forma(&mut self, meio: (f32, f32), alcance: f32, c: Cor, alfa: f32, dist: impl Fn(f32, f32) -> f32) {
        let (b, s) = (self.caixa(meio.0 - alcance, meio.1 - alcance, 2.0 * alcance, 2.0 * alcance), self.sx.min(self.sy));
        for j in b[1]..b[3] {
            for i in b[0]..b[2] {
                let d = dist((i as f32 + 0.5 - self.gx) / self.sx - meio.0, (j as f32 + 0.5 - self.gy) / self.sy - meio.1);
                self.mistura(i, j, c, (0.5 - d * s).clamp(0.0, 1.0) * alfa);
            }
        }
    }
    fn riscos(&mut self, l: &[Risco], meio: (f32, f32), alto: f32, grosso: f32, c: Cor, alfa: f32) {
        let l = if l.len() == 3 { [l, &[((0.05, -0.5), (0.32, 0.5))]].concat() } else { l.to_vec() };
        self.forma(meio, alto, c, alfa, |x, y| l.iter().map(|((ax, ay), (bx, by))| {
            let (ax, ay, dx, dy) = (ax * alto, ay * alto, (bx - ax) * alto, (by - ay) * alto);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - dx * t).hypot(y - ay - dy * t)
        }).fold(f32::MAX, f32::min) - grosso * alto / 24.0);
    }
    /// Ponta branca no contorno do radar.
    fn seta(&mut self, meio: (f32, f32), giro: f32, e: f32) {
        let (s, c) = giro.sin_cos();
        let d = |x: f32, y: f32| { let (x, y) = ((x * c + y * s) / e, (-x * s + y * c) / e); (y - 5.5).max(x.abs() * 0.92 - (y + 7.0) * 0.4) * e };
        self.forma(meio, 10.0 * e, [255.0; 3], 0.95, d);
    }
    fn jogador(&mut self, meio: (f32, f32), olha: f32, c: Cor, e: f32) {
        let (s, k) = olha.sin_cos();
        let ponta = |x: f32, y: f32| { let (x, y) = ((x * k + y * s) / e, (-x * s + y * k) / e); (x.abs() - (y + 9.6) * 0.62).max(y + 1.0) * e };
        self.forma(meio, 12.0 * e, [255.0; 3], 1.0, ponta);
        self.forma(meio, 7.0 * e, [0.0; 3], 0.4, |x, y| x.hypot(y) - 5.7 * e);
        self.forma(meio, 7.0 * e, c, 1.0, |x, y| x.hypot(y) - 4.9 * e);
    }
}

// ------------------------------------------------------------------- mira

/// Risca a mira. Cada pixel daqui recebe a cor na proporção da área que a mira cobre dele,
/// como o monitor e a placa fazem ao esticar a imagem.
pub fn riscar(q: &mut Quadro, m: &Mira, t: &Tela, k: f32) {
    let (ex, ey) = (t.escala().0 * k, t.escala().1 * k);
    let (cx, cy) = (q.l as f32 / 2.0, q.a as f32 / 2.0);
    // No tamanho real a mira cai em pixels inteiros do monitor.
    let (cx, cy) = if (k - 1.0).abs() < 0.01 { (cx.floor(), cy.floor()) } else { (cx, cy) };
    for (f, c) in visor::formas(m, t.jogo.1) {
        let tinta = [c[0] as f32, c[1] as f32, c[2] as f32];
        let alfa = c[3] as f32 / 255.0;
        let r = f.caixa();
        let (x0, y0, x1, y1) = (cx + r[0] * ex, cy + r[1] * ey, cx + r[2] * ex, cy + r[3] * ey);
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(q.a as i32) {
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(q.l as i32) {
                let (fx, fy) = (x as f32, y as f32);
                let cobre = match f {
                    Forma::Ret(_) => ((fx + 1.0).min(x1) - fx.max(x0)).max(0.0) * ((fy + 1.0).min(y1) - fy.max(y0)).max(0.0),
                    _ => {
                        let mut n = 0;
                        for i in 0..16 {
                            let (sx, sy) = (fx + (i % 4) as f32 * 0.25 + 0.125, fy + (i / 4) as f32 * 0.25 + 0.125);
                            n += f.tem((sx - cx) / ex, (sy - cy) / ey) as u32;
                        }
                        n as f32 / 16.0
                    }
                };
                q.mistura(x, y, tinta, cobre * alfa);
            }
        }
    }
}

/// O miolo da tela ampliado `vezes`, com cada pixel do jogo visível.
pub fn lupa(fundo: &Imagem, inimigo: Option<(&Recorte, (f32, f32), f32)>, m: &Mira, t: &Tela, l: usize, a: usize, vezes: usize) -> Quadro {
    let um = Tela { jogo: t.jogo, monitor: t.jogo, esticado: true };
    let (pl, pa) = (l.div_ceil(vezes) | 1, a.div_ceil(vezes) | 1);
    let mut p = cenario(fundo, &um, pl + 1, pa + 1, 1.0);
    if let Some((r, c, h)) = inimigo { p.inimigo(r, c, h) }
    riscar(&mut p, m, &um, 1.0);
    // O pixel do centro da mira fica no meio da lupa.
    let (ox, oy) = ((p.l / 2 * vezes + vezes / 2) as i32 - l as i32 / 2, (p.a / 2 * vezes + vezes / 2) as i32 - a as i32 / 2);
    let mut rgb = Vec::with_capacity(l * a * 3);
    for y in 0..a {
        for x in 0..l {
            let (i, j) = (((x as i32 + ox).max(0) as usize / vezes).min(p.l - 1), ((y as i32 + oy).max(0) as usize / vezes).min(p.a - 1));
            let k = (j * p.l + i) * 3;
            rgb.extend_from_slice(&p.rgb[k..k + 3]);
        }
    }
    Quadro { l, a, rgb, area: [0, 0, l as i32, a as i32], ..Default::default() }
}

// ---------------------------------------------------------------- inimigo

/// O cenário que fica atrás do inimigo nas imagens de mira do jogo, refeito à mão para cada
/// mapa: (mapa, x, y, largura, altura, linha em `ui/cenarios.png`), numa imagem de 2560 por 1440.
const ATRAS: [(&str, usize, usize, usize, usize, usize); 7] = [
    ("mirage", 1265, 711, 34, 72, 0), ("dust2", 1267, 713, 25, 37, 72), ("nuke", 1263, 712, 27, 59, 109), ("cache", 1270, 712, 30, 47, 168),
    ("inferno", 1254, 703, 54, 134, 215), ("ancient", 1263, 714, 36, 90, 349), ("anubis", 1264, 710, 35, 75, 439),
];

/// Tira o inimigo da imagem. Se uma atualização do jogo trocar a imagem, o que está em volta
/// não bate mais e ela fica como veio.
pub fn sem_inimigo(mapa: &str, i: &mut Imagem) -> bool {
    let Some(&(_, x0, y0, l, a, linha)) = ATRAS.iter().find(|x| x.0 == mapa).filter(|_| (i.largura, i.altura) == (2560, 1440)) else { return false };
    let Some((pl, _, p)) = rgba(include_bytes!("../ui/cenarios.png")) else { return false };
    let pares = || (0..l * a).map(|n| (((linha + n / l) * pl + n % l) * 4, ((y0 + n / l) * 2560 + x0 + n % l) * 3));
    let (mut dif, mut n) = (0u32, 0u32);
    for (k, j) in pares().filter(|x| p[x.0 + 3] == 0) { for c in 0..3 { dif += p[k + c].abs_diff(i.rgb[j + c]) as u32; n += 1 } }
    if n == 0 || dif > n * 8 { return false }
    for (k, j) in pares().filter(|x| p[x.0 + 3] > 0) { i.rgb[j..j + 3].copy_from_slice(&p[k..k + 3]) }
    true
}

/// Imagem RGBA que vem no tab: largura, altura e pixels.
fn rgba(b: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut l = png::Decoder::new(std::io::Cursor::new(b)).read_info().ok()?;
    let mut px = vec![0; l.output_buffer_size()?];
    let i = l.next_frame(&mut px).ok()?;
    (i.color_type == png::ColorType::Rgba).then_some((i.width as usize, i.height as usize, px))
}

/// Recorta o inimigo da imagem de mira da Ancient, com a silhueta que vem no tab, para os
/// lugares em que o jogo não traz um. Devolve também onde fica a cabeça, de 0 a 1.
pub fn recortar_inimigo(ancient: &Imagem) -> Option<(Recorte, (f32, f32))> {
    if (ancient.largura, ancient.altura) != (2560, 1440) { return None }
    let mut p = png::Decoder::new(std::io::Cursor::new(include_bytes!("../ui/boneco.png"))).read_info().ok()?;
    let mut m = vec![0; p.output_buffer_size()?];
    let i = p.next_frame(&mut m).ok()?;
    let (l, a, x0, y0) = (i.width as usize, i.height as usize, 1256usize, 708usize);
    let px = (0..l * a).flat_map(|n| { let i = ((y0 + n / l) * 2560 + x0 + n % l) * 3; [ancient.rgb[i], ancient.rgb[i + 1], ancient.rgb[i + 2], m[n]] }).collect();
    Some((Recorte::de_rgba(l, a, px), ((1278.5 - x0 as f32) / l as f32, (720.0 - y0 as f32) / a as f32)))
}

/// Parte da imagem que vale como capa: (x, y) do canto e a largura, de 0 a 1.
fn recorte_da_capa(mapa: &str) -> (f32, f32, f32) {
    match mapa { "mirage" => (0.405, 0.13, 0.595), "inferno" => (0.18, 0.04, 0.8), "dust2" => (0.0, 0.0, 0.92), _ => (0.0, 0.05, 1.0) }
}

/// Fundo de tela com um mapa, no tamanho exato. O escuro vem misturado aqui, com um ruído
/// de meio tom, porque degradê desenhado pela CPU em 8 bits aparece em faixas.
/// `inicio`: escurece a esquerda, o alto e apaga embaixo; senão, só apaga embaixo.
pub fn capa(i: &Imagem, mapa: &str, l: usize, a: usize, inicio: bool, claro: bool) -> Vec<u8> {
    let (iw, ih) = (i.largura as f32, i.altura as f32);
    let (x, y, w) = recorte_da_capa(mapa);
    let (mut rl, mut rx) = (w * iw, x * iw);
    let mut ra = rl * a as f32 / l as f32;
    if ra > ih { (rl, rx, ra) = (rl * ih / ra, rx + rl * (1.0 - ih / ra) / 2.0, ih) }
    let ry = (y * ih).min(ih - ra).max(0.0) + if inicio { 0.0 } else { (ih - ra - y * ih).max(0.0) * 0.34 };
    let mut p = amostrar::<3>(&i.rgb, i.largura as usize, i.altura as usize, [rx, ry, rl, ra], l, a);
    let chao = if claro { 243.0 } else { 0.0 };
    let suave = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let mut s = 7u32;
    for (j, linha) in p.chunks_exact_mut(l * 3).enumerate() {
        let v = j as f32 / a as f32;
        let (topo, pe) = if inicio { (0.62 * (1.0 - suave(v / 0.2)), suave((v - 0.42) / 0.5)) } else { (0.55 * (1.0 - suave(v / 0.34)), suave((v - 0.3) / 0.68)) };
        for (k, px) in linha.chunks_exact_mut(3).enumerate() {
            let u = k as f32 / l as f32;
            let lado = if inicio { 0.80 * (1.0 - suave(u / 0.86)) + 0.08 } else { 0.30 };
            let fica = (1.0 - lado) * (1.0 - topo) * (1.0 - pe);
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = (s >> 16) as f32 / 65536.0;
            for c in px { *c = (chao + (*c as f32 - chao) * fica + r).clamp(0.0, 255.0) as u8 }
        }
    }
    p
}

/// De 0 a 1: quanto a cor da mira se separa do que está em volta do centro.
/// Usa a distância "redmean", mais próxima do olho que a diferença simples de RGB.
pub fn contraste(c: [u8; 4], q: &Quadro) -> f32 {
    let n = q.rgb.len() / 3;
    if n == 0 { return 1.0 }
    let soma: f32 = q.rgb.chunks_exact(3).map(|p| {
        let d = |i: usize| c[i] as f32 - p[i] as f32;
        let r = (c[0] as f32 + p[0] as f32) / 2.0;
        (((2.0 + r / 256.0) * d(0).powi(2) + 4.0 * d(1).powi(2) + (2.0 + (255.0 - r) / 256.0) * d(2).powi(2)).sqrt() / 420.0).min(1.0)
    }).sum();
    soma / n as f32
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mira;

    const FULL: Tela = Tela { jogo: (1920, 1080), monitor: (1920, 1080), esticado: true };

    fn liso(l: u32, a: u32, c: [u8; 3]) -> Imagem {
        Imagem { largura: l, altura: a, rgb: c.repeat((l * a) as usize) }
    }

    #[test]
    fn reduzir_e_ampliar_preservam_a_cor() {
        let i = liso(64, 40, [90, 120, 30]);
        for (l, a) in [(20, 11), (200, 130), (64, 40)] {
            let b = amostrar::<3>(&i.rgb, 64, 40, [0.0, 0.0, 64.0, 40.0], l, a);
            assert_eq!(b.len(), l * a * 3);
            assert!(b.chunks_exact(3).all(|p| p == [90, 120, 30]));
        }
        // Grande o bastante para dividir em fios: mesmo resultado.
        let g = liso(1200, 700, [10, 200, 77]);
        assert!(amostrar::<3>(&g.rgb, 1200, 700, [3.0, 5.0, 1000.0, 600.0], 800, 480).chunks_exact(3).all(|p| p == [10, 200, 77]));
        assert!(amostrar::<3>(&[], 0, 0, [0.0; 4], 10, 10).is_empty());
    }

    #[test]
    fn mira_igual_ao_print_do_jogo() {
        // Captura feita em 1920x1080 com estilo 4, tamanho 2, espaçamento 1 e espessura 1: braços
        // de 2 pixels e só o pixel do centro vazio.
        let m = Mira { comprimento: 2, espessura: 1, vao: 1, cor: [255, 255, 255, 255], contorno: 0, ponto: false, em_t: false, estilo: 4, altura: 1080, ..mira::ler("CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA", 1080).unwrap() };
        let mut q = cenario(&liso(1920, 1080, [0, 0, 0]), &FULL, 11, 11, 1.0);
        riscar(&mut q, &m, &FULL, 1.0);
        let aceso = |x: usize, y: usize| q.rgb[(y * 11 + x) * 3] == 255;
        let mapa: Vec<String> = (2..9).map(|y| (2..9).map(|x| if aceso(x, y) { '#' } else { '.' }).collect()).collect();
        assert_eq!(mapa, [".......", "...#...", "...#...", ".##.##.", "...#...", "...#...", "......."]);
    }

    #[test]
    fn quatro_por_tres_tem_barras_e_estica() {
        let t = Tela { jogo: (1440, 1080), esticado: false, ..FULL };
        let q = cenario(&liso(1920, 1080, [200, 200, 200]), &t, 960, 540, 0.5);
        let em = |x: usize| q.rgb[(270 * 960 + x) * 3];
        assert_eq!((em(100), em(119), em(121), em(480), em(845)), (0, 0, 200, 200, 0));
        let q = cenario(&liso(1920, 1080, [200, 200, 200]), &Tela { esticado: true, ..t }, 960, 540, 0.5);
        assert!(q.rgb.iter().all(|p| *p == 200));
    }

    #[test]
    fn arma_parada_e_a_propria_captura() {
        let (l, a, _) = visor::arma().map(|r| (r.l as f32, r.a as f32, 0)).unwrap();
        for (u, v) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.2, 0.9)] {
            let p = projetar(u, v, l, a, BASE);
            assert!((p.0 - (CANTO.0 + u * l - 960.0)).abs() < 0.01 && (p.1 - (CANTO.1 + v * a - 540.0)).abs() < 0.01);
        }
        let em = |v| projetar(0.5, 0.5, l, a, v);
        let base = em(BASE);
        assert!(em([68.0, 0.0, 0.0, -1.5]).0 > base.0, "x menor traz a arma para o meio");
        assert!(em([68.0, 2.5, 0.0, 1.0]).1 < base.1, "z maior sobe a arma");
        assert!(em([54.0, 2.5, 0.0, -1.5]).0 < base.0, "fov menor aproxima");
        // Nada de buraco embaixo quando a arma sobe ao máximo.
        let mut q = cenario(&liso(1920, 1080, [0, 255, 0]), &FULL, 960, 540, 0.5);
        arma(&mut q, &visor::arma().unwrap(), [68.0, 2.5, 0.0, 2.0], true);
        let pe = &q.rgb[539 * 960 * 3..];
        assert!(pe[..960 * 3 / 2].chunks_exact(3).filter(|p| *p != [0, 255, 0]).count() > 150, "a arma precisa chegar ao pé da tela");
    }

    #[test]
    fn hud_e_lupa_nao_saem_da_imagem() {
        let m = Atlas::abrir().unwrap();
        let r = Radar::novo(256, 256, [40, 60, 80, 255].repeat(256 * 256), Plano { escala: 5.0, a: Some((0.2, 0.8)), b: None });
        for (t, k, l, a) in [(FULL, 0.4, 768, 432), (Tela { jogo: (1280, 960), esticado: false, ..FULL }, 1.0, 500, 300), (FULL, 4.0, 300, 200)] {
            let mut q = cenario(&liso(1920, 1080, [120, 120, 120]), &t, l, a, k);
            let antes = q.rgb.clone();
            for h in [Hud::default(), Hud { quadrado: true, escala: 1.1, zona_x: 0.8, ..Default::default() }, Hud { centro: false, soma: true, zoom: 0.25, radar: 1.3, cor: 200, ..Default::default() }] {
                hud(&mut q, &m, &h, Some(&r), (0.05, 0.9, 130.0));
            }
            assert_eq!(q.rgb.len(), l * a * 3);
            assert!(k > 0.9 || q.rgb != antes);
        }
        let mi = mira::ler("CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA", 1080).unwrap();
        assert_eq!(lupa(&liso(1920, 1080, [9, 9, 9]), None, &mi, &FULL, 160, 120, 8).rgb.len(), 160 * 120 * 3);
    }

    #[test]
    fn arma_nunca_vira_do_avesso() {
        // Em qualquer ajuste, a peça anda sempre no mesmo sentido: nada de pontas soltas.
        for f in [54.0, 61.0, 68.0] { for x in [-2.5, 0.0, 2.5] { for y in [-2.0, 2.0] { for z in [-2.0, 0.0, 2.0] {
            for j in 0..40 {
                let v = j as f32 / 20.0;
                for i in 0..20 {
                    let (a, b) = (projetar(i as f32 / 20.0, v, 822.0, 460.0, [f, x, y, z]), projetar((i + 1) as f32 / 20.0, v, 822.0, 460.0, [f, x, y, z]));
                    assert!(b.0 > a.0 && b.0 < 700.0, "fov {f} x {x} y {y} z {z}: {a:?} {b:?}");
                }
            }
        } } } }
    }

    #[test]
    fn contraste_da_cor() {
        let q = |c| cenario(&liso(80, 80, c), &FULL, 40, 40, 1.0);
        assert!(contraste([0, 255, 0, 255], &q([200, 170, 120])) > 0.8);
        assert!(contraste([255, 255, 0, 255], &q([230, 215, 90])) < 0.4);
    }

    #[test]
    #[ignore = "precisa do CS2 instalado; grava uma imagem em TAB_FOLHA"]
    fn folha_de_verdade() {
        let c = crate::vpk::Capturas::abrir(&crate::cs2::localizar().unwrap().pasta).unwrap();
        let pasta = std::path::PathBuf::from(std::env::var("TAB_FOLHA").unwrap());
        let m = Atlas::abrir().unwrap();
        let spr = visor::arma().unwrap();
        let mi = Mira { contorno: 1, ..mira::ler("CSGO-P4yuH-FPFL8-2xD9G-n4qUn-QT43L", 960).unwrap() };
        for (n, _, onde) in visor::MAPAS {
            let t0 = std::time::Instant::now();
            let nome = c.areas(n)[0].clone();
            let mut f = c.imagem(&nome).unwrap();
            let t1 = t0.elapsed();
            if nome.starts_with("mira:") { assert!(sem_inimigo(n, &mut f), "{n}: a imagem do jogo mudou") }
            let r = c.radar(n).unwrap();
            let r = Radar::novo(r.0, r.1, r.2, c.plano(n));
            let t2 = std::time::Instant::now();
            let mut q = cenario(&f, &FULL, 1280, 720, 1280.0 / 1920.0);
            let t3 = t2.elapsed();
            arma(&mut q, &spr, BASE, true);
            hud(&mut q, &m, &Hud { cor: 10, escala: 1.02, radar: 1.1, zoom: 0.4, fundo: 0.7, centro: false, soma: true, ..Default::default() }, Some(&r), *onde);
            riscar(&mut q, &mi, &FULL, 1280.0 / 1920.0);
            println!("{n}: abrir {t1:?} fundo {t3:?} resto {:?}", t2.elapsed() - t3);
            let mut e = png::Encoder::new(std::fs::File::create(pasta.join(format!("q-{n}.png"))).unwrap(), 1280, 720);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&q.rgb).unwrap();
        }
    }

    #[test]
    #[ignore = "precisa do CS2 instalado; grava todas as áreas em TAB_FOLHA"]
    fn folha_das_areas() {
        let c = crate::vpk::Capturas::abrir(&crate::cs2::localizar().unwrap().pasta).unwrap();
        let pasta = std::path::PathBuf::from(std::env::var("TAB_FOLHA").unwrap());
        let (b, cabeca) = recortar_inimigo(&c.imagem("mira:ancient").or_else(|| c.imagem(&c.areas("ancient")[0])).unwrap()).unwrap();
        for (n, preferida, _) in visor::MAPAS {
            for nome in visor::areas_boas(n, preferida, c.areas(n)) {
                let (f, alto) = visor::enquadrar(&nome, c.imagem(&nome).unwrap());
                println!("{nome}: {} x {}, {alto:?}", f.largura, f.altura);
                let mut q = cenario(&f, &FULL, 1280, 720, 1280.0 / 1920.0);
                if let Some(h) = alto { q.inimigo(&b, cabeca, h) }
                let mut e = png::Encoder::new(std::fs::File::create(pasta.join(format!("{}.png", nome.replace(':', "-")))).unwrap(), 1280, 720);
                e.set_color(png::ColorType::Rgb);
                e.write_header().unwrap().write_image_data(&q.rgb).unwrap();
            }
        }
    }
}
