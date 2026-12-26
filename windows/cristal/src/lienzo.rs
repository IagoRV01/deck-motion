//! Lienzo con transparencia y las pocas figuras que hacen falta. No depende de Windows.

use crate::vidrio::{forma, Color, Fondo, Vidrio};

/// Quien sabe escribir: devuelve la cobertura (0 a 255) del texto en una caja de w por h.
pub trait Letras {
    fn mascara(&self, texto: &str, w: i32, h: i32, tipo: Tipo) -> Vec<u8>;
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lado {
    Izquierda,
    Centro,
    Derecha,
}

#[derive(Clone, Copy)]
pub struct Tipo {
    pub alto: f32,
    pub negrita: bool,
    pub lado: Lado,
    /// Varias líneas desde arriba, en vez de una centrada en vertical.
    pub parrafo: bool,
}

/// Rectángulo en unidades lógicas: x, y, ancho, alto.
pub type Caja = [f32; 4];

pub fn dentro(c: Caja, x: f32, y: f32) -> bool {
    x >= c[0] && y >= c[1] && x < c[0] + c[2] && y < c[1] + c[3]
}

/// Las coordenadas de las figuras son lógicas: el lienzo aplica la escala y el margen.
pub struct Lienzo {
    pub w: i32,
    pub h: i32,
    pub escala: f32,
    pub margen: f32,
    px: Vec<[f32; 4]>,
}

impl Lienzo {
    pub fn nuevo(ancho: f32, alto: f32, escala: f32, margen: f32) -> Self {
        let lado = |v: f32| ((v + 2.0 * margen) * escala).round() as i32;
        let (w, h) = (lado(ancho), lado(alto));
        Lienzo { w, h, escala, margen, px: vec![[0.0; 4]; (w * h) as usize] }
    }

