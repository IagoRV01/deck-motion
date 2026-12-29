//! El marco de cristal de una ventana. No depende de Windows.

use crate::vidrio::{forma, luz, mezclar, Borde, Color, Fondo, Vidrio, BLANCO};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Minimizar,
    Maximizar,
    Cerrar,
}

pub struct Marco<'a> {
    pub ancho: i32,
    pub alto: i32,
    /// Alto de la franja superior: la del título o, sin título, la de un borde.
    pub arriba: i32,
    pub escala: f32,
    pub activo: bool,
    pub botones: &'a [Boton],
    pub encima: Option<Boton>,
}

/// Medidas en píxeles a escala 1.
pub const BORDE: f32 = 8.0;
pub const TITULO: f32 = 42.0;
pub const RADIO: f32 = 22.0;
pub const RADIO_CONTENIDO: f32 = 13.0;
const RADIO_BOTON: f32 = 13.0;
const CELESTE: Color = [0.204, 0.714, 0.894];
const OSCURO: Color = [0.08, 0.1, 0.13];
const ROJO: Color = [1.0, 0.27, 0.23];

fn trazo(d: f32, g: f32) -> f32 {
    (g / 2.0 + 0.5 - d.abs()).clamp(0.0, 1.0)
}

fn segmento(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

impl Marco<'_> {
    fn centro(&self, i: usize) -> (f32, f32) {
        let paso = (RADIO_BOTON * 2.0 + 8.0) * self.escala;
        let desde_el_final = (self.botones.len() - 1 - i) as f32;
        (self.ancho as f32 - 24.0 * self.escala - paso * desde_el_final, self.arriba as f32 / 2.0)
    }

    pub fn boton_en(&self, x: i32, y: i32) -> Option<Boton> {
        let r = (RADIO_BOTON + 2.0) * self.escala;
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
        ((20.0 * self.escala) as i32, (fin - 20.0 * self.escala) as i32)
    }

    /// `fondo` es lo que hay detrás del marco, y `letras`, la cobertura del título en las
    /// primeras filas. El resultado es opaco: el fondo ya va dibujado, doblado por el cristal.
    pub fn pintar(&self, fondo: &Fondo, letras: &[u8]) -> Vec<u32> {
        let (w, h, e) = (self.ancho as f32, self.alto as f32, self.escala);
        let (borde, arriba) = (BORDE * e, self.arriba as f32);
        let claro = fondo.luz(fondo.x, fondo.y, self.ancho / 2, self.arriba) > 0.5;
        let tinta: Color = if claro { OSCURO } else { BLANCO };
        let tinte = if self.activo { 0.14 } else { 0.24 };
        let lamina = Vidrio::nuevo(13.0 * e, 15.0 * e, 0.62, claro, tinte, e);
        let gota = Vidrio::nuevo(8.0 * e, 9.0 * e, 0.25, true, if claro { 0.42 } else { 0.16 }, e);
        let centros: Vec<(f32, f32)> = (0..self.botones.len()).map(|i| self.centro(i)).collect();
        let hueco = (RADIO_CONTENIDO + 1.0) * e;
        let mut salida = Vec::with_capacity((self.ancho * self.alto) as usize);
        for py in 0..self.alto {
            for px in 0..self.ancho {
                let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                // Lo que tapa el contenido de la ventana no se calcula: así estirarla va fluido.
                if x > borde + hueco && x < w - borde - hueco && y > arriba + hueco && y < h - borde - hueco {
                    salida.push(0xFF00_0000);
                    continue;
                }
                let (fx, fy) = (fondo.x as f32 + x, fondo.y as f32 + y);
                let fuera = forma(x, y, w, h, RADIO * e);
                let detras = fondo.nitido(fx, fy);
                let mut c = detras;
                if fuera.d < 0.5 {
                    // El canto interior, junto al contenido, también es curvo.
                    let i = forma(x - borde, y - arriba, w - 2.0 * borde, h - arriba - borde, RADIO_CONTENIDO * e);
                    let interior = Borde { d: -i.d, n: (-i.n.0, -i.n.1) };
                    c = lamina.color(fondo, fx, fy, if interior.d > fuera.d { interior } else { fuera });
                    if y < arriba {
                        let letra = letras.get((py * self.ancho + px) as usize).copied().unwrap_or(0);
                        c = mezclar(c, tinta, letra as f32 / 255.0 * if self.activo { 1.0 } else { 0.6 });
                        for (&b, &m) in self.botones.iter().zip(&centros) {
                            c = self.boton(c, &gota, fondo, b, m, (x, y));
                        }
                    }
                    c = mezclar(detras, c, (0.5 - fuera.d).clamp(0.0, 1.0));
                }
                let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
                salida.push(0xFF00_0000 | r << 16 | g << 8 | b);
            }
        }
        salida
    }

    fn boton(&self, c: Color, gota: &Vidrio, f: &Fondo, b: Boton, (cx, cy): (f32, f32), (x, y): (f32, f32)) -> Color {
        let (e, r) = (self.escala, RADIO_BOTON * self.escala);
        let (dx, dy) = (x - cx, y - cy);
        let largo = dx.hypot(dy);
        if largo > r + 1.0 {
            return c;
        }
        let borde = Borde { d: largo - r, n: (dx / largo.max(0.01), dy / largo.max(0.01)) };
        let encima = self.encima == Some(b);
        let mut g = gota.color(f, f.x as f32 + x, f.y as f32 + y, borde);
        if encima {
            g = mezclar(g, if b == Boton::Cerrar { ROJO } else { CELESTE }, 0.72);
        }
        let s = 3.9 * e;
        let glifo = match b {
            Boton::Minimizar => segmento(x, y, (cx - s, cy), (cx + s, cy)),
            Boton::Maximizar => forma(dx + s, dy + s, s * 2.0, s * 2.0, 2.2 * e).d,
            Boton::Cerrar => segmento(dx, dy, (-s, -s), (s, s)).min(segmento(dx, dy, (s, -s), (-s, s))),
        };
        let tinta = if encima || luz(g) < 0.55 { BLANCO } else { OSCURO };
        mezclar(c, mezclar(g, tinta, trazo(glifo, 1.6 * e)), (0.5 - borde.d).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TRES: [Boton; 3] = [Boton::Minimizar, Boton::Maximizar, Boton::Cerrar];

    fn marco(botones: &[Boton]) -> Marco<'_> {
        Marco { ancho: 300, alto: 200, arriba: 42, escala: 1.0, activo: true, botones, encima: None }
    }

    fn gris(v: u32) -> Fondo {
        Fondo::nuevo(10, 20, 300, 200, vec![v * 0x010101; 300 * 200])
    }

    #[test]
    fn la_esquina_deja_ver_el_fondo() {
        let p = marco(&TRES).pintar(&gris(90), &[]);
        assert_eq!(p.len(), 300 * 200);
        assert_eq!(p[0], 0xFF5A_5A5A);
        assert_eq!(p[100 * 300 + 150], 0xFF00_0000);
    }

    #[test]
    fn las_letras_se_adaptan_al_fondo() {
        let m = marco(&[]);
        let letra = |v| m.pintar(&gris(v), &[255; 300 * 42])[21 * 300 + 150] & 255;
        assert!(letra(20) > 200 && letra(240) < 60);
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
