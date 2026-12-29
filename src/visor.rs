//! Contas do visualizador: como a mira, o cenário e a arma chegam ao monitor em cada resolução.
//! Tudo acontece dentro da janela do tab. Não existe nada desenhado por cima do jogo.

use crate::{mira::Mira, quadro::Recorte};

/// (mapa, captura que abre primeiro se o jogo não trouxer a de mira, e um lugar no radar:
/// posição de 0 a 1 e para onde o jogador olha). O nome segue o arquivo do jogo.
pub const MAPAS: &[(&str, &str, (f32, f32, f32))] = &[
    ("mirage", "mirage_1", (0.71, 0.71, -115.0)), ("dust2", "dust2_2", (0.86, 0.20, -80.0)), ("inferno", "inferno", (0.47, 0.42, 25.0)), ("nuke", "nuke_4", (0.57, 0.52, 40.0)),
    ("ancient", "ancient_3", (0.29, 0.30, -40.0)), ("anubis", "anubis_3", (0.60, 0.36, 60.0)), ("overpass", "overpass_2", (0.55, 0.30, 90.0)), ("train", "train_3", (0.60, 0.42, -90.0)),
    ("vertigo", "vertigo_2", (0.45, 0.42, -60.0)), ("cache", "cache_4", (0.36, 0.40, -20.0)), ("cbble", "cbble", (0.42, 0.40, 10.0)),
];

/// Onde alguém ficaria de pé em cada foto: x, altura dos pés e tamanho da pessoa, em frações da
/// imagem. Foto sem chão à vista a uma distância boa fica de fora.
const LUGARES: &[(&str, f32, f32, f32)] = &[
    ("mirage_3", 0.50, 0.590, 0.072), ("dust2", 0.50, 0.600, 0.085), ("inferno", 0.48, 0.645, 0.110), ("inferno_1", 0.52, 0.630, 0.105), ("inferno_3", 0.485, 0.615, 0.075),
    ("nuke_4", 0.46, 0.550, 0.095), ("ancient_4", 0.50, 0.565, 0.075), ("anubis_1", 0.485, 0.595, 0.120), ("overpass_1", 0.50, 0.565, 0.100), ("overpass_2", 0.42, 0.630, 0.110),
    ("train_3", 0.43, 0.610, 0.075), ("vertigo_2", 0.50, 0.550, 0.125), ("vertigo_3", 0.375, 0.550, 0.073), ("cache_4", 0.47, 0.610, 0.100), ("cache_1", 0.45, 0.610, 0.095),
    ("cbble", 0.55, 0.725, 0.085),
];

/// Áreas que a prévia oferece num mapa. A imagem de mira da Cache fica de fora: nela o inimigo
/// está quase todo atrás de um balcão.
pub fn areas_boas(mapa: &str, preferida: &str, todas: Vec<String>) -> Vec<String> {
    let mut a: Vec<String> = todas.iter().filter(|n| if n.starts_with("mira:") { mapa != "cache" } else { LUGARES.iter().any(|l| l.0 == n.as_str()) }).cloned().collect();
    a.sort_by_key(|n| (!n.starts_with("mira:"), n != preferida));
    // Se uma atualização do jogo trocar as fotos, mostra o mapa mesmo assim, sem inimigo.
    if a.is_empty() { a.extend(todas.into_iter().next()) }
    a
}

/// Centraliza a câmera na cabeça de quem está no lugar da foto. Devolve a altura da pessoa numa
/// tela de 1080, ou nada se a foto não tem lugar marcado.
pub fn enquadrar(nome: &str, i: crate::vpk::Imagem) -> (crate::vpk::Imagem, Option<f32>) {
    let Some(&(_, x, pes, alto)) = LUGARES.iter().find(|l| l.0 == nome) else { return (i, None) };
    let y = pes - alto * 0.87;
    let s = [x, 1.0 - x, y, 1.0 - y].into_iter().fold(0.5, f32::min) * 2.0;
    let (iw, ih) = (i.largura as f32, i.altura as f32);
    let (l, a) = ((iw * s) as usize, (ih * s) as usize);
    let (x0, y0) = (((x - s / 2.0).max(0.0) * iw) as usize, ((y - s / 2.0).max(0.0) * ih) as usize);
    let rgb = (y0..y0 + a).flat_map(|j| { let k = (j * i.largura as usize + x0) * 3; i.rgb[k..k + l * 3].iter().copied() }).collect();
    (crate::vpk::Imagem { largura: l as _, altura: a as _, rgb }, Some(alto / s * 1080.0))
}

