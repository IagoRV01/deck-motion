//! Los marcos de cristal de las ventanas.
//!
//! A cada ventana se le recorta la barra de título (o, en las apps que dibujan la suya, solo las
//! esquinas) con una región, y detrás se pone una ventana nuestra que hace de marco.

use crate::{
    fondo,
    lienzo::{Lado, Letras, Tipo},
    pintura::{Boton, Marco, BORDE, RADIO, RADIO_CONTENIDO, TITULO},
    sistema::{self, Medida, Zona},
    vidrio::Fondo,
};
use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    mem, ptr,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn, ValidateRect},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
        WindowsAndMessaging::*,
    },
};

pub const CLASE: &str = "DeckCristal";
const ARRASTRE: usize = 2;
const MINIMO: (i32, i32) = (220, 120);

/// Marco puesto en una ventana.
struct Puesto {
    ventana: HWND,
    marco: HWND,
    medida: Medida,
    titulo: String,
    activo: bool,
    encima: Option<Boton>,
    /// Resumen de lo último que se pintó, para no repetirlo.
    huella: u64,
}

/// Arrastre en marcha: qué lados se mueven y desde dónde.
#[derive(Clone, Copy)]
struct Arrastre {
    ventana: HWND,
    lados: Lados,
    raton: POINT,
    inicio: RECT,
    ultimo: RECT,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Lados {
    izq: bool,
    arr: bool,
    der: bool,
    aba: bool,
}

#[derive(Default)]
struct Estado {
    puestos: Vec<Puesto>,
    arrastre: Option<Arrastre>,
    activos: bool,
}

thread_local!(static ESTADO: RefCell<Estado> = RefCell::default());

/// Las funciones de Windows pueden volver a entrar en `al_mensaje`, así que nunca se llaman
/// con el estado prestado: se copia lo necesario y se suelta.
fn con<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    ESTADO.with(|e| f(&mut e.borrow_mut()))
}

/// Pone los marcos que falten y quita los que sobren.
pub fn repasar(activos: bool) {
    con(|e| e.activos = activos);
    if !activos {
        return quitar_todos();
    }
    sistema::ventanas().into_iter().for_each(sincronizar);
    sincronizar_puestos();
}

/// Al cambiar la ventana activa cambian dos marcos: el que gana el foco y el que lo pierde.
pub fn sincronizar_puestos() {
    let todas: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.ventana).collect());
    todas.into_iter().for_each(sincronizar);
}

/// Pone, mueve, repinta o quita el marco de una ventana según cómo esté ahora.
pub fn sincronizar(ventana: HWND) {
    let medida = if con(|e| !e.activos) { None } else { sistema::medir(ventana) };
    let marco = con(|e| e.puestos.iter().find(|p| p.ventana == ventana).map(|p| p.marco));
    let Some(medida) = medida else {
        if marco.is_some() {
            quitar(ventana);
        }
        return;
    };
    let titulo = sistema::titulo(ventana);
    let activo = unsafe { GetForegroundWindow() } == ventana;
    let Some(marco) = marco else {
        return poner(Puesto { ventana, marco: ptr::null_mut(), medida, titulo, activo, encima: None, huella: 0 });
    };
    let (movida, tamaño, repintar) = con(|e| {
        let Some(p) = e.puestos.iter_mut().find(|p| p.ventana == ventana) else { return (false, false, false) };
        let movida = p.medida != medida;
        let tamaño = tam(&p.medida.zona) != tam(&medida.zona) || p.medida.escala != medida.escala;
        let repintar = movida || p.titulo != titulo || p.activo != activo;
        (p.medida, p.titulo, p.activo) = (medida, titulo, activo);
        (movida, tamaño, repintar)
    });
    // Algunas apps se quitan el recorte por su cuenta al cambiar de tamaño.
    if tamaño || !sistema::tiene_recorte(ventana) {
        recortar(ventana, &medida);
    }
    if movida || !sistema::justo_detras(marco, ventana) {
        colocar(marco, ventana, &medida, tamaño);
    }
    if repintar {
        pintar(marco);
    }
}

fn tam(r: &Zona) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn px(v: f32, escala: f32) -> i32 {
    (v * escala).round() as i32
}

