//! El aspecto de cada widget y del panel para elegirlos. No depende de Windows.

use crate::{
    datos::{cielo, recordatorios, Cielo, Momento, Prevision, MESES},
    lienzo::{dentro, Caja, Lado, Letras, Lienzo, Tipo},
    opciones::{Opciones, Widget, PEQUEÑO},
    vidrio::{Color, Fondo, Vidrio, BLANCO},
};
use std::f32::consts::TAU;

/// Hueco alrededor de cada lámina para su sombra.
pub const MARGEN: f32 = 12.0;
pub const RADIO: f32 = 30.0;
const OSCURO: Color = [0.07, 0.08, 0.1];
const ROJO: Color = [1.0, 0.27, 0.23];
const NARANJA: Color = [1.0, 0.58, 0.04];
const AMARILLO: Color = [1.0, 0.8, 0.1];
const VERDE: Color = [0.2, 0.78, 0.35];
const AZUL: Color = [0.2, 0.62, 1.0];
const AGUA: Color = [0.35, 0.78, 1.0];

/// Todo lo que los widgets saben ahora mismo.
#[derive(Default)]
pub struct Informe {
    pub ahora: Momento,
    /// Ciudad y su hora local.
    pub mundo: Vec<(&'static str, Momento)>,
    /// Porcentaje, si se sabe, y si está enchufada.
    pub bateria: (Option<u32>, bool),
    pub prevision: Option<Prevision>,
    pub sin_ciudad: bool,
    pub notas: String,
    pub recordatorios: String,
    pub foto: Option<Fondo>,
}

const fn tipo(alto: f32, negrita: bool, lado: Lado) -> Tipo {
    Tipo { alto, negrita, lado, parrafo: false }
}
use Lado::{Centro, Derecha, Izquierda};

/// Lámina de cristal con las letras del color que mejor se lea encima.
fn lamina(l: &mut Lienzo, c: Caja, r: f32, f: &Fondo, origen: (i32, i32), fuerza: f32) -> Color {
    let e = l.escala;
    let [w, h] = [c[2] * e, c[3] * e].map(|v| v as i32);
    let claro = f.luz(origen.0 + (MARGEN * e) as i32, origen.1 + (MARGEN * e) as i32, w, h) > 0.55;
    l.cristal(c, r, &Vidrio::nuevo(20.0 * e, 26.0 * e, 0.85, claro, fuerza, e), f, origen);
    if claro {
        OSCURO
    } else {
        BLANCO
    }
}

pub fn widget(w: Widget, i: &Informe, f: &Fondo, origen: (i32, i32), escala: f32, t: &dyn Letras) -> Lienzo {
    let mut l = Lienzo::nuevo(w.ancho(), PEQUEÑO, escala, MARGEN);
    let caja = [0.0, 0.0, w.ancho(), PEQUEÑO];
    let tinta = lamina(&mut l, caja, RADIO, f, origen, 0.16);
    match w {
        Widget::Reloj => esfera(&mut l, t, (78.0, 78.0), 64.0, &i.ahora, true),
        Widget::Mundial => mundial(&mut l, t, i, tinta),
        Widget::Calendario => calendario(&mut l, t, &i.ahora, tinta),
        Widget::Tiempo => tiempo(&mut l, t, i, tinta),
        Widget::Bateria => bateria(&mut l, t, i.bateria, tinta),
        Widget::Notas => {
            l.texto(t, "Notas", [18.0, 13.0, 120.0, 20.0], tipo(14.0, true, Izquierda), AMARILLO, 1.0);
            let vacia = i.notas.trim().is_empty();
            let texto = if vacia { "Pulsa para escribir una nota." } else { i.notas.trim() };
            let parrafo = Tipo { parrafo: true, ..tipo(13.0, false, Izquierda) };
            l.texto(t, texto, [18.0, 37.0, 122.0, 104.0], parrafo, tinta, if vacia { 0.65 } else { 1.0 });
        }
        Widget::Recordatorios => pendientes(&mut l, t, &i.recordatorios, tinta),
        Widget::Fotos => match &i.foto {
            Some(foto) => {
                let e = escala;
                let c = [7.0, 7.0, caja[2] - 14.0, caja[3] - 14.0];
                l.llenar(c, |x, y| {
                    let b = crate::vidrio::forma(x - c[0], y - c[1], c[2], c[3], RADIO - 7.0);
                    let u = [(x - c[0]) / c[2] * foto.w as f32, (y - c[1]) / c[3] * foto.h as f32];
                    (foto.nitido(u[0], u[1]), (0.5 - b.d * e).clamp(0.0, 1.0))
                });
            }
            None => {
                let c = [20.0, 58.0, caja[2] - 40.0, 40.0];
                l.texto(t, "Guarda fotos en la carpeta Imágenes", c, tipo(14.0, false, Centro), tinta, 0.8);
            }
        },
    }
    l
}

fn aguja(l: &mut Lienzo, (x, y): (f32, f32), giro: f32, desde: f32, hasta: f32, g: f32, c: Color) {
    let (s, k) = (giro * TAU).sin_cos();
    l.linea((x + s * desde, y - k * desde), (x + s * hasta, y - k * hasta), g, c, 1.0);
}

fn esfera(l: &mut Lienzo, t: &dyn Letras, centro: (f32, f32), r: f32, m: &Momento, grande: bool) {
    let noche = !grande && !(6..20).contains(&m.hora);
    let (cara, tinta) = if noche { (OSCURO, BLANCO) } else { (BLANCO, OSCURO) };
    l.disco(centro.0, centro.1, r, cara, 0.92);
    for h in 0..12 {
        let giro = h as f32 / 12.0;
        if grande {
            for m in 0..5 {
                let fina = giro + m as f32 / 60.0;
                let gris = if m == 0 { tinta } else { [0.62; 3] };
                aguja(l, centro, fina, r - 5.5, r - 3.5, if m == 0 { 1.6 } else { 0.9 }, gris);
            }
            let (s, k) = (giro * TAU).sin_cos();
            let n = if h == 0 { 12 } else { h };
            let caja = [centro.0 + s * (r - 15.0) - 12.0, centro.1 - k * (r - 15.0) - 9.0, 24.0, 18.0];
            l.texto(t, &n.to_string(), caja, tipo(13.5, true, Centro), tinta, 1.0);
        } else {
            aguja(l, centro, giro, r - 4.5, r - 3.0, 1.3, tinta);
        }
    }
    let minutos = m.minuto as f32 + if grande { m.segundo as f32 / 60.0 } else { 0.0 };
    let g = r / 64.0 * if grande { 4.6 } else { 5.6 };
    aguja(l, centro, (m.hora % 12) as f32 / 12.0 + minutos / 720.0, 0.0, r * 0.5, g, tinta);
    aguja(l, centro, minutos / 60.0, 0.0, r * 0.76, g * 0.8, tinta);
    if grande {
        aguja(l, centro, m.segundo as f32 / 60.0, -9.0, r * 0.84, 1.4, NARANJA);
        l.disco(centro.0, centro.1, 3.4, NARANJA, 1.0);
        l.disco(centro.0, centro.1, 1.4, cara, 1.0);
    }
}

fn mundial(l: &mut Lienzo, t: &dyn Letras, i: &Informe, tinta: Color) {
    for (n, (ciudad, m)) in i.mundo.iter().enumerate().take(4) {
        let x = 45.0 + 78.7 * n as f32;
        esfera(l, t, (x, 53.0), 31.0, m, false);
        l.texto(t, ciudad, [x - 39.0, 92.0, 78.0, 18.0], tipo(12.0, true, Centro), tinta, 1.0);
        let otro = match (m.minutos().div_euclid(1440) - i.ahora.minutos().div_euclid(1440)).signum() {
            1 => "Mañana",
            -1 => "Ayer",
            _ => "Hoy",
        };
        l.texto(t, otro, [x - 39.0, 108.0, 78.0, 16.0], tipo(11.0, false, Centro), tinta, 0.7);
        let medias = ((m.minutos() - i.ahora.minutos()) as f32 / 30.0).round() / 2.0;
        let dif = format!("{medias:+} h").replace('.', ",");
        l.texto(t, &dif, [x - 39.0, 123.0, 78.0, 16.0], tipo(11.0, false, Centro), tinta, 0.7);
    }
}

fn calendario(l: &mut Lienzo, t: &dyn Letras, m: &Momento, tinta: Color) {
    let mes = MESES[(m.mes.clamp(1, 12) - 1) as usize].to_uppercase();
    l.texto(t, &mes, [16.0, 12.0, 124.0, 18.0], tipo(12.5, true, Izquierda), ROJO, 1.0);
    let (hueco, dias) = m.mes_en_curso();
    let filas = (hueco + dias).div_ceil(7);
    let paso = 90.0 / filas as f32;
    let celda = |k: u32, y: f32| [11.0 + 19.2 * k as f32, y - 8.0, 19.2, 16.0];
    for (k, letra) in ["L", "M", "X", "J", "V", "S", "D"].iter().enumerate() {
        l.texto(t, letra, celda(k as u32, 41.0), tipo(10.0, true, Centro), tinta, if k > 4 { 0.5 } else { 0.8 });
    }
    for dia in 1..=dias {
        let k = hueco + dia - 1;
        let c = celda(k % 7, 57.0 + paso * (k / 7) as f32);
        let hoy = dia == m.dia;
        if hoy {
            l.disco(c[0] + 9.6, c[1] + 8.0, 8.6, ROJO, 1.0);
        }
        let a = if k % 7 > 4 && !hoy { 0.55 } else { 1.0 };
        l.texto(t, &dia.to_string(), c, tipo(10.5, true, Centro), if hoy { BLANCO } else { tinta }, a);
    }
}

fn nube(l: &mut Lienzo, x: f32, y: f32, r: f32, c: Color) {
    l.disco(x - r * 0.45, y + r * 0.12, r * 0.38, c, 1.0);
    l.disco(x + r * 0.05, y - r * 0.12, r * 0.5, c, 1.0);
    l.disco(x + r * 0.52, y + r * 0.16, r * 0.34, c, 1.0);
    l.placa([x - r * 0.45, y, r, r * 0.5], r * 0.1, c, 1.0);
}

/// Icono del cielo centrado en (x, y), dentro de un círculo de radio r.
fn icono_cielo(l: &mut Lienzo, (x, y): (f32, f32), r: f32, que: Cielo, dia: bool, claro: bool) {
    let gris = if claro { [0.56, 0.6, 0.66] } else { [0.93, 0.95, 0.98] };
    let astro = |l: &mut Lienzo, x: f32, y: f32, r: f32| {
        if dia {
            l.disco(x, y, r * 0.5, AMARILLO, 1.0);
            for k in 0..8 {
                aguja(l, (x, y), k as f32 / 8.0, r * 0.7, r * 0.92, r * 0.13, AMARILLO);
            }
        } else {
            let e = l.escala;
            l.llenar([x - r, y - r, 2.0 * r, 2.0 * r], |px, py| {
                let luna = (px - x).hypot(py - y) - r * 0.62;
                let hueco = r * 0.56 - (px - x - r * 0.32).hypot(py - y + r * 0.24);
                (if claro { [0.36, 0.38, 0.6] } else { [1.0, 0.95, 0.8] }, (0.5 - luna.max(hueco) * e).clamp(0.0, 1.0))
            });
        }
    };
    let bajo = |k: i32| x + (k as f32 - 1.0) * r * 0.45;
    match que {
        Cielo::Despejado => astro(l, x, y, r),
        Cielo::Nubes => {
            astro(l, x + r * 0.35, y - r * 0.35, r * 0.72);
            nube(l, x - r * 0.1, y + r * 0.2, r * 0.9, gris);
        }
        Cielo::Cubierto => nube(l, x, y - r * 0.05, r, gris),
        Cielo::Niebla => {
            for k in 0..3 {
                let dy = y + (k as f32 - 1.0) * r * 0.42;
                l.linea((x - r * 0.75, dy), (x + r * 0.75, dy), r * 0.17, gris, 1.0);
            }
        }
        _ => {
            nube(l, x, y - r * 0.28, r * 0.95, gris);
            match que {
                Cielo::Nieve => (0..3).for_each(|k| l.disco(bajo(k), y + r * 0.66, r * 0.13, AGUA, 1.0)),
                Cielo::Tormenta => {
                    l.linea((x + r * 0.12, y + r * 0.2), (x - r * 0.14, y + r * 0.58), r * 0.16, AMARILLO, 1.0);
                    l.linea((x - r * 0.14, y + r * 0.58), (x + r * 0.16, y + r * 0.56), r * 0.13, AMARILLO, 1.0);
                    l.linea((x + r * 0.16, y + r * 0.56), (x - r * 0.08, y + r * 0.95), r * 0.13, AMARILLO, 1.0);
                }
                _ => (0..3).for_each(|k| {
                    let bx = bajo(k);
                    l.linea((bx + r * 0.08, y + r * 0.45), (bx - r * 0.08, y + r * 0.85), r * 0.13, AGUA, 1.0)
                }),
            }
        }
    }
}

fn tiempo(l: &mut Lienzo, t: &dyn Letras, i: &Informe, tinta: Color) {
    let claro = tinta != BLANCO;
    let Some(p) = &i.prevision else {
        let aviso = if i.sin_ciudad {
            "Elige tu ciudad en el panel de widgets"
        } else {
            "Sin conexión con el servicio del tiempo"
        };
        icono_cielo(l, (163.0, 56.0), 26.0, Cielo::Nubes, true, claro);
        l.texto(t, aviso, [16.0, 98.0, 294.0, 24.0], tipo(13.0, false, Centro), tinta, 0.85);
        return;
    };
    let que = cielo(p.codigo);
    let grados = |v: f32| format!("{}°", v.round() as i32);
    l.texto(t, &p.ciudad, [18.0, 13.0, 190.0, 20.0], tipo(15.0, true, Izquierda), tinta, 1.0);
    l.texto(t, &grados(p.grados), [16.0, 31.0, 120.0, 44.0], tipo(40.0, false, Izquierda), tinta, 1.0);
    icono_cielo(l, (294.0, 25.0), 12.0, que, p.dia, claro);
    l.texto(t, que.nombre(), [176.0, 41.0, 132.0, 17.0], tipo(12.0, true, Derecha), tinta, 1.0);
    let limites = format!("Máx. {}  Mín. {}", grados(p.max), grados(p.min));
    l.texto(t, &limites, [156.0, 57.0, 152.0, 17.0], tipo(12.0, false, Derecha), tinta, 0.8);
    l.linea((18.0, 83.0), (308.0, 83.0), 0.8, tinta, 0.22);
    for (n, &(h, g, codigo)) in p.horas.iter().enumerate() {
        let x = 38.0 + 62.5 * n as f32;
        let caja = |y| [x - 25.0, y, 50.0, 16.0];
        l.texto(t, &h.to_string(), caja(89.0), tipo(11.0, true, Centro), tinta, 0.7);
        icono_cielo(l, (x, 114.0), 9.5, cielo(codigo), (7..20).contains(&h), claro);
        l.texto(t, &grados(g), caja(126.0), tipo(13.0, true, Centro), tinta, 1.0);
    }
}

fn bateria(l: &mut Lienzo, t: &dyn Letras, (carga, enchufada): (Option<u32>, bool), tinta: Color) {
    let parte = carga.unwrap_or(0) as f32 / 100.0;
    let color = if carga.is_some_and(|c| c <= 20) && !enchufada { ROJO } else { VERDE };
    let c = (78.0, 62.0);
    l.arco(c, 40.0, 8.0, 1.0, tinta, 0.16);
    if carga.is_some() {
        l.arco(c, 40.0, 8.0, parte, color, 1.0);
    }
    // La Deck, vista de frente.
    l.placa([c.0 - 21.0, c.1 - 9.5, 42.0, 19.0], 7.0, tinta, 0.95);
    let pantalla = if tinta == BLANCO { OSCURO } else { BLANCO };
    l.placa([c.0 - 11.5, c.1 - 6.5, 23.0, 13.0], 1.5, pantalla, 0.9);
    l.disco(c.0 - 16.2, c.1 - 2.5, 2.0, pantalla, 0.9);
    l.disco(c.0 + 16.2, c.1 - 2.5, 2.0, pantalla, 0.9);
    if enchufada {
        l.disco(c.0, c.1 - 40.0, 8.5, color, 1.0);
        let r = |x: f32, y: f32| (c.0 + x, c.1 - 40.0 + y);
        l.linea(r(1.2, -5.0), r(-2.4, 0.6), 1.7, BLANCO, 1.0);
        l.linea(r(-2.4, 0.6), r(2.4, -0.6), 1.7, BLANCO, 1.0);
        l.linea(r(2.4, -0.6), r(-1.2, 5.0), 1.7, BLANCO, 1.0);
    }
    let texto = carga.map_or("Sin batería".into(), |c| format!("{c} %"));
    let alto = if carga.is_some() { 24.0 } else { 15.0 };
    l.texto(t, &texto, [10.0, 114.0, 136.0, 30.0], tipo(alto, false, Centro), tinta, 1.0);
}

const FILA: f32 = 23.0;
const PRIMERA: f32 = 44.0;

fn pendientes(l: &mut Lienzo, t: &dyn Letras, texto: &str, tinta: Color) {
    let lista = recordatorios(texto);
    let quedan = lista.iter().filter(|r| !r.0).count();
    l.texto(t, "Recordatorios", [16.0, 13.0, 104.0, 20.0], tipo(13.5, true, Izquierda), NARANJA, 1.0);
    l.texto(t, &quedan.to_string(), [116.0, 11.0, 24.0, 24.0], tipo(19.0, true, Derecha), tinta, 1.0);
    if lista.is_empty() {
        let parrafo = Tipo { parrafo: true, ..tipo(13.0, false, Izquierda) };
        l.texto(t, "Pulsa para añadir el primero.", [16.0, 44.0, 124.0, 60.0], parrafo, tinta, 0.65);
    }
    for (n, (hecho, r)) in lista.iter().take(4).enumerate() {
        let y = PRIMERA + FILA * n as f32 + 9.0;
        l.arco((23.0, y), 6.5, 1.3, 1.0, if *hecho { NARANJA } else { tinta }, if *hecho { 1.0 } else { 0.6 });
        if *hecho {
            l.disco(23.0, y, 4.3, NARANJA, 1.0);
        }
        let caja = [36.0, y - 9.0, 108.0, 18.0];
        l.texto(t, r, caja, tipo(12.5, false, Izquierda), tinta, if *hecho { 0.5 } else { 1.0 });
    }
}

/// Qué recordatorio se marca al pulsar en (x, y), si se pulsa en un círculo.
pub fn recordatorio_en(x: f32, y: f32) -> Option<usize> {
    (x < 34.0 && (PRIMERA..PRIMERA + FILA * 4.0).contains(&y)).then(|| ((y - PRIMERA) / FILA) as usize)
}

// ---- Panel ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Accion {
    Cerrar,
    Widgets,
    Marcos,
    Alternar(Widget),
    Ciudad,
    Ordenar,
}