/// Resolução do jogo e do monitor, e se a imagem é esticada até as bordas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tela {
    pub jogo: (u32, u32),
    pub monitor: (u32, u32),
    pub esticado: bool,
}

impl Tela {
    /// Quantos pixels do monitor cada pixel do jogo ocupa, na horizontal e na vertical.
    pub fn escala(&self) -> (f32, f32) {
        let y = self.monitor.1 as f32 / self.jogo.1 as f32;
        let x = self.monitor.0 as f32 / self.jogo.0 as f32;
        if self.esticado { (x, y) } else { let m = x.min(y); (m, m) }
    }
    /// Área que o jogo ocupa no monitor.
    pub fn area(&self) -> (f32, f32) {
        let e = self.escala();
        (self.jogo.0 as f32 * e.0, self.jogo.1 as f32 * e.1)
    }
    /// Fração da captura 16:9 que se vê: em 4:3 o CS2 corta as laterais.
    pub fn recorte(&self) -> f32 {
        ((self.jogo.0 as f32 / self.jogo.1 as f32) / (16.0 / 9.0)).min(1.0)
    }
}

/// Um pedaço da mira, em pixels do jogo a partir do centro da tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Forma {
    /// x0, y0, x1, y1
    Ret([f32; 4]),
    /// Centro, raio de dentro, raio de fora e quanto de cada quarto aparece (1 é o anel inteiro)
    Anel(f32, f32, f32, f32),
}

impl Forma {
    pub fn caixa(&self) -> [f32; 4] {
        match *self { Forma::Ret(r) => r, Forma::Anel(c, _, r, _) => [c - r, c - r, c + r, c + r] }
    }
    pub fn tem(&self, x: f32, y: f32) -> bool {
        match *self {
            Forma::Ret(r) => x >= r[0] && x < r[2] && y >= r[1] && y < r[3],
            Forma::Anel(c, r0, r1, parte) => {
                let (x, y) = ((x - c).abs(), (y - c).abs());
                let d = x.hypot(y);
                // Quarto por quarto, a partir da diagonal
                d >= r0 && d < r1 && (parte >= 1.0 || (y.atan2(x) - std::f32::consts::FRAC_PI_4).abs() <= std::f32::consts::FRAC_PI_4 * parte)
            }
        }
    }
    fn cresce(&self, n: f32, m: f32) -> Forma {
        match *self { Forma::Ret(r) => Forma::Ret([r[0] - n, r[1] - n, r[2] + m, r[3] + m]), Forma::Anel(c, a, b, p) => Forma::Anel(c, (a - n).max(0.0), b + m, p) }
    }
}

/// Estilos do menu do CS2, na ordem dele: (`cl_crosshairstyle`, nome).
pub const ESTILOS: [(u8, &str); 10] = [
    (4, "Cruz estática"), (3, "Círculo estático"), (8, "Quadrado estático"), (6, "Apenas ponto"), (9, "Quadrante estático"),
    (0, "Cruz dinâmica"), (1, "Círculo dinâmico"), (2, "Cruz dinâmica (clássica)"), (5, "Cruz dinâmica (antiga)"), (7, "Quadrante dinâmico"),
];

