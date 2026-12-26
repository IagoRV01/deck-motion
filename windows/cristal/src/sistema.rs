//! Consultas a Windows y dibujo en pantalla.

use crate::pintura::Boton;
use std::{mem, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, BOOL, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmExtendFrameIntoClientArea, DwmGetWindowAttribute, DWMWA_CLOAKED},
        Gdi::*,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
        LibraryLoader::{GetModuleHandleW, GetProcAddress},
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
    UI::{
        Controls::MARGINS,
        HiDpi::{
            GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        },
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::*,
    },
};

/// Ventanas con la barra de título de Windows. Firefox, Steam y Discord dibujan la suya, así
/// que no están: recortársela les quitaría las pestañas o los botones.
const CLASES: [&str; 9] = [
    "CabinetWClass",
    "ConsoleWindowClass",
    "Notepad",
    "WordPadClass",
    "MSPaintApp",
    "RegEdit_RegEdit",
    "MMCMainFrame",
    "TaskManagerWindow",
    "#32770",
];

pub fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn por_pixeles() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

fn numero(clave: &str, nombre: &str) -> Option<u32> {
    let (clave, nombre) = (ancho(clave), ancho(nombre));
    let (mut v, mut n) = (0u32, 4u32);
    let destino = (&mut v as *mut u32).cast();
    let tipo = RRF_RT_REG_DWORD;
    let error = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, clave.as_ptr(), nombre.as_ptr(), tipo, ptr::null_mut(), destino, &mut n)
    };
    (error == 0).then_some(v)
}