fn poner(mut p: Puesto) {
    let clase = sistema::ancho(CLASE);
    if !recortar(p.ventana, &p.medida) {
        return; // Ventana de administrador: Windows no deja tocarla.
    }
    p.marco = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            clase.as_ptr(),
            ptr::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            ptr::null_mut(),
            ptr::null_mut(),
            GetModuleHandleW(ptr::null()),
            ptr::null(),
        )
    };
    let (ventana, marco, medida) = (p.ventana, p.marco, p.medida);
    if marco.is_null() {
        unsafe { SetWindowRgn(ventana, ptr::null_mut(), 1) };
        return;
    }
    con(|e| e.puestos.push(p));
    colocar(marco, ventana, &medida, true);
    unsafe { ShowWindow(marco, SW_SHOWNOACTIVATE) };
    pintar(marco);
}

fn quitar(ventana: HWND) {
    let marco = con(|e| {
        let i = e.puestos.iter().position(|p| p.ventana == ventana)?;
        e.arrastre = e.arrastre.filter(|a| a.ventana != ventana);
        Some(e.puestos.swap_remove(i).marco)
    });
    if let Some(marco) = marco {
        unsafe {
            SetWindowRgn(ventana, ptr::null_mut(), 1);
            DestroyWindow(marco);
        }
    }
}

pub fn quitar_todos() {
    let todas: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.ventana).collect());
    todas.into_iter().for_each(quitar);
}

/// Deja visible solo la zona de contenido, con las esquinas redondeadas.
fn recortar(ventana: HWND, m: &Medida) -> bool {
    unsafe {
        let mut r: RECT = mem::zeroed();
        GetWindowRect(ventana, &mut r);
        let radio = px(RADIO_CONTENIDO * 1.7, m.escala);
        let (x, y) = (m.zona.left - r.left, m.zona.top - r.top);
        let (w, h) = tam(&m.zona);
        SetWindowRgn(ventana, CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, radio, radio), 1) != 0
    }
}

fn arriba(m: &Medida) -> i32 {
    px(if m.con_titulo { TITULO } else { BORDE }, m.escala)
}

fn exterior(m: &Medida) -> Zona {
    let (b, z) = (px(BORDE, m.escala), m.zona);
    Zona { left: z.left - b, top: z.top - arriba(m), right: z.right + b, bottom: z.bottom + b }
}

fn colocar(marco: HWND, ventana: HWND, m: &Medida, tamaño: bool) {
    let r = exterior(m);
    let (w, h) = tam(&r);
    unsafe {
        if tamaño {
            // Algo más ancho que el cristal, para que el canto suavizado quepa dentro.
            let radio = px(RADIO * 1.5, m.escala);
            SetWindowRgn(marco, CreateRoundRectRgn(0, 0, w + 1, h + 1, radio, radio), 0);
        }
        SetWindowPos(marco, ventana, r.left, r.top, w, h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}

/// Llama a `f` con la descripción del marco, si todavía existe.
fn describir<T>(marco: HWND, f: impl FnOnce(&Marco, &str, HWND) -> T) -> Option<T> {
    let (ventana, medida, titulo, activo, encima) = con(|e| {
        let p = e.puestos.iter().find(|p| p.marco == marco)?;
        Some((p.ventana, p.medida, p.titulo.clone(), p.activo, p.encima))
    })?;
    let botones = if medida.con_titulo { sistema::botones(ventana) } else { vec![] };
    let titulo = if medida.con_titulo { titulo } else { String::new() };
    let (ancho, alto) = tam(&exterior(&medida));
    let m = Marco { ancho, alto, arriba: arriba(&medida), escala: medida.escala, activo, botones: &botones, encima };
    Some(f(&m, &titulo, ventana))
}

/// Repinta los marcos si ha cambiado lo que tienen detrás.
pub fn refrescar() {
    let todos: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.marco).collect());
    todos.into_iter().for_each(pintar);
}

fn pintar(marco: HWND) {
    let Some(medida) = con(|e| e.puestos.iter().find(|p| p.marco == marco).map(|p| p.medida)) else { return };
    let r = exterior(&medida);
    let fondo = sistema::detras(marco, &r).unwrap_or_else(|| fondo::recorte(&r));
    describir(marco, |m, titulo, _| {
        let huella = huella(m, titulo, &fondo);
        let igual = con(|e| match e.puestos.iter_mut().find(|p| p.marco == marco) {
            Some(p) => mem::replace(&mut p.huella, huella) == huella,
            None => true,
        });
        if igual {
            return;
        }
        let (de, a) = m.hueco_titulo();
        let tipo = Tipo { alto: 14.0 * m.escala, negrita: true, lado: Lado::Izquierda, parrafo: false };
        let mut letras = vec![0; (m.ancho * m.arriba) as usize];
        if a > de && !titulo.is_empty() {
            let texto = sistema::Gdi.mascara(titulo, a - de, m.arriba, tipo);
            for (fila, trozo) in letras.chunks_mut(m.ancho as usize).zip(texto.chunks((a - de) as usize)) {
                fila[de as usize..a as usize].copy_from_slice(trozo);
            }
        }
        sistema::volcar(marco, m.ancho, m.alto, &m.pintar(&fondo, &letras));
    });
}

