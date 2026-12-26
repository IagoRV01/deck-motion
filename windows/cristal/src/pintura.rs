//! Dibuja el marco de cristal. No depende de Windows: devuelve píxeles BGRA con el alfa ya
//! multiplicado, y Windows pone detrás el fondo desenfocado.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Minimizar,
    Maximizar,
    Cerrar,
}

pub struct Marco<'a> {
    pub ancho: i32,
    pub alto: i32,
    pub escala: f32,
    pub activo: bool,
    pub claro: bool,
    pub botones: &'a [Boton],
    pub encima: Option<Boton>,
}

/// Medidas en píxeles a escala 1.
pub const BORDE: f32 = 7.0;
pub const TITULO: f32 = 36.0;
pub const RADIO: f32 = 17.0;
const RADIO_BOTON: f32 = 10.0;

type Color = [f32; 3];
const BLANCO: Color = [1.0, 1.0, 1.0];
const CELESTE: Color = [0.204, 0.714, 0.894];

/// Distancia con signo a un rectángulo redondeado: negativa dentro.
fn distancia(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - w / 2.0).abs() - w / 2.0 + r, (y - h / 2.0).abs() - h / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Cuánto cubre un trazo de grosor `g` a distancia `d`, con el canto suavizado.
fn trazo(d: f32, g: f32) -> f32 {
    (g / 2.0 + 0.5 - d.abs()).clamp(0.0, 1.0)
}