/// A mira parada, em pixels inteiros do jogo, do fundo para a frente.
///
/// O espaçamento é a abertura inteira entre braços opostos, e não a distância até o centro:
/// conferido numa captura do jogo (tamanho 2, espaçamento 1, espessura 1 dão 5 pixels de ponta
/// a ponta). Se a paridade não bate com a espessura, abre um pixel para continuar simétrica.
pub fn formas(m: &Mira, altura: u32) -> Vec<(Forma, [u8; 4])> {
    // O CS2 reescala a mira a partir da altura em que ela foi feita.
    let f = altura as f32 / m.altura.max(1) as f32;
    let px = |v: f32| (v * f).round();
    let (c, e) = (px(m.comprimento as f32), px(m.espessura as f32).max(1.0));
    let mut v = px(m.vao as f32);
    if (v - e) as i32 % 2 != 0 { v += 1.0 }
    let (b0, v0) = (-(e / 2.0).floor(), -(v / 2.0).floor());
    let (b1, v1) = (b0 + e, v0 + v);
    let mut r = vec![];
    let bracos = matches!(m.estilo, 0 | 2 | 4 | 5 | 7) || m.estilo > 9;
    if bracos && c > 0.0 {
        if !m.em_t { r.push(Forma::Ret([b0, v0 - c, b1, v0])) }
        r.extend([Forma::Ret([b0, v1, b1, v1 + c]), Forma::Ret([v0 - c, b0, v0, b1]), Forma::Ret([v1, b0, v1 + c, b1])]);
    }
    // Nos dinâmicos, o anel mostra a abertura da arma: parada, fica logo depois dos braços.
    let centro = (v0 + v1) / 2.0;
    let raio = (v.max(0.0) / 2.0).max(0.5);
    match m.estilo {
        3 => r.push(Forma::Anel(centro, raio, raio + e, 1.0)),
        1 => r.push(Forma::Anel(centro, px(9.0), px(9.0) + e, 1.0)),
        7 => r.push(Forma::Anel(centro, raio + c + px(3.0), raio + c + px(3.0) + e, 0.5)),
        8 => { let (a, z) = (v0 - e, v1 + e); r.extend([Forma::Ret([a, a, z, v0]), Forma::Ret([a, v1, z, z]), Forma::Ret([a, v0, v0, v1]), Forma::Ret([v1, v0, z, v1])]) }
        9 => r.push(Forma::Anel(centro, raio, raio + e, (m.divisao as f32 / 100.0).clamp(0.05, 1.0))),
        _ => {}
    }
    if m.ponto || m.estilo == 6 { r.push(Forma::Ret([b0, b0, b1, b1])) }
    // Meio contorno: só em cima e à esquerda.
    let n = f.round().max(1.0);
    let fundo: Vec<_> = if m.contorno > 0 { r.iter().map(|x| (x.cresce(n, if m.contorno == 1 { n } else { 0.0 }), m.cor_contorno)).collect() } else { vec![] };
    fundo.into_iter().chain(r.into_iter().map(|x| (x, m.cor))).collect()
}

/// Captura da AK em primeira pessoa, na mão esquerda, já sem o fundo.
static AK: &[u8] = include_bytes!("../ui/ak.png");

pub fn arma() -> Option<Recorte> {
    let mut l = png::Decoder::new(std::io::Cursor::new(AK)).read_info().ok()?;
    let mut b = vec![0; l.output_buffer_size()?];
    let i = l.next_frame(&mut b).ok()?;
    (i.color_type == png::ColorType::Rgba).then(|| Recorte::de_rgba(i.width as usize, i.height as usize, b))
}