pub const PANEL: (f32, f32) = (604.0, 448.0);

/// Zonas que se pueden pulsar. El dibujo usa las mismas.
pub fn zonas() -> Vec<(Accion, Caja)> {
    let columna = |i: usize| 20.0 + 288.0 * (i % 2) as f32;
    let mut z = vec![
        (Accion::Cerrar, [PANEL.0 - 46.0, 16.0, 28.0, 28.0]),
        (Accion::Widgets, [columna(0), 58.0, 276.0, 48.0]),
        (Accion::Marcos, [columna(1), 58.0, 276.0, 48.0]),
    ];
    for (i, w) in Widget::TODOS.into_iter().enumerate() {
        z.push((Accion::Alternar(w), [columna(i), 122.0 + 64.0 * (i / 2) as f32, 276.0, 56.0]));
    }
    z.push((Accion::Ciudad, [columna(0), 386.0, 276.0, 42.0]));
    z.push((Accion::Ordenar, [columna(1), 386.0, 276.0, 42.0]));
    z
}

pub fn accion_en(x: f32, y: f32) -> Option<Accion> {
    zonas().into_iter().find(|z| dentro(z.1, x, y)).map(|z| z.0)
}

fn interruptor(l: &mut Lienzo, x: f32, y: f32, si: bool, tinta: Color) {
    l.placa([x, y, 46.0, 26.0], 13.0, if si { VERDE } else { tinta }, if si { 1.0 } else { 0.2 });
    l.disco(x + if si { 33.0 } else { 13.0 }, y + 13.0, 11.0, BLANCO, 1.0);
}

