//! Cristal líquido para el escritorio: marcos en las ventanas y widgets.
//!
//! No se inyecta nada en otros programas ni en `dwm.exe`: todo son ventanas propias y llamadas
//! públicas. Con un juego abierto se quita todo, y sin escritorio el programa termina.
//!
//! Órdenes: `widgets` abre el panel para elegirlos y `salir` cierra el programa.
#![windows_subsystem = "windows"]

mod datos;
mod dibujo;
mod escritorio;
mod fondo;
mod lienzo;
mod marcos;
mod opciones;
mod pintura;
mod sistema;
mod vidrio;

use std::{cell::Cell, env, mem, ptr};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Accessibility::{SetWinEventHook, HWINEVENTHOOK},
        WindowsAndMessaging::*,
    },
};

/// Ventana invisible que recibe los relojes y las órdenes.
const JEFE: &str = "DeckCristalJefe";
const SALIR: u32 = WM_APP + 1;
const ABRIR_PANEL: u32 = WM_APP + 2;
const SEGUNDO: usize = 1;
const REFRESCO: usize = 2;
/// Segundos sin escritorio que se esperan antes de salir, por si Explorer se está reiniciando.
const PACIENCIA: u32 = 10;

fn main() {
    let clase = sistema::ancho(JEFE);
    let orden = env::args().nth(1);
    let panel = orden.as_deref() == Some("widgets");
    unsafe {
        let otro = FindWindowW(clase.as_ptr(), ptr::null());
        if orden.as_deref() == Some("salir") {
            PostMessageW(otro, SALIR, 0, 0);
            return;
        }
        if panel && !otro.is_null() {
            AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(otro, ABRIR_PANEL, 0, 0);
            return;
        }
        CreateMutexW(ptr::null(), 0, clase.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        sistema::por_pixeles();
        registrar(marcos::CLASE, marcos::al_mensaje, CS_DBLCLKS);
        registrar(escritorio::CLASE, escritorio::al_widget, 0);
        registrar(escritorio::CLASE_PANEL, escritorio::al_panel, 0);
        registrar(JEFE, al_jefe, 0);
        let nadie = ptr::null_mut();
        let modulo = GetModuleHandleW(ptr::null());
        let jefe = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            clase.as_ptr(),
            clase.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            nadie,
            nadie,
            modulo,
            ptr::null(),
        );
        SetTimer(jefe, SEGUNDO, 1000, None);
        SetTimer(jefe, REFRESCO, 300, None);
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
        if panel {
            escritorio::abrir_panel();
        }
        let mut m: MSG = mem::zeroed();
        while GetMessageW(&mut m, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        marcos::quitar_todos();
        escritorio::ajustar(false);
    }
}

unsafe fn registrar(clase: &str, f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, estilo: u32) {
    let clase = sistema::ancho(clase);
    let mut c: WNDCLASSW = mem::zeroed();
    c.style = estilo;
    c.lpfnWndProc = Some(f);
    c.hInstance = GetModuleHandleW(ptr::null());
    c.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
    c.lpszClassName = clase.as_ptr();
    RegisterClassW(&c);
}

unsafe extern "system" fn al_jefe(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp == REFRESCO => {
            marcos::refrescar();
            return 0;
        }
        WM_TIMER => repasar(),
        SALIR => PostQuitMessage(0),
        ABRIR_PANEL => escritorio::abrir_panel(),
        WM_DISPLAYCHANGE => escritorio::renovar(),
        WM_SETTINGCHANGE if [SPI_SETDESKWALLPAPER, SPI_SETWORKAREA].contains(&(wp as u32)) => escritorio::renovar(),
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

unsafe extern "system" fn al_evento(_: HWINEVENTHOOK, evento: u32, v: HWND, objeto: i32, hijo: i32, _: u32, _: u32) {
    if objeto != OBJID_WINDOW || hijo != 0 || v.is_null() {
        return;
    }
    if evento == EVENT_SYSTEM_FOREGROUND {
        marcos::sincronizar_puestos();
    }
    marcos::sincronizar(v);
}

/// Cada segundo: sale si no hay escritorio, se aparta si hay un juego y repasa las ventanas.
fn repasar() {
    thread_local!(static AUSENTE: Cell<u32> = const { Cell::new(0) });
    let escritorio = sistema::hay_escritorio();
    AUSENTE.set(if escritorio { 0 } else { AUSENTE.get() + 1 });
    if AUSENTE.get() > PACIENCIA {
        return unsafe { PostQuitMessage(0) };
    }
    let activo = escritorio && !sistema::hay_juego();
    marcos::repasar(activo && escritorio::quiere_marcos());
    escritorio::ajustar(activo);
    escritorio::latido();
}
