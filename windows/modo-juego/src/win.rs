//! Lo que se le pide a Windows.

use std::{mem, os::windows::process::CommandExt, process::Command, ptr, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM, WAIT_TIMEOUT},
    Graphics::Gdi::{
        ChangeDisplaySettingsW, EnumDisplaySettingsW, CDS_UPDATEREGISTRY, DEVMODEW, DISP_CHANGE_SUCCESSFUL,
        DM_DISPLAYORIENTATION, DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS,
    },
    System::{
        Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD,
            RRF_RT_REG_SZ,
        },
        Threading::{
            CreateMutexW, GetCurrentProcess, OpenProcess, SetProcessWorkingSetSize, WaitForSingleObject,
            CREATE_NO_WINDOW, PROCESS_SYNCHRONIZE,
        },
    },
    UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetWindowTextW, IsWindowVisible, MessageBoxW, PostMessageW, SetForegroundWindow,
        IDYES, MB_OK, MB_SETFOREGROUND, MB_YESNO, WM_USER,
    },
};

const WINLOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
/// Mensaje con el que la barra de tareas cierra Explorer de forma ordenada.
const CERRAR_EXPLORER: u32 = WM_USER + 436;

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Abre un programa con sus argumentos, igual que `start` en una consola.
pub fn abrir(orden: &str) {
    let _ = Command::new("cmd").raw_arg(format!("/c start \"\" {orden}")).creation_flags(CREATE_NO_WINDOW).spawn();
}

pub fn mensaje(texto: &str, pregunta: bool) -> bool {
    let botones = if pregunta { MB_YESNO } else { MB_OK };
    let (texto, titulo) = (ancho(texto), ancho("Modo juego"));
    unsafe { MessageBoxW(ptr::null_mut(), texto.as_ptr(), titulo.as_ptr(), botones | MB_SETFOREGROUND) == IDYES }
}

// --- Registro (siempre HKCU: el modo juego es de cada cuenta) ---

pub fn leer_registro(clave: &str, nombre: &str) -> Option<String> {
    let (clave, nombre) = (ancho(clave), ancho(nombre));
    let mut buf = [0u16; 1024];
    let mut bytes = mem::size_of_val(&buf) as u32;
    let error = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            nombre.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    let largo = (bytes as usize / 2).saturating_sub(1);
    (error == 0 && largo > 0).then(|| String::from_utf16_lossy(&buf[..largo]))
}

pub fn leer_numero(clave: &str, nombre: &str) -> Option<u32> {
    let (clave, nombre) = (ancho(clave), ancho(nombre));
    let (mut valor, mut bytes) = (0u32, 4u32);
    let error = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            nombre.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut valor as *mut u32).cast(),
            &mut bytes,
        )
    };
    (error == 0).then_some(valor)
}

pub fn leer_shell() -> Option<String> {
    leer_registro(WINLOGON, "Shell")
}

pub fn escribir_shell(valor: Option<&str>) {
    let (clave, nombre) = (ancho(WINLOGON), ancho("Shell"));
    unsafe {
        match valor {
            Some(v) => {
                let v = ancho(v);
                let bytes = (v.len() * 2) as u32;
                RegSetKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), nombre.as_ptr(), REG_SZ, v.as_ptr().cast(), bytes)
            }
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), nombre.as_ptr()),
        };
    }
}

// --- Ventanas ---

struct Busqueda<'a> {
    texto: &'a str,
    ventana: HWND,
}

unsafe extern "system" fn mirar(w: HWND, datos: LPARAM) -> BOOL {
    let b = &mut *(datos as *mut Busqueda);
    let mut buf = [0u16; 256];
    if IsWindowVisible(w) != 0 {
        let n = GetWindowTextW(w, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 && String::from_utf16_lossy(&buf[..n as usize]).contains(b.texto) {
            b.ventana = w;
            return 0;
        }
    }
    1
}

fn buscar(texto: &str) -> HWND {
    let mut b = Busqueda { texto, ventana: ptr::null_mut() };
    unsafe { EnumWindows(Some(mirar), &mut b as *mut _ as LPARAM) };
    b.ventana
}

pub fn hay_ventana(texto: &str) -> bool {
    !buscar(texto).is_null()
}

pub fn enfocar(texto: &str) {
    unsafe { SetForegroundWindow(buscar(texto)) };
}

fn barra_de_tareas() -> HWND {
    unsafe { FindWindowW(ancho("Shell_TrayWnd").as_ptr(), ptr::null()) }
}

pub fn hay_escritorio() -> bool {
    !barra_de_tareas().is_null()
}

pub fn cerrar_escritorio() {
    if hay_escritorio() {
        unsafe { PostMessageW(barra_de_tareas(), CERRAR_EXPLORER, 0, 0) };
        for _ in 0..20 {
            sleep(Duration::from_millis(250));
            if !hay_escritorio() {
                break;
            }
        }
    }
}

// --- Proceso ---

/// Evita dos vigilantes a la vez. El mutex se libera solo al terminar el proceso.
pub fn unica_instancia() -> bool {
    unsafe {
        CreateMutexW(ptr::null(), 0, ancho("deck-modo").as_ptr());
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

pub fn proceso_vivo(pid: u32) -> bool {
    unsafe {
        let proceso = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if proceso.is_null() {
            return false;
        }
        let vivo = WaitForSingleObject(proceso, 0) == WAIT_TIMEOUT;
        CloseHandle(proceso);
        vivo
    }
}

pub fn soltar_memoria() {
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

// --- Pantalla (el panel de la Deck es vertical) ---

fn modo_actual() -> DEVMODEW {
    unsafe {
        let mut m: DEVMODEW = mem::zeroed();
        m.dmSize = mem::size_of::<DEVMODEW>() as u16;
        EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut m);
        m
    }
}

pub fn pantalla_en_vertical() -> bool {
    let m = modo_actual();
    m.dmPelsHeight > m.dmPelsWidth
}

/// 0, 1, 2 y 3 son 0, 90, 180 y 270 grados. Queda guardado.
pub fn girar(giro: u32) -> bool {
    let mut m = modo_actual();
    unsafe {
        if (m.Anonymous1.Anonymous2.dmDisplayOrientation + giro) % 2 == 1 {
            mem::swap(&mut m.dmPelsWidth, &mut m.dmPelsHeight);
        }
        m.Anonymous1.Anonymous2.dmDisplayOrientation = giro;
        m.dmFields = DM_DISPLAYORIENTATION | DM_PELSWIDTH | DM_PELSHEIGHT;
        ChangeDisplaySettingsW(&m, CDS_UPDATEREGISTRY) == DISP_CHANGE_SUCCESSFUL
    }
}