fn icono(l: &mut Lienzo, w: Widget, (x, y): (f32, f32)) {
    let color = match w {
        Widget::Tiempo => AZUL,
        Widget::Reloj | Widget::Mundial => OSCURO,
        Widget::Calendario | Widget::Fotos => BLANCO,
        Widget::Bateria => VERDE,
        Widget::Notas => AMARILLO,
        Widget::Recordatorios => NARANJA,
    };
    l.placa([x, y, 34.0, 34.0], 10.0, color, 1.0);
    let c = (x + 17.0, y + 17.0);
    match w {
        Widget::Tiempo => icono_cielo(l, c, 11.0, Cielo::Nubes, true, false),
        Widget::Reloj => {
            l.disco(c.0, c.1, 12.0, BLANCO, 1.0);
            aguja(l, c, 0.83, 0.0, 6.0, 2.0, OSCURO);
            aguja(l, c, 0.16, 0.0, 9.0, 1.6, OSCURO);
        }
        Widget::Mundial => {
            l.arco(c, 11.0, 1.6, 1.0, AGUA, 1.0);
            l.linea((c.0 - 11.0, c.1), (c.0 + 11.0, c.1), 1.4, AGUA, 1.0);
            l.linea((c.0, c.1 - 11.0), (c.0, c.1 + 11.0), 1.4, AGUA, 1.0);
        }
        Widget::Calendario => {
            l.placa([x + 7.0, y + 7.0, 20.0, 5.0], 1.5, ROJO, 1.0);
            for k in 0..6 {
                l.disco(x + 10.0 + 7.0 * (k % 3) as f32, y + 18.0 + 7.0 * (k / 3) as f32, 2.0, OSCURO, 0.8);
            }
        }
        Widget::Bateria => {
            l.placa([x + 6.0, y + 11.0, 20.0, 12.0], 3.5, BLANCO, 1.0);
            l.placa([x + 27.0, y + 14.5, 2.5, 5.0], 1.0, BLANCO, 1.0);
        }
        Widget::Notas | Widget::Recordatorios => {
            for k in 0..3 {
                let fy = y + 10.0 + 7.0 * k as f32;
                let desde = if w == Widget::Notas { x + 8.0 } else { x + 14.0 };
                l.linea((desde, fy), (x + 26.0, fy), 2.0, BLANCO, 1.0);
                if w == Widget::Recordatorios {
                    l.disco(x + 9.0, fy, 1.8, BLANCO, 1.0);
                }
            }
        }
        Widget::Fotos => {
            for (k, p) in [ROJO, NARANJA, AMARILLO, VERDE, AGUA, AZUL].into_iter().enumerate() {
                aguja(l, c, k as f32 / 6.0, 5.0, 9.0, 5.0, p);
            }
        }
    }
}

