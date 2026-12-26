//! Marcos de cristal para las ventanas del escritorio.
//!
//! A cada ventana normal se le recorta la barra de título con una región y se le pone detrás
//! una ventana nuestra, con el fondo desenfocado, que hace de marco. No se inyecta nada en
//! otros programas ni en `dwm.exe`: todo son llamadas públicas sobre ventanas ajenas.
//!
//! Con un juego abierto se quitan todos los marcos, y sin escritorio el programa termina.
#![windows_subsystem = "windows"]

mod pintura;
mod sistema;

use pintura::{Boton, Marco, BORDE, RADIO, TITULO};
use std::{cell::RefCell, env, mem, ptr};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn, ValidateRect},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Accessibility::{SetWinEventHook, HWINEVENTHOOK},
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
        WindowsAndMessaging::*,
    },
};

const CLASE: &str = "DeckCristal";
const ARRASTRE: usize = 2;
const SALIR: u32 = WM_APP + 1;
const MINIMO: (i32, i32) = (220, 120);

/// Marco puesto en una ventana.
struct Puesto {
    ventana: HWND,
    marco: HWND,
    /// Zona de contenido, en coordenadas de pantalla.
    zona: RECT,
    escala: f32,
    titulo: String,
    activo: bool,
    encima: Option<Boton>,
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
    pausa: bool,
    /// Segundos seguidos sin escritorio.
    ausente: u32,
    claro: bool,
}

thread_local!(static ESTADO: RefCell<Estado> = RefCell::default());

/// Las funciones de Windows pueden volver a entrar en `al_mensaje`, así que nunca se llaman
/// con el estado prestado: se copia lo necesario y se suelta.
fn con<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    ESTADO.with(|e| f(&mut e.borrow_mut()))
}

fn main() {
    let clase = sistema::ancho(CLASE);
    if env::args().nth(1).as_deref() == Some("salir") {
        unsafe { PostMessageW(FindWindowW(clase.as_ptr(), clase.as_ptr()), SALIR, 0, 0) };
        return;
    }
    unsafe {
        CreateMutexW(ptr::null(), 0, clase.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        sistema::por_pixeles();
        con(|e| e.claro = sistema::tema_claro());
        let modulo = GetModuleHandleW(ptr::null());
        let mut c: WNDCLASSW = mem::zeroed();
        c.style = CS_DBLCLKS;
        c.lpfnWndProc = Some(al_mensaje);
        c.hInstance = modulo;
        c.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
        c.lpszClassName = clase.as_ptr();
        RegisterClassW(&c);

        // Ventana invisible que recibe el reloj y la orden de salir.
        let jefe = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            clase.as_ptr(),
            clase.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            modulo,
            ptr::null(),
        );
        SetTimer(jefe, 1, 1000, None);
        let fuera = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (de, a) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
        ] {
            SetWinEventHook(de, a, ptr::null_mut(), Some(al_evento), 0, 0, fuera);
        }
        repasar();
        let mut m: MSG = mem::zeroed();
        while GetMessageW(&mut m, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        quitar_todos();
    }
}

unsafe extern "system" fn al_evento(
    _: HWINEVENTHOOK,
    evento: u32,
    ventana: HWND,
    objeto: i32,
    hijo: i32,
    _: u32,
    _: u32,
) {
    if objeto != OBJID_WINDOW || hijo != 0 || ventana.is_null() {
        return;
    }
    if evento == EVENT_SYSTEM_FOREGROUND {
        // Cambian dos marcos: el de la que gana el foco y el de la que lo pierde.
        let todas: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.ventana).collect());
        todas.into_iter().for_each(|v| sincronizar(v));
    }
    sincronizar(ventana);
}

/// Cada segundo: sale si no hay escritorio, se aparta si hay un juego y repasa las ventanas.
fn repasar() {
    // Si Explorer se reinicia, vuelve en unos segundos. Si no vuelve, es que toca modo juego.
    let ausente = con(|e| {
        e.ausente = if sistema::hay_escritorio() { 0 } else { e.ausente + 1 };
        e.ausente
    });
    if ausente > 0 {
        quitar_todos();
        if ausente > 10 {
            unsafe { PostQuitMessage(0) };
        }
        return;
    }
    let (pausa, claro) = (sistema::hay_juego(), sistema::tema_claro());
    let cambia = con(|e| {
        let cambia = (e.pausa, e.claro) != (pausa, claro);
        (e.pausa, e.claro) = (pausa, claro);
        cambia
    });
    if cambia {
        quitar_todos();
    }
    if !pausa {
        sistema::ventanas().into_iter().for_each(sincronizar);
        let puestas: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.ventana).collect());
        puestas.into_iter().for_each(sincronizar);
    }
}

/// Pone, mueve, repinta o quita el marco de una ventana según cómo esté ahora.
fn sincronizar(ventana: HWND) {
    let medida = if con(|e| e.pausa) { None } else { sistema::medir(ventana) };
    let marco = con(|e| e.puestos.iter().find(|p| p.ventana == ventana).map(|p| p.marco));
    let Some((zona, escala)) = medida else {
        if marco.is_some() {
            quitar(ventana);
        }
        return;
    };
    let titulo = sistema::titulo(ventana);
    let activo = unsafe { GetForegroundWindow() } == ventana;
    let Some(marco) = marco else {
        return poner(Puesto { ventana, marco: ptr::null_mut(), zona, escala, titulo, activo, encima: None });
    };
    let (movida, tamaño, repintar) = con(|e| {
        let Some(p) = e.puestos.iter_mut().find(|p| p.ventana == ventana) else { return (false, false, false) };
        let tamaño = tam(&p.zona) != tam(&zona) || p.escala != escala;
        let movida = tamaño || (p.zona.left, p.zona.top) != (zona.left, zona.top);
        let repintar = tamaño || p.titulo != titulo || p.activo != activo;
        (p.zona, p.escala, p.titulo, p.activo) = (zona, escala, titulo, activo);
        (movida, tamaño, repintar)
    });
    if tamaño {
        recortar(ventana, &zona, escala);
    }
    if movida || !sistema::justo_detras(marco, ventana) {
        colocar(marco, ventana, &zona, escala, tamaño);
    }
    if repintar {
        pintar(marco);
    }
}