/// Resume todo lo que influye en el dibujo. Lo tapado por la ventana no cuenta.
fn huella(m: &Marco, titulo: &str, f: &Fondo) -> u64 {
    let mut s = DefaultHasher::new();
    (m.ancho, m.alto, m.arriba, m.activo, m.encima.map(|b| b as u8), m.botones.len(), titulo).hash(&mut s);
    let canto = px(BORDE * 3.0, m.escala) as usize;
    for (y, fila) in f.px.chunks(f.w).enumerate() {
        if y < m.arriba as usize + canto || y + canto >= f.h || f.w <= 2 * canto {
            fila.hash(&mut s);
        } else {
            (&fila[..canto], &fila[f.w - canto..]).hash(&mut s);
        }
    }
    s.finish()
}

fn punto(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}

/// Qué lados se estiran al pinchar en (x, y). Ninguno significa mover la ventana.
fn lados(x: i32, y: i32, m: &Marco) -> Lados {
    let (w, h, b, esquina) = (m.ancho, m.alto, px(BORDE, m.escala), px(RADIO, m.escala));
    let alto = if m.arriba > b { b / 2 } else { b };
    let borde = x < b || y < alto || x >= w - b || y >= h - b;
    if !borde {
        return Lados::default();
    }
    Lados { izq: x < esquina, arr: y < esquina, der: x >= w - esquina, aba: y >= h - esquina }
}

/// Nuevo rectángulo de la ventana tras mover el ratón (dx, dy).
fn arrastrar(r: &RECT, l: Lados, dx: i32, dy: i32) -> RECT {
    let mut n = *r;
    if l == Lados::default() {
        return RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy };
    }
    if l.izq {
        n.left = (r.left + dx).min(r.right - MINIMO.0);
    }
    if l.der {
        n.right = (r.right + dx).max(r.left + MINIMO.0);
    }
    if l.arr {
        n.top = (r.top + dy).min(r.bottom - MINIMO.1);
    }
    if l.aba {
        n.bottom = (r.bottom + dy).max(r.top + MINIMO.1);
    }
    n
}