    fn capa(&mut self, k: usize, color: Color, a: f32) {
        let p = &mut self.px[k];
        for i in 0..3 {
            p[i] = color[i] * a + p[i] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }

    /// Recorre los píxeles de una caja; `f` recibe el punto lógico y da color y opacidad.
    pub fn llenar(&mut self, c: Caja, f: impl Fn(f32, f32) -> (Color, f32)) {
        let (e, m) = (self.escala, self.margen);
        let lim = |v: f32, max: i32| (((v + m) * e) as i32).clamp(0, max);
        let (x0, x1) = (lim(c[0] - 1.0, self.w), lim(c[0] + c[2] + 2.0, self.w));
        for py in lim(c[1] - 1.0, self.h)..lim(c[1] + c[3] + 2.0, self.h) {
            for px in x0..x1 {
                let (color, a) = f((px as f32 + 0.5) / e - m, (py as f32 + 0.5) / e - m);
                if a > 0.0 {
                    self.capa((py * self.w + px) as usize, color, a.min(1.0));
                }
            }
        }
    }

    /// Figura definida por su distancia al borde.
    fn figura(&mut self, c: Caja, color: Color, a: f32, d: impl Fn(f32, f32) -> f32) {
        let e = self.escala;
        self.llenar(c, |x, y| (color, a * (0.5 - d(x, y) * e).clamp(0.0, 1.0)));
    }

    pub fn placa(&mut self, c: Caja, r: f32, color: Color, a: f32) {
        self.figura(c, color, a, |x, y| forma(x - c[0], y - c[1], c[2], c[3], r).d);
    }

    pub fn disco(&mut self, x: f32, y: f32, r: f32, color: Color, a: f32) {
        self.figura([x - r, y - r, 2.0 * r, 2.0 * r], color, a, |px, py| (px - x).hypot(py - y) - r);
    }

    pub fn linea(&mut self, p: (f32, f32), q: (f32, f32), g: f32, color: Color, a: f32) {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let caja = [p.0.min(q.0) - g, p.1.min(q.1) - g, dx.abs() + 2.0 * g, dy.abs() + 2.0 * g];
        self.figura(caja, color, a, |x, y| {
            let t = (((x - p.0) * dx + (y - p.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            (x - p.0 - t * dx).hypot(y - p.1 - t * dy) - g / 2.0
        });
    }

    /// Arco de anillo desde arriba y en el sentido del reloj; `parte` va de 0 a 1.
    pub fn arco(&mut self, (x, y): (f32, f32), r: f32, g: f32, parte: f32, color: Color, a: f32) {
        let fin = parte * std::f32::consts::TAU;
        let punta = (x + r * fin.sin(), y - r * fin.cos());
        let t = r + g;
        self.figura([x - t, y - t, 2.0 * t, 2.0 * t], color, a, |px, py| {
            let (dx, dy) = (px - x, py - y);
            let giro = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
            let centro = if giro <= fin || parte >= 1.0 {
                (dx.hypot(dy) - r).abs()
            } else {
                (px - punta.0).hypot(py - punta.1).min(dx.hypot(dy + r))
            };
            centro - g / 2.0
        });
    }

    pub fn texto(&mut self, l: &dyn Letras, texto: &str, c: Caja, tipo: Tipo, color: Color, a: f32) {
        let e = self.escala;
        let [x, y] = [c[0], c[1]].map(|v| ((v + self.margen) * e).round() as i32);
        let [w, h] = [c[2], c[3]].map(|v| (v * e).round() as i32);
        let m = l.mascara(texto, w, h, Tipo { alto: tipo.alto * e, ..tipo });
        for (k, &v) in m.iter().enumerate().filter(|(_, &v)| v > 0) {
            let (px, py) = (x + k as i32 % w, y + k as i32 / w);
            if px >= 0 && py >= 0 && px < self.w && py < self.h {
                self.capa((py * self.w + px) as usize, color, v as f32 / 255.0 * a);
            }
        }
    }

    /// Lámina de cristal con sombra. (`ox`, `oy`) es la esquina del lienzo en la pantalla.
    pub fn cristal(&mut self, c: Caja, r: f32, v: &Vidrio, f: &Fondo, (ox, oy): (i32, i32)) {
        let (e, m) = (self.escala, self.margen);
        self.llenar([-m, -m, self.w as f32 / e, self.h as f32 / e], |x, y| {
            let sombra = forma(x - c[0], y - c[1] - 3.0, c[2], c[3], r).d;
            ([0.0; 3], 0.24 * (1.0 - (sombra + 2.0) / m.max(1.0)).clamp(0.0, 1.0).powi(2))
        });
        self.llenar(c, |x, y| {
            let mut b = forma(x - c[0], y - c[1], c[2], c[3], r);
            b.d *= e;
            let a = (0.5 - b.d).clamp(0.0, 1.0);
            if a == 0.0 {
                return ([0.0; 3], 0.0);
            }
            (v.color(f, ox as f32 + (x + m) * e, oy as f32 + (y + m) * e, b), a)
        });
    }

    /// Píxeles BGRA con el alfa ya multiplicado.
    pub fn bgra(&self) -> Vec<u32> {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        self.px.iter().map(|p| b(p[3]) << 24 | b(p[0]) << 16 | b(p[1]) << 8 | b(p[2])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_escala_y_el_margen_mueven_las_figuras() {
        let mut l = Lienzo::nuevo(10.0, 10.0, 2.0, 5.0);
        assert_eq!((l.w, l.h), (40, 40));
        l.disco(5.0, 5.0, 3.0, [1.0; 3], 1.0);
        let p = l.bgra();
        assert_eq!(p[20 * 40 + 20], 0xFFFF_FFFF);
        assert_eq!(p[0], 0);
    }

    #[test]
    fn medio_arco_pinta_solo_la_derecha() {
        let mut l = Lienzo::nuevo(40.0, 40.0, 1.0, 0.0);
        l.arco((20.0, 20.0), 14.0, 4.0, 0.5, [1.0; 3], 1.0);
        let p = l.bgra();
        assert!(p[20 * 40 + 34] >> 24 > 200);
        assert_eq!(p[20 * 40 + 6], 0);
    }
}