pub fn panel(
    o: &Opciones,
    escribiendo: bool,
    encima: Option<Accion>,
    f: &Fondo,
    escala: f32,
    t: &dyn Letras,
) -> Lienzo {
    let mut l = Lienzo::nuevo(PANEL.0, PANEL.1, escala, 0.0);
    let caja = [0.0, 0.0, PANEL.0, PANEL.1];
    let claro = f.luz(f.x, f.y, l.w, l.h) > 0.55;
    // Más velo que en los widgets: hay mucho que leer encima.
    l.cristal(caja, 32.0, &Vidrio::nuevo(22.0 * escala, 28.0 * escala, 1.0, claro, 0.4, escala), f, (f.x, f.y));
    let tinta = if claro { OSCURO } else { BLANCO };
    l.texto(t, "Widgets", [24.0, 14.0, 300.0, 32.0], tipo(22.0, true, Izquierda), tinta, 1.0);
    for (a, c) in zonas() {
        let (x, y) = (c[0], c[1]);
        let apagado = matches!(a, Accion::Alternar(_) | Accion::Ciudad | Accion::Ordenar) && !o.widgets;
        let a_texto = if apagado { 0.45 } else { 1.0 };
        let r = if a == Accion::Cerrar { 14.0 } else { 17.0 };
        l.placa(c, r, tinta, if encima == Some(a) { 0.18 } else { 0.09 });
        let mut general = |texto: &str, si: bool| {
            l.texto(t, texto, [x + 16.0, y, 200.0, c[3]], tipo(14.5, true, Izquierda), tinta, 1.0);
            interruptor(&mut l, x + 216.0, y + 11.0, si, tinta);
        };
        match a {
            Accion::Widgets => general("Mostrar widgets", o.widgets),
            Accion::Marcos => general("Cristal en las ventanas", o.marcos),
            Accion::Cerrar => {
                l.linea((x + 9.5, y + 9.5), (x + 18.5, y + 18.5), 1.8, tinta, 1.0);
                l.linea((x + 18.5, y + 9.5), (x + 9.5, y + 18.5), 1.8, tinta, 1.0);
            }
            Accion::Alternar(w) => {
                let (nombre, que) = w.nombre();
                icono(&mut l, w, (x + 11.0, y + 11.0));
                l.texto(t, nombre, [x + 56.0, y + 9.0, 156.0, 20.0], tipo(14.5, true, Izquierda), tinta, a_texto);
                l.texto(t, que, [x + 56.0, y + 28.0, 156.0, 18.0], tipo(12.0, false, Izquierda), tinta, a_texto * 0.7);
                interruptor(&mut l, x + 216.0, y + 15.0, o.puesto(w).visible, tinta);
            }
            Accion::Ciudad => {
                let vacia = o.ciudad.is_empty() && !escribiendo;
                let texto = if vacia {
                    "Escribe tu ciudad".into()
                } else {
                    o.ciudad.clone() + if escribiendo { "|" } else { "" }
                };
                l.texto(t, "Ciudad", [x + 16.0, y, 60.0, c[3]], tipo(14.5, true, Izquierda), tinta, a_texto);
                let a = if vacia { 0.6 } else { 1.0 };
                l.texto(t, &texto, [x + 78.0, y, 184.0, c[3]], tipo(14.0, false, Derecha), tinta, a * a_texto);
            }
            Accion::Ordenar => l.texto(t, "Volver a ordenar", c, tipo(14.5, true, Centro), tinta, a_texto),
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Nada;
    impl Letras for Nada {
        fn mascara(&self, _: &str, w: i32, h: i32, _: Tipo) -> Vec<u8> {
            vec![0; (w * h) as usize]
        }
    }

    #[test]
    fn todos_los_widgets_se_dibujan_sin_datos_y_a_cualquier_escala() {
        let f = Fondo::nuevo(0, 0, 40, 30, vec![0x204060; 1200]);
        for w in Widget::TODOS {
            for e in [1.0, 1.25, 2.0] {
                let l = widget(w, &Informe::default(), &f, (-300, 900), e, &Nada);
                assert_eq!(l.w, ((w.ancho() + 2.0 * MARGEN) * e).round() as i32);
                assert_eq!(l.bgra()[(l.h / 2 * l.w + l.w / 2) as usize] >> 24, 255);
            }
        }
    }

    #[test]
    fn las_zonas_del_panel_caben_y_no_se_pisan() {
        let z = zonas();
        for (i, (_, a)) in z.iter().enumerate() {
            assert!(a[0] + a[2] <= PANEL.0 && a[1] + a[3] <= PANEL.1);
            for (_, b) in &z[i + 1..] {
                assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]);
            }
        }
        assert_eq!(accion_en(40.0, 140.0), Some(Accion::Alternar(Widget::Tiempo)));
        assert_eq!(accion_en(2.0, 2.0), None);
    }

    #[test]
    fn solo_el_circulo_marca_un_recordatorio() {
        assert_eq!(recordatorio_en(20.0, PRIMERA + FILA * 1.5), Some(1));
        assert_eq!(recordatorio_en(80.0, PRIMERA + 5.0), None);
        assert_eq!(recordatorio_en(20.0, 10.0), None);
    }
}