pub fn tema_claro() -> bool {
    numero(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") != Some(0)
}

pub fn hay_escritorio() -> bool {
    unsafe { !FindWindowW(ancho("Shell_TrayWnd").as_ptr(), ptr::null()).is_null() }
}

/// Un juego de Steam, BattlEye en marcha o algo a pantalla completa.
pub fn hay_juego() -> bool {
    numero(r"Software\Valve\Steam", "RunningAppID").unwrap_or(0) != 0 || pantalla_completa() || battleye()
}

fn pantalla_completa() -> bool {
    unsafe {
        let v = GetForegroundWindow();
        if v.is_null() || ["Progman", "WorkerW"].contains(&clase(v).as_str()) {
            return false;
        }
        let mut r: RECT = mem::zeroed();
        let mut m: MONITORINFO = mem::zeroed();
        m.cbSize = mem::size_of::<MONITORINFO>() as u32;
        GetWindowRect(v, &mut r);
        GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m);
        let p = m.rcMonitor;
        let sin_titulo = GetWindowLongW(v, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION;
        sin_titulo && r.left <= p.left && r.top <= p.top && r.right >= p.right && r.bottom >= p.bottom
    }
}

fn battleye() -> bool {
    unsafe {
        let lista = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if lista == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut p: PROCESSENTRY32W = mem::zeroed();
        p.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut hay = false;
        let mut sigue = Process32FirstW(lista, &mut p) != 0;
        while sigue && !hay {
            hay = texto(&p.szExeFile).eq_ignore_ascii_case("BEService.exe");
            sigue = Process32NextW(lista, &mut p) != 0;
        }
        CloseHandle(lista);
        hay
    }
}

fn texto(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

fn clase(v: HWND) -> String {
    let mut b = [0u16; 64];
    unsafe { GetClassNameW(v, b.as_mut_ptr(), 64) };
    texto(&b)
}

pub fn titulo(v: HWND) -> String {
    let mut b = [0u16; 256];
    unsafe { GetWindowTextW(v, b.as_mut_ptr(), 256) };
    texto(&b)
}

pub fn ventanas() -> Vec<HWND> {
    unsafe extern "system" fn una(v: HWND, l: LPARAM) -> BOOL {
        (*(l as *mut Vec<HWND>)).push(v);
        1
    }
    let mut todas: Vec<HWND> = vec![];
    unsafe { EnumWindows(Some(una), &mut todas as *mut _ as LPARAM) };
    todas
}

fn estilo(v: HWND) -> u32 {
    unsafe { GetWindowLongW(v, GWL_STYLE) as u32 }
}

pub fn se_estira(v: HWND) -> bool {
    estilo(v) & WS_THICKFRAME != 0
}

pub fn botones(v: HWND) -> Vec<Boton> {
    let e = estilo(v);
    let mut b = vec![];
    if e & WS_MINIMIZEBOX != 0 {
        b.push(Boton::Minimizar);
    }
    if e & WS_MAXIMIZEBOX != 0 {
        b.push(Boton::Maximizar);
    }
    if e & WS_SYSMENU != 0 {
        b.push(Boton::Cerrar);
    }
    b
}

/// Zona de contenido en pantalla y escala, o nada si la ventana no debe llevar marco.
pub fn medir(v: HWND) -> Option<(RECT, f32)> {
    unsafe {
        let e = estilo(v);
        let normal = IsWindowVisible(v) != 0 && IsIconic(v) == 0 && IsZoomed(v) == 0 && GetAncestor(v, GA_ROOT) == v;
        if !normal || e & WS_CAPTION != WS_CAPTION || !CLASES.contains(&clase(v).as_str()) {
            return None;
        }
        let mut oculta = 0u32;
        DwmGetWindowAttribute(v, DWMWA_CLOAKED as u32, (&mut oculta as *mut u32).cast(), 4);
        if oculta != 0 {
            return None;
        }
        let dpi = GetDpiForWindow(v).max(96);
        let (mut r, mut c): (RECT, RECT) = mem::zeroed();
        let mut o = POINT { x: 0, y: 0 };
        GetWindowRect(v, &mut r);
        GetClientRect(v, &mut c);
        ClientToScreen(v, &mut o);
        let borde = if e & WS_THICKFRAME != 0 {
            GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        } else {
            GetSystemMetricsForDpi(SM_CYFIXEDFRAME, dpi)
        };
        // Desde arriba de la ventana y no desde el cliente, para no comerse la barra de menús.
        let arriba = r.top + borde + GetSystemMetricsForDpi(SM_CYCAPTION, dpi);
        // Las barras de desplazamiento propias de la ventana no cuentan como cliente.
        let dx = if e & WS_VSCROLL != 0 { GetSystemMetricsForDpi(SM_CXVSCROLL, dpi) } else { 0 };
        let dy = if e & WS_HSCROLL != 0 { GetSystemMetricsForDpi(SM_CYHSCROLL, dpi) } else { 0 };
        let zona = RECT { left: o.x, top: arriba, right: o.x + c.right + dx, bottom: o.y + c.bottom + dy };
        (zona.right - zona.left > 60 && zona.bottom - zona.top > 20).then_some((zona, dpi as f32 / 96.0))
    }
}

/// Botón principal del ratón, también para quien los tenga cambiados.
pub fn boton_pulsado() -> bool {
    unsafe {
        let b = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(b as i32) < 0
    }
}

pub fn justo_detras(marco: HWND, ventana: HWND) -> bool {
    unsafe { GetWindow(ventana, GW_HWNDNEXT) == marco }
}

/// Desenfoca lo que hay detrás de una ventana nuestra. `SetWindowCompositionAttribute` no está
/// documentada, pero es la que usa el propio Windows 10; si faltara, queda el cristal sin desenfoque.
pub fn desenfocar(marco: HWND) {
    #[repr(C)]
    struct Politica {
        estado: u32,
        opciones: u32,
        color: u32,
        animacion: u32,
    }
    #[repr(C)]
    struct Atributo {
        cual: u32,
        datos: *mut Politica,
        bytes: usize,
    }
    type Funcion = unsafe extern "system" fn(HWND, *mut Atributo) -> BOOL;
    unsafe {
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        DwmExtendFrameIntoClientArea(marco, &m);
        let user32 = GetModuleHandleW(ancho("user32.dll").as_ptr());
        if let Some(f) = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast()) {
            let f: Funcion = mem::transmute(f);
            let mut p = Politica { estado: 3, opciones: 0, color: 0, animacion: 0 }; // 3: desenfoque
            f(marco, &mut Atributo { cual: 19, datos: &mut p, bytes: mem::size_of::<Politica>() });
        }
    }
}

fn cabecera(w: i32, h: i32) -> BITMAPINFO {
    let mut i: BITMAPINFO = unsafe { mem::zeroed() };
    i.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
    i.bmiHeader.biWidth = w;
    i.bmiHeader.biHeight = -h; // De arriba abajo.
    i.bmiHeader.biPlanes = 1;
    i.bmiHeader.biBitCount = 32;
    i
}

/// Cobertura del título (0 a 255). GDI no escribe el alfa, así que se dibuja en blanco sobre
/// negro y se usa el color como máscara.
pub fn letras(titulo: &str, w: i32, h: i32, hueco: (i32, i32), escala: f32) -> Vec<u8> {
    unsafe {
        let dc = CreateCompatibleDC(ptr::null_mut());
        let mut bits = ptr::null_mut();
        let mapa = CreateDIBSection(dc, &cabecera(w, h), DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if mapa.is_null() {
            DeleteDC(dc);
            return vec![];
        }
        let nombre = ancho("Segoe UI"); // Windows la cambia por la letra elegida.
        let letra = CreateFontW(
            -(13.0 * escala) as i32,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            nombre.as_ptr(),
        );
        let (mapa0, letra0) = (SelectObject(dc, mapa), SelectObject(dc, letra));
        SetTextColor(dc, 0x00FF_FFFF);
        SetBkMode(dc, TRANSPARENT as _);
        let mut t = ancho(titulo);
        let mut r = RECT { left: hueco.0, top: 0, right: hueco.1, bottom: h };
        DrawTextW(dc, t.as_mut_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        GdiFlush();
        let salida =
            std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().map(|p| (p >> 8) as u8).collect();
        SelectObject(dc, mapa0);
        SelectObject(dc, letra0);
        DeleteObject(letra);
        DeleteObject(mapa);
        DeleteDC(dc);
        salida
    }
}

/// Con `BitBlt` desde una sección DIB, que es lo que conserva el alfa para el compositor.
pub fn volcar(marco: HWND, w: i32, h: i32, pixeles: &[u32]) {
    unsafe {
        let destino = GetDC(marco);
        let dc = CreateCompatibleDC(destino);
        let mut bits = ptr::null_mut();
        let mapa = CreateDIBSection(dc, &cabecera(w, h), DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if !mapa.is_null() {
            ptr::copy_nonoverlapping(pixeles.as_ptr(), bits.cast(), pixeles.len().min((w * h) as usize));
            let anterior = SelectObject(dc, mapa);
            BitBlt(destino, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            SelectObject(dc, anterior);
            DeleteObject(mapa);
        }
        DeleteDC(dc);
        ReleaseDC(marco, destino);
    }
}