pub unsafe extern "system" fn al_mensaje(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp == ARRASTRE => seguir(w),
        WM_PAINT => {
            ValidateRect(w, ptr::null());
            con(|e| e.puestos.iter_mut().filter(|p| p.marco == w).for_each(|p| p.huella = 0));
            pintar(w);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => pulsar(w, punto(lp), m == WM_LBUTTONDBLCLK),
        WM_MOUSEMOVE => mover(w, punto(lp)),
        WM_MOUSELEAVE => resaltar(w, None),
        WM_LBUTTONUP => soltar(w, punto(lp)),
        WM_RBUTTONUP => {
            describir(w, |_, _, ventana| PostMessageW(ventana, WM_SYSCOMMAND, SC_KEYMENU as WPARAM, 32));
        }
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

unsafe fn pulsar(marco: HWND, (x, y): (i32, i32), doble: bool) {
    let Some((ventana, boton, l)) = describir(marco, |m, _, v| {
        let l = if sistema::se_estira(v) { lados(x, y, m) } else { Lados::default() };
        (v, m.boton_en(x, y), l)
    }) else {
        return;
    };
    SetForegroundWindow(ventana);
    if boton.is_some() {
        return;
    }
    if doble && l == Lados::default() {
        if sistema::botones(ventana).contains(&Boton::Maximizar) {
            PostMessageW(ventana, WM_SYSCOMMAND, SC_MAXIMIZE as WPARAM, 0);
        }
        return;
    }
    let (mut raton, mut inicio): (POINT, RECT) = mem::zeroed();
    GetCursorPos(&mut raton);
    GetWindowRect(ventana, &mut inicio);
    con(|e| e.arrastre = Some(Arrastre { ventana, lados: l, raton, inicio, ultimo: inicio }));
    SetTimer(marco, ARRASTRE, 10, None);
}

unsafe fn mover(marco: HWND, (x, y): (i32, i32)) {
    if con(|e| e.arrastre.is_some()) {
        return;
    }
    let mut t = TRACKMOUSEEVENT {
        cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: marco,
        dwHoverTime: 0,
    };
    TrackMouseEvent(&mut t);
    let Some((boton, l)) = describir(marco, |m, _, v| {
        let l = if sistema::se_estira(v) { lados(x, y, m) } else { Lados::default() };
        (m.boton_en(x, y), l)
    }) else {
        return;
    };
    resaltar(marco, boton);
    let cursor = match (l.izq, l.arr, l.der, l.aba) {
        _ if boton.is_some() || l == Lados::default() => IDC_ARROW,
        (true, true, ..) | (_, _, true, true) => IDC_SIZENWSE,
        (_, true, true, _) | (true, _, _, true) => IDC_SIZENESW,
        (true, ..) | (_, _, true, _) => IDC_SIZEWE,
        _ => IDC_SIZENS,
    };
    SetCursor(LoadCursorW(ptr::null_mut(), cursor));
}

fn resaltar(marco: HWND, boton: Option<Boton>) {
    let cambia = con(|e| match e.puestos.iter_mut().find(|p| p.marco == marco) {
        Some(p) if p.encima != boton => {
            p.encima = boton;
            true
        }
        _ => false,
    });
    if cambia {
        pintar(marco);
    }
}

/// Sigue el arrastre con un temporizador. Capturar el ratón no sirve: Windows solo lo garantiza
/// para la ventana activa, y la activa es la del programa, no el marco.
unsafe fn seguir(marco: HWND) {
    let Some(a) = con(|e| e.arrastre) else {
        KillTimer(marco, ARRASTRE);
        return;
    };
    let mut c: POINT = mem::zeroed();
    GetCursorPos(&mut c);
    let (dx, dy) = (c.x - a.raton.x, c.y - a.raton.y);
    let n = arrastrar(&a.inicio, a.lados, dx, dy);
    let (w, h) = (n.right - n.left, n.bottom - n.top);
    let todo = |r: &RECT| (r.left, r.top, r.right, r.bottom);
    if todo(&n) != todo(&a.ultimo) {
        con(|e| e.arrastre = Some(Arrastre { ultimo: n, ..a }));
        // Asíncrono: si el otro programa está ocupado, el ratón no se queda enganchado.
        SetWindowPos(
            a.ventana,
            ptr::null_mut(),
            n.left,
            n.top,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
    if !sistema::boton_pulsado() {
        con(|e| e.arrastre = None);
        KillTimer(marco, ARRASTRE);
        // Arrastrar hasta el borde de arriba maximiza, como en Windows.
        if dy != 0 && a.lados == Lados::default() && c.y <= 0 && sistema::botones(a.ventana).contains(&Boton::Maximizar)
        {
            PostMessageW(a.ventana, WM_SYSCOMMAND, SC_MAXIMIZE as WPARAM, 0);
        }
    }
}

unsafe fn soltar(marco: HWND, (x, y): (i32, i32)) {
    if con(|e| e.arrastre.is_some()) {
        return seguir(marco);
    }
    let orden = describir(marco, |m, _, v| (v, m.boton_en(x, y)));
    if let Some((ventana, Some(b))) = orden {
        let sc = match b {
            Boton::Minimizar => SC_MINIMIZE,
            Boton::Maximizar => SC_MAXIMIZE,
            Boton::Cerrar => SC_CLOSE,
        };
        PostMessageW(ventana, WM_SYSCOMMAND, sc as WPARAM, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: RECT = RECT { left: 100, top: 100, right: 500, bottom: 400 };
    fn t(r: RECT) -> [i32; 4] {
        [r.left, r.top, r.right, r.bottom]
    }

    #[test]
    fn el_titulo_mueve_y_los_bordes_estiran() {
        let m = Marco { ancho: 414, alto: 343, arriba: 42, escala: 1.0, activo: true, botones: &[], encima: None };
        assert_eq!(lados(200, 18, &m), Lados::default());
        assert_eq!(lados(412, 200, &m), Lados { der: true, ..Default::default() });
        assert_eq!(lados(412, 341, &m), Lados { der: true, aba: true, ..Default::default() });
    }

    #[test]
    fn arrastrar_respeta_el_tamaño_minimo() {
        assert_eq!(t(arrastrar(&R, Lados::default(), 10, -20)), [110, 80, 510, 380]);
        let l = Lados { izq: true, aba: true, ..Default::default() };
        assert_eq!(t(arrastrar(&R, l, 900, -900)), [500 - MINIMO.0, 100, 500, 100 + MINIMO.1]);
    }
}