fn segmento(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// Píxel con alfa premultiplicado sobre el que se van poniendo capas.
struct Pixel {
    c: Color,
    a: f32,
}

impl Pixel {
    fn capa(&mut self, color: Color, a: f32) {
        for (c, n) in self.c.iter_mut().zip(color) {
            *c = n * a + *c * (1.0 - a);
        }
        self.a = a + self.a * (1.0 - a);
    }

    fn bgra(&self) -> u32 {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        b(self.a) << 24 | b(self.c[0]) << 16 | b(self.c[1]) << 8 | b(self.c[2])
    }
}

impl Marco<'_> {
    fn centro(&self, i: usize) -> (f32, f32) {
        let paso = (RADIO_BOTON * 2.0 + 7.0) * self.escala;
        let desde_el_final = (self.botones.len() - 1 - i) as f32;
        (self.ancho as f32 - 20.0 * self.escala - paso * desde_el_final, TITULO * self.escala / 2.0)
    }

    pub fn boton_en(&self, x: i32, y: i32) -> Option<Boton> {
        let r = (RADIO_BOTON + 3.0) * self.escala;
        (0..self.botones.len())
            .find(|&i| {
                let (cx, cy) = self.centro(i);
                (x as f32 - cx).hypot(y as f32 - cy) <= r
            })
            .map(|i| self.botones[i])
    }

    /// Lo que pueden ocupar las letras del título, en píxeles.
    pub fn hueco_titulo(&self) -> (i32, i32) {
        let fin = if self.botones.is_empty() { self.ancho as f32 } else { self.centro(0).0 };
        ((18.0 * self.escala) as i32, (fin - 16.0 * self.escala) as i32)
    }

    /// `letras` trae la cobertura (0 a 255) del título en las primeras filas.
    pub fn pintar(&self, letras: &[u8]) -> Vec<u32> {
        let (w, h, e) = (self.ancho as f32, self.alto as f32, self.escala);
        let titulo = TITULO * e;
        let tinta: Color = if self.claro { [0.13, 0.2, 0.25] } else { BLANCO };
        // Lo que tapa el contenido de la ventana no se calcula: así estirarla va fluido.
        let m = (RADIO + BORDE) * e;
        let mut salida = Vec::with_capacity((self.ancho * self.alto) as usize);
        for py in 0..self.alto {
            for px in 0..self.ancho {
                let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                let tapado = x > m && x < w - m && y > titulo + m && y < h - m;
                let d = distancia(x, y, w, h, RADIO * e);
                if tapado || d > 0.5 {
                    salida.push(0);
                    continue;
                }
                let mut p = Pixel { c: [0.0; 3], a: 0.0 };

                // Cuerpo: blanco translúcido, con el corte de brillo a media altura.
                let base = if self.claro { 0.62 } else { 0.10 };
                let t = (y / titulo).min(1.0);
                let brillo = if t < 0.5 { 0.30 - 0.32 * t } else { 0.02 + 0.10 * (t - 0.5) };
                p.capa(BLANCO, base + if self.claro { brillo } else { brillo * 0.6 });

                // Canto de lente: más luz arriba a la izquierda y abajo a la derecha.
                let dentro = -d / e;
                let lado = ((x / w - 0.5) + (y / h - 0.5)).abs();
                p.capa(BLANCO, (-dentro / 2.6).exp() * (0.35 + 0.55 * lado));

                let (linea, fuerza) = if self.activo { (CELESTE, 0.95) } else { ([0.72, 0.78, 0.81], 0.8) };
                p.capa(BLANCO, trazo(d + 3.0 * e, 1.2 * e) * if self.claro { 0.85 } else { 0.35 });
                p.capa(linea, trazo(d + 1.1 * e, 1.9 * e) * fuerza);

                if y < titulo {
                    for (i, &b) in self.botones.iter().enumerate() {
                        self.boton(&mut p, b, self.centro(i), x, y, tinta);
                    }
                    let letra = letras.get((py * self.ancho + px) as usize).copied().unwrap_or(0);
                    p.capa(tinta, letra as f32 / 255.0 * if self.activo { 1.0 } else { 0.6 });
                }

                let canto = (0.5 - d).clamp(0.0, 1.0);
                p.c.iter_mut().for_each(|c| *c *= canto);
                p.a *= canto;
                salida.push(p.bgra());
            }
        }
        salida
    }

    fn boton(&self, p: &mut Pixel, b: Boton, (cx, cy): (f32, f32), x: f32, y: f32, tinta: Color) {
        let (e, r) = (self.escala, RADIO_BOTON * self.escala);
        let d = (x - cx).hypot(y - cy) - r;
        if d > 1.0 {
            return;
        }
        let encima = self.encima == Some(b);
        let relleno = (0.5 - d).clamp(0.0, 1.0);
        let alto = (y - cy) / r;
        let blanco = if self.claro { 0.62 } else { 0.16 } + if alto < 0.0 { 0.26 } else { 0.0 };
        p.capa(
            if encima { CELESTE } else { BLANCO },
            relleno * if encima { 0.95 - 0.2 * alto.min(0.0).abs() } else { blanco },
        );
        p.capa(if encima { BLANCO } else { CELESTE }, trazo(d + 0.8 * e, 1.3 * e) * 0.85);

        let s = 3.6 * e;
        let glifo = match b {
            Boton::Minimizar => segmento(x, y, (cx - s, cy + s * 0.6), (cx + s, cy + s * 0.6)),
            Boton::Maximizar => distancia(x - cx + s, y - cy + s, s * 2.0, s * 2.0, 1.5 * e).abs(),
            Boton::Cerrar => segmento(x, y, (cx - s, cy - s), (cx + s, cy + s)).min(segmento(
                x,
                y,
                (cx + s, cy - s),
                (cx - s, cy + s),
            )),
        };
        p.capa(if encima { BLANCO } else { tinta }, trazo(glifo, 1.6 * e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TRES: [Boton; 3] = [Boton::Minimizar, Boton::Maximizar, Boton::Cerrar];

    fn marco(botones: &[Boton]) -> Marco<'_> {
        Marco { ancho: 300, alto: 200, escala: 1.0, activo: true, claro: true, botones, encima: None }
    }

    #[test]
    fn esquinas_vacias_y_titulo_translucido() {
        let p = marco(&TRES).pintar(&[]);
        assert_eq!(p.len(), 300 * 200);
        assert_eq!(p[0], 0);
        let alfa = p[26 * 300 + 150] >> 24;
        assert_eq!(p[100 * 300 + 150], 0);
        assert!((60..200).contains(&alfa), "alfa {alfa}");
    }

    #[test]
    fn el_color_nunca_supera_al_alfa() {
        for v in marco(&TRES).pintar(&[255; 300 * 36]) {
            let a = v >> 24;
            assert!([16, 8, 0].iter().all(|s| (v >> s & 255) <= a));
        }
    }

    #[test]
    fn cada_boton_responde_en_su_sitio() {
        let m = marco(&TRES);
        for (i, &b) in TRES.iter().enumerate() {
            let (x, y) = m.centro(i);
            assert_eq!(m.boton_en(x as i32, y as i32), Some(b));
        }
        assert_eq!(m.boton_en(40, 18), None);
        assert_eq!(marco(&[]).boton_en(280, 18), None);
    }
}