/// A melhor imagem de um mapa que o CS2 instalado traz. Mapa sem imagem usa a da Mirage.
pub fn imagem_do_mapa(jogo: &std::path::Path, mapa: &str, limpa: bool) -> Option<crate::vpk::Imagem> {
    let c = crate::vpk::Capturas::abrir(jogo)?;
    let um = |m: &str| {
        let a = c.areas(m);
        let certa = MAPAS.iter().find(|x| x.0 == m).map(|x| x.1.to_string());
        let nome = a.iter().find(|x| x.starts_with("mira:")).or_else(|| a.iter().find(|x| Some(*x) == certa.as_ref())).or(a.first())?;
        let mut i = c.imagem(nome)?;
        if limpa && nome.starts_with("mira:") { crate::quadro::sem_inimigo(m, &mut i); }
        Some(i)
    };
    um(mapa).or_else(|| um("mirage"))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mira;

    const FULL: Tela = Tela { jogo: (1920, 1080), monitor: (1920, 1080), esticado: true };

    #[test]
    fn quatro_por_tres_esticado_engorda_na_horizontal() {
        let t = Tela { jogo: (1280, 960), ..FULL };
        assert_eq!(t.escala(), (1.5, 1.125));
        assert_eq!(t.area(), (1920.0, 1080.0));
        assert_eq!(t.recorte(), 0.75);
        let t = Tela { esticado: false, ..t };
        assert_eq!((t.escala(), t.area()), ((1.125, 1.125), (1440.0, 1080.0)));
    }

    #[test]
    fn mira_na_escala_do_jogo() {
        // ropz: 4, 1 e 2 feitos em 1080p. Vão par com espessura ímpar abre um pixel.
        let m = mira::ler("CSGO-qUwva-wZeXs-uK5dJ-3OHq2-WsdqA", 1080).unwrap();
        let r = formas(&m, 1080);
        assert_eq!(r.len(), 4);
        assert_eq!((r[0].0, r[1].0), (Forma::Ret([0.0, -5.0, 1.0, -1.0]), Forma::Ret([0.0, 2.0, 1.0, 6.0])));
        // O dobro da altura dobra tudo.
        assert_eq!(formas(&m, 2160)[1].0, Forma::Ret([-1.0, 2.0, 1.0, 10.0]));
        let t = Mira { em_t: true, ponto: true, contorno: 1, ..m.clone() };
        assert_eq!(formas(&t, 1080).len(), 8);
        // Meio contorno não passa da direita nem de baixo.
        let meio = formas(&Mira { contorno: 2, ..m.clone() }, 1080);
        assert_eq!(meio[1].0, Forma::Ret([-1.0, 1.0, 1.0, 6.0]));
        for (e, _) in ESTILOS {
            let f = formas(&Mira { estilo: e, divisao: 40, ..m.clone() }, 1080);
            assert!(!f.is_empty(), "estilo {e} não desenha nada");
        }
    }

    #[test]
    fn camera_centraliza_a_cabeca() {
        for (n, _, pes, alto) in LUGARES {
            let i = crate::vpk::Imagem { largura: 1920, altura: 1080, rgb: vec![9; 1920 * 1080 * 3] };
            let (q, h) = enquadrar(n, i);
            let h = h.unwrap();
            assert!(q.largura >= 1250 && (60.0..160.0).contains(&h), "{n}: {} {h}", q.largura);
            assert!((q.largura as f32 / q.altura as f32 - 16.0 / 9.0).abs() < 0.01);
            assert!(pes - alto > 0.4, "{n}");
        }
        for m in MAPAS { assert!(areas_boas(m.0, m.1, vec![format!("{}_9", m.0)]).len() == 1) }
        assert_eq!(areas_boas("cache", "cache_4", ["mira:cache", "cache_1", "cache_3", "cache_4"].map(String::from).to_vec()), ["cache_4", "cache_1"]);
    }

    #[test]
    fn anel_em_quartos() {
        let a = Forma::Anel(0.0, 4.0, 6.0, 0.5);
        assert!(a.tem(3.6, 3.6) && a.tem(-3.6, 3.6) && !a.tem(5.0, 0.0) && !a.tem(1.0, 1.0) && !a.tem(9.0, 9.0));
    }

    #[test]
    fn arma_sem_verde() {
        let r = arma().unwrap();
        assert!(r.l > 700 && r.px.len() == r.l * r.a * 4);
        assert!(r.px.chunks_exact(4).filter(|p| p[3] == 0).count() > 100_000, "fundo recortado");
        assert!(r.px.chunks_exact(4).all(|p| p[1] <= p[0].max(p[2]).saturating_add(1)), "sobrou verde");
    }
}
