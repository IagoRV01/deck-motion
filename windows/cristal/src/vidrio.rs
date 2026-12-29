//! La óptica del cristal: una lámina con el canto convexo que dobla lo que tiene detrás.
//! No depende de Windows.

pub type Color = [f32; 3];
pub const BLANCO: Color = [1.0; 3];
const SOMBRA: Color = [0.3, 0.38, 0.5];

/// Lo que se ve detrás del cristal, en coordenadas de pantalla.
pub struct Fondo {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// Copia reducida y suavizada: sirve de versión desenfocada sin desenfocar píxel a píxel.
    mini: Vec<Color>,
    mw: usize,
    mh: usize,
}

const REDUCCION: usize = 4;

fn separar(p: u32) -> Color {
    [16, 8, 0].map(|s| (p >> s & 255) as f32 / 255.0)
}

pub fn mezclar(a: Color, b: Color, t: f32) -> Color {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn luz(c: Color) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn bilineal(x: f32, y: f32, w: usize, h: usize, leer: impl Fn(usize) -> Color) -> Color {
    let (x, y) = ((x - 0.5).clamp(0.0, (w - 1) as f32), (y - 0.5).clamp(0.0, (h - 1) as f32));
    let (i, j) = (x as usize, y as usize);
    let (di, dj) = ((i + 1 < w) as usize, if j + 1 < h { w } else { 0 });
    let k = j * w + i;
    let arriba = mezclar(leer(k), leer(k + di), x.fract());
    mezclar(arriba, mezclar(leer(k + dj), leer(k + dj + di), x.fract()), y.fract())
}

impl Fondo {
    pub fn nuevo(x: i32, y: i32, w: usize, h: usize, px: Vec<u32>) -> Self {
        assert!(w > 0 && h > 0 && px.len() == w * h);
        let (mw, mh) = (w.div_ceil(REDUCCION), h.div_ceil(REDUCCION));
        let mut mini = Vec::with_capacity(mw * mh);
        for my in 0..mh {
            for mx in 0..mw {
                let (mut s, mut n) = ([0u32; 3], 0);
                for fila in (my * REDUCCION..h.min((my + 1) * REDUCCION)).map(|j| j * w) {
                    for p in &px[fila + mx * REDUCCION..fila + w.min((mx + 1) * REDUCCION)] {
                        s = [s[0] + (p >> 16 & 255), s[1] + (p >> 8 & 255), s[2] + (p & 255)];
                        n += 1;
                    }
                }
                mini.push(s.map(|v| v as f32 / (n * 255) as f32));
            }
        }
        for _ in 0..2 {
            for (paso, largo) in [(1, mw), (mw, mh)] {
                let antes = mini.clone();
                for (k, c) in mini.iter_mut().enumerate() {
                    let i = k / paso % largo;
                    let (a, b) =
                        (antes[k - if i > 0 { paso } else { 0 }], antes[k + if i + 1 < largo { paso } else { 0 }]);
                    *c = [0, 1, 2].map(|q| (a[q] + 2.0 * antes[k][q] + b[q]) / 4.0);
                }
            }
        }
        Fondo { x, y, w, h, px, mini, mw, mh }
    }

    pub fn nitido(&self, x: f32, y: f32) -> Color {
        bilineal(x - self.x as f32, y - self.y as f32, self.w, self.h, |k| separar(self.px[k]))
    }

    pub fn suave(&self, x: f32, y: f32) -> Color {
        let r = REDUCCION as f32;
        bilineal((x - self.x as f32) / r, (y - self.y as f32) / r, self.mw, self.mh, |k| self.mini[k])
    }

    /// Luminosidad media de una zona, para decidir el color de las letras.
    pub fn luz(&self, x: i32, y: i32, w: i32, h: i32) -> f32 {
        let puntos = (0..8).flat_map(|j| (0..16).map(move |i| (i, j)));
        let suma: f32 = puntos
            .map(|(i, j)| {
                luz(self
                    .suave(x as f32 + w as f32 * (i as f32 + 0.5) / 16.0, y as f32 + h as f32 * (j as f32 + 0.5) / 8.0))
            })
            .sum();
        suma / 128.0
    }
}

/// Punto respecto a un borde: distancia (negativa dentro) y dirección hacia fuera.
#[derive(Clone, Copy)]
pub struct Borde {
    pub d: f32,
    pub n: (f32, f32),
}

/// Rectángulo con esquinas de curvatura continua, más suaves que un arco de círculo.
pub fn forma(x: f32, y: f32, w: f32, h: f32, r: f32) -> Borde {
    const P: f32 = 2.5;
    let (cx, cy) = (x - w / 2.0, y - h / 2.0);
    let (sx, sy) = (cx.signum(), cy.signum());
    let (qx, qy) = (cx.abs() - w / 2.0 + r, cy.abs() - h / 2.0 + r);
    if qx > 0.0 && qy > 0.0 {
        let largo = (qx.powf(P) + qy.powf(P)).powf(1.0 / P);
        let (gx, gy) = ((qx / largo).powf(P - 1.0), (qy / largo).powf(P - 1.0));
        let g = gx.hypot(gy);
        return Borde { d: (largo - r) / g, n: (sx * gx / g, sy * gy / g) };
    }
    if qx > qy {
        Borde { d: qx - r, n: (sx, 0.0) }
    } else {
        Borde { d: qy - r, n: (0.0, sy) }
    }
}

const PASOS: usize = 64;

/// Un cristal concreto. Las medidas van en píxeles.
pub struct Vidrio {
    bisel: f32,
    /// Cuánto se desplaza la imagen según lo cerca que se esté del borde (Snell).
    desvio: [f32; PASOS + 1],
    /// De 0 (nítido) a 1 (desenfocado) en la parte plana.
    velo: f32,
    tinte: Color,
    fuerza: f32,
    escala: f32,
}

impl Vidrio {
    pub fn nuevo(bisel: f32, grosor: f32, velo: f32, claro: bool, fuerza: f32, escala: f32) -> Self {
        const INDICE: f32 = 1.5;
        let mut desvio = [0.0; PASOS + 1];
        for (i, v) in desvio.iter_mut().enumerate() {
            // Perfil de la superficie: y = (1 - (1-t)^4)^(1/4), con t = 0 en el borde.
            let u = 1.0 - (i as f32 / PASOS as f32).max(0.004);
            let resto = 1.0 - u.powi(4);
            let entrada = (u.powi(3) / resto.powf(0.75)).atan();
            let salida = (entrada.sin() / INDICE).asin();
            *v = (resto.powf(0.25) * bisel + grosor) * (entrada - salida).tan();
        }
        let tinte = if claro { BLANCO } else { [0.05, 0.06, 0.08] };
        Vidrio { bisel, desvio, velo, tinte, fuerza, escala }
    }

    /// Color del cristal en el punto (x, y) de la pantalla.
    pub fn color(&self, f: &Fondo, x: f32, y: f32, b: Borde) -> Color {
        let t = (-b.d / self.bisel).clamp(0.0, 1.0);
        let i = t * PASOS as f32;
        let k = (i as usize).min(PASOS - 1);
        let desvio = self.desvio[k] + (self.desvio[k + 1] - self.desvio[k]) * (i - k as f32);
        let en = |factor: f32| (x - b.n.0 * desvio * factor, y - b.n.1 * desvio * factor);
        let (sx, sy) = en(1.0);
        let mut c = f.nitido(sx, sy);
        if desvio > 1.0 {
            // El canto separa un poco los colores, como un prisma.
            let ((rx, ry), (ax, ay)) = (en(1.07), en(0.93));
            c = [f.nitido(rx, ry)[0], c[1], f.nitido(ax, ay)[2]];
        }
        c = mezclar(c, f.suave(sx, sy), self.velo * (0.35 + 0.65 * t));
        let gris = luz(c);
        c = c.map(|v| (gris + (v - gris) * 1.35).clamp(0.0, 1.0));
        c = mezclar(c, self.tinte, self.fuerza);

        // Sobre algo claro el reflejo blanco no se ve: ahí el cristal se nota por su sombra.
        let dentro = -b.d / self.escala;
        let claridad = ((luz(c) - 0.6) / 0.4).clamp(0.0, 1.0);
        c = mezclar(c, SOMBRA, claridad * (0.13 + 0.42 * (-dentro.max(0.0) / 4.0).exp()));

        // Reflejo: la luz llega de arriba a la izquierda y sale por la esquina contraria.
        let cara = (b.n.0 * 0.5 + b.n.1 * 0.866).abs();
        let filo = (1.35 - (dentro - 1.0).abs()).clamp(0.0, 1.0);
        c = mezclar(c, BLANCO, filo * (0.16 + 0.74 * cara.powi(3)));
        mezclar(c, BLANCO, (-dentro.max(0.0) / 3.5).exp() * 0.16 * cara)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rampa() -> Fondo {
        // Cada columna, más clara que la anterior.
        Fondo::nuevo(0, 0, 200, 100, (0..200 * 100).map(|k| (k as u32 % 200) * 0x010101).collect())
    }

    #[test]
    fn el_centro_no_dobla_y_el_borde_si() {
        let v = Vidrio::nuevo(20.0, 20.0, 0.0, true, 0.0, 1.0);
        assert!(v.desvio[PASOS].abs() < 0.01);
        assert!(v.desvio[2] > 8.0);
        assert!(v.desvio.windows(2).all(|p| p[1] <= p[0] + 1.5));
    }

    #[test]
    fn el_borde_izquierdo_muestra_lo_de_mas_adentro() {
        let (f, v) = (rampa(), Vidrio::nuevo(20.0, 20.0, 0.0, true, 0.0, 1.0));
        let b = forma(6.0, 50.0, 200.0, 100.0, 20.0);
        assert!(v.color(&f, 6.0, 50.0, b)[1] > f.nitido(12.0, 50.0)[1]);
    }

    #[test]
    fn se_distingue_sobre_blanco() {
        let f = Fondo::nuevo(0, 0, 200, 100, vec![0xFFFFFF; 200 * 100]);
        let v = Vidrio::nuevo(13.0, 15.0, 0.6, true, 0.14, 1.0);
        let en = |y| luz(v.color(&f, 100.0, y, forma(100.0, y, 200.0, 100.0, 20.0)));
        assert!(en(50.0) < 0.95 && en(3.5) < en(50.0) - 0.05);
    }

    #[test]
    fn la_forma_mide_bien_lados_y_esquinas() {
        let b = forma(50.0, 2.0, 100.0, 80.0, 20.0);
        assert!((b.d + 2.0).abs() < 0.01 && b.n == (0.0, -1.0));
        assert!(forma(0.5, 0.5, 100.0, 80.0, 20.0).d > 0.0);
        assert!(forma(50.0, 40.0, 100.0, 80.0, 20.0).d < -20.0);
    }

    #[test]
    fn el_fondo_suave_conserva_un_color_liso() {
        let f = Fondo::nuevo(-5, 3, 31, 17, vec![0x336699; 31 * 17]);
        let c = f.suave(9.0, 12.0);
        assert!((c[0] - 0.2).abs() < 0.01 && (c[2] - 0.6).abs() < 0.01);
        assert!((f.luz(-5, 3, 31, 17) - luz(c)).abs() < 0.01);
    }
}