fn tam(r: &RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn px(v: f32, escala: f32) -> i32 {
    (v * escala).round() as i32
}

fn poner(mut p: Puesto) {
    let clase = sistema::ancho(CLASE);
    if !recortar(p.ventana, &p.zona, p.escala) {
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
    let (ventana, marco, zona, escala) = (p.ventana, p.marco, p.zona, p.escala);
    if marco.is_null() {
        unsafe { SetWindowRgn(ventana, ptr::null_mut(), 1) };
        return;
    }
    con(|e| e.puestos.push(p));
    sistema::desenfocar(marco);
    colocar(marco, ventana, &zona, escala, true);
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

fn quitar_todos() {
    let todas: Vec<HWND> = con(|e| e.puestos.iter().map(|p| p.ventana).collect());
    todas.into_iter().for_each(quitar);
}

/// Deja visible solo la zona de contenido, con las esquinas redondeadas.
fn recortar(ventana: HWND, zona: &RECT, escala: f32) -> bool {
    unsafe {
        let mut r: RECT = mem::zeroed();
        GetWindowRect(ventana, &mut r);
        let radio = px((RADIO - BORDE) * 2.0, escala);
        let (x, y) = (zona.left - r.left, zona.top - r.top);
        let (w, h) = tam(zona);
        SetWindowRgn(ventana, CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, radio, radio), 1) != 0
    }
}

fn exterior(zona: &RECT, escala: f32) -> RECT {
    let b = px(BORDE, escala);
    RECT { left: zona.left - b, top: zona.top - px(TITULO, escala), right: zona.right + b, bottom: zona.bottom + b }
}

fn colocar(marco: HWND, ventana: HWND, zona: &RECT, escala: f32, tamaño: bool) {
    let r = exterior(zona, escala);
    let (w, h) = tam(&r);
    unsafe {
        if tamaño {
            let radio = px(RADIO * 2.0, escala);
            SetWindowRgn(marco, CreateRoundRectRgn(0, 0, w + 1, h + 1, radio, radio), 0);
        }
        SetWindowPos(marco, ventana, r.left, r.top, w, h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}

/// Llama a `f` con la descripción del marco, si todavía existe.
fn describir<T>(marco: HWND, f: impl FnOnce(&Marco, &str, HWND) -> T) -> Option<T> {
    let (ventana, zona, escala, titulo, activo, encima, claro) = con(|e| {
        let claro = e.claro;
        let p = e.puestos.iter().find(|p| p.marco == marco)?;
        Some((p.ventana, p.zona, p.escala, p.titulo.clone(), p.activo, p.encima, claro))
    })?;
    let botones = sistema::botones(ventana);
    let (ancho, alto) = tam(&exterior(&zona, escala));
    Some(f(&Marco { ancho, alto, escala, activo, claro, botones: &botones, encima }, &titulo, ventana))
}

fn pintar(marco: HWND) {
    describir(marco, |m, titulo, _| {
        let letras = sistema::letras(titulo, m.ancho, px(TITULO, m.escala), m.hueco_titulo(), m.escala);
        sistema::volcar(marco, m.ancho, m.alto, &m.pintar(&letras));
    });
}

fn punto(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}

/// Qué lados se estiran al pinchar en (x, y). Ninguno significa mover la ventana.
fn lados(x: i32, y: i32, w: i32, h: i32, escala: f32) -> Lados {
    let (b, esquina) = (px(BORDE, escala), px(RADIO, escala));
    let borde = x < b || y < b / 2 || x >= w - b || y >= h - b;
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

unsafe extern "system" fn al_mensaje(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp == ARRASTRE => seguir(w),
        WM_TIMER => repasar(),
        SALIR => PostQuitMessage(0),
        WM_PAINT => {
            ValidateRect(w, ptr::null());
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
        let l = if sistema::se_estira(v) { lados(x, y, m.ancho, m.alto, m.escala) } else { Lados::default() };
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
        let l = if sistema::se_estira(v) { lados(x, y, m.ancho, m.alto, m.escala) } else { Lados::default() };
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
    let (w, h) = tam(&n);
    if n.left != a.ultimo.left || n.top != a.ultimo.top || (w, h) != tam(&a.ultimo) {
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
        assert_eq!(lados(200, 18, 414, 343, 1.0), Lados::default());
        assert_eq!(lados(412, 200, 414, 343, 1.0), Lados { der: true, ..Default::default() });
        assert_eq!(lados(412, 341, 414, 343, 1.0), Lados { der: true, aba: true, ..Default::default() });
    }

    #[test]
    fn arrastrar_respeta_el_tamaño_minimo() {
        assert_eq!(t(arrastrar(&R, Lados::default(), 10, -20)), [110, 80, 510, 380]);
        let l = Lados { izq: true, aba: true, ..Default::default() };
        assert_eq!(t(arrastrar(&R, l, 900, -900)), [500 - MINIMO.0, 100, 500, 100 + MINIMO.1]);
    }
}
