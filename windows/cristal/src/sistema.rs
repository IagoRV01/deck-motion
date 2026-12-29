//! Consultas a Windows y dibujo en pantalla.

use crate::{
    datos::Momento,
    lienzo::{Lado, Letras, Tipo},
    pintura::Boton,
    vidrio::Fondo,
};
use std::{mem, path::Path, path::PathBuf, ptr, slice};
use windows_sys::Win32::{
    Foundation::{CloseHandle, BOOL, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT, SIZE, SYSTEMTIME},
    Graphics::{
        Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::*,
        GdiPlus::*,
    },
    Networking::WinHttp::*,
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
        SystemInformation::{GetLocalTime, GetSystemTime},
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
        Time::{
            EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTime, DYNAMIC_TIME_ZONE_INFORMATION,
            TIME_ZONE_INFORMATION,
        },
    },
    UI::{
        HiDpi::{
            GetDpiForMonitor, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
        },
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

/// Ventanas con la barra de título de Windows: se les cambia por una de cristal.
const CON_TITULO: [&str; 9] = [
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
/// Apps que dibujan su propia barra (Firefox; Discord y compañía; las de la Store). Llevan solo
/// el borde de cristal: recortarles la barra les quitaría las pestañas o los botones.
const SOLO_BORDE: [&str; 3] = ["MozillaWindowClass", "Chrome_WidgetWin_1", "ApplicationFrameWindow"];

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

pub fn hay_escritorio() -> bool {
    unsafe { !FindWindowW(ancho("Shell_TrayWnd").as_ptr(), ptr::null()).is_null() }
}

/// Un juego de Steam, BattlEye en marcha o algo a pantalla completa.
pub fn hay_juego() -> bool {
    numero(r"Software\Valve\Steam", "RunningAppID").unwrap_or(0) != 0 || pantalla_completa() || battleye()
}

/// Ocupan toda la pantalla sin ser un juego: el escritorio vacío, Alt+Tab y la vista de tareas.
const DEL_SISTEMA: [&str; 3] = ["#32769", "MultitaskingViewFrame", "ForegroundStaging"];

fn pantalla_completa() -> bool {
    unsafe {
        let v = GetForegroundWindow();
        if v.is_null() || es_escritorio(v) || DEL_SISTEMA.contains(&clase(v).as_str()) {
            return false;
        }
        let mut r: RECT = mem::zeroed();
        GetWindowRect(v, &mut r);
        let p = monitor(v);
        let sin_titulo = GetWindowLongW(v, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION;
        sin_titulo && r.left <= p.left && r.top <= p.top && r.right >= p.right && r.bottom >= p.bottom
    }
}

fn es_escritorio(v: HWND) -> bool {
    ["Progman", "WorkerW"].contains(&clase(v).as_str())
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

/// Cómo hay que enmarcar una ventana.
#[derive(Clone, Copy, PartialEq)]
pub struct Medida {
    /// Lo que se deja visible de la ventana, en pantalla.
    pub zona: Zona,
    pub escala: f32,
    pub con_titulo: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Zona {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Steam comparte clase de ventana con muchos juegos, así que se mira también de quién es.
fn es_steam(v: HWND) -> bool {
    if !["SDL_app", "vguiPopupWindow"].contains(&clase(v).as_str()) {
        return false;
    }
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(v, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return false;
        }
        let (mut b, mut n) = ([0u16; 512], 512);
        QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        let ruta = texto(&b).to_lowercase();
        ruta.ends_with("\\steamwebhelper.exe") || ruta.ends_with("\\steam.exe")
    }
}

/// Medidas del marco, o nada si la ventana no debe llevarlo.
pub fn medir(v: HWND) -> Option<Medida> {
    unsafe {
        let e = estilo(v);
        let normal = IsWindowVisible(v) != 0 && IsIconic(v) == 0 && IsZoomed(v) == 0 && GetAncestor(v, GA_ROOT) == v;
        if !normal {
            return None;
        }
        let nombre = clase(v);
        let con_titulo = e & WS_CAPTION == WS_CAPTION && CON_TITULO.contains(&nombre.as_str());
        // Los menús y avisos de estas apps usan la misma clase, pero tienen dueña o no se estiran.
        let principal = e & (WS_THICKFRAME | WS_MAXIMIZEBOX) != 0 && GetWindow(v, GW_OWNER).is_null();
        if !con_titulo && !(principal && (SOLO_BORDE.contains(&nombre.as_str()) || es_steam(v))) {
            return None;
        }
        let mut oculta = 0u32;
        DwmGetWindowAttribute(v, DWMWA_CLOAKED as u32, (&mut oculta as *mut u32).cast(), 4);
        if oculta != 0 {
            return None;
        }
        let dpi = escala_de(v);
        let mut r: RECT = mem::zeroed();
        GetWindowRect(v, &mut r);
        let zona = if con_titulo {
            let mut c: RECT = mem::zeroed();
            let mut o = POINT { x: 0, y: 0 };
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
            Zona { left: o.x, top: arriba, right: o.x + c.right + dx, bottom: o.y + c.bottom + dy }
        } else {
            // Sin los bordes invisibles que Windows 10 deja para estirar.
            let mut b: RECT = r;
            let bytes = mem::size_of::<RECT>() as u32;
            if DwmGetWindowAttribute(v, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut b as *mut RECT).cast(), bytes) != 0 {
                b = r;
            }
            Zona { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
        };
        let p = monitor(v);
        let entera = zona.left <= p.left && zona.top <= p.top && zona.right >= p.right && zona.bottom >= p.bottom;
        let cabe = zona.right - zona.left > 60 && zona.bottom - zona.top > 20;
        (cabe && !entera).then_some(Medida { zona, escala: dpi as f32 / 96.0, con_titulo })
    }
}

fn monitor(v: HWND) -> RECT {
    unsafe {
        let mut m: MONITORINFO = mem::zeroed();
        m.cbSize = mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m);
        m.rcMonitor
    }
}

pub fn tiene_recorte(v: HWND) -> bool {
    unsafe {
        let mut r: RECT = mem::zeroed();
        GetWindowRgnBox(v, &mut r) != 0
    }
}

/// Deja un widget justo encima del escritorio: por debajo de las demás ventanas, pero visible
/// también con «Mostrar escritorio», que sube el escritorio por encima de todo.
pub fn asentar(v: HWND) {
    const NADA: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let recorrer = |hacia| {
        std::iter::successors(Some(v), move |&p| Some(unsafe { GetWindow(p, hacia) }).filter(|p| !p.is_null()))
            .skip(1)
            .filter(|&p| unsafe { IsWindowVisible(p) != 0 })
    };
    unsafe {
        if let Some(escritorio) = recorrer(GW_HWNDPREV).filter(|&p| es_escritorio(p)).last() {
            SetWindowPos(v, GetWindow(escritorio, GW_HWNDPREV), 0, 0, 0, 0, NADA);
        } else if recorrer(GW_HWNDNEXT).any(|p| estilo(p) & WS_CAPTION == WS_CAPTION) {
            SetWindowPos(v, HWND_BOTTOM, 0, 0, 0, 0, NADA);
        }
    }
}

/// Los puntos por pulgada de la pantalla donde está la ventana. No vale preguntar por la ventana:
/// Windows amplía las de programas antiguos, que siempre responden 96.
fn escala_de(v: HWND) -> u32 {
    unsafe {
        let (mut x, mut y) = (0, 0);
        GetDpiForMonitor(MonitorFromWindow(v, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut x, &mut y);
        x.max(96)
    }
}

/// Escala de la pantalla principal.
pub fn escala() -> f32 {
    escala_de(ptr::null_mut()) as f32 / 96.0
}

/// La pantalla menos la barra de tareas.
pub fn zona_libre() -> RECT {
    unsafe {
        let mut r: RECT = mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        r
    }
}

pub fn cursor() -> POINT {
    unsafe {
        let mut p: POINT = mem::zeroed();
        GetCursorPos(&mut p);
        p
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

/// Ejecuta `f` con un lienzo de Windows de w por h y sus píxeles.
fn con_mapa<T>(w: i32, h: i32, f: impl FnOnce(HDC, &mut [u32]) -> T) -> Option<T> {
    unsafe {
        let dc = CreateCompatibleDC(ptr::null_mut());
        let mut bits = ptr::null_mut();
        let mapa = CreateDIBSection(dc, &cabecera(w, h), DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        let mut salida = None;
        if !mapa.is_null() {
            let anterior = SelectObject(dc, mapa);
            salida = Some(f(dc, slice::from_raw_parts_mut(bits.cast(), (w * h) as usize)));
            SelectObject(dc, anterior);
            DeleteObject(mapa);
        }
        DeleteDC(dc);
        salida
    }
}

/// Las letras de Windows. GDI no escribe el alfa, así que se dibuja en blanco sobre negro y
/// el color sirve de máscara.
pub struct Gdi;

impl Letras for Gdi {
    fn mascara(&self, texto: &str, w: i32, h: i32, tipo: Tipo) -> Vec<u8> {
        if w <= 0 || h <= 0 {
            return vec![];
        }
        con_mapa(w, h, |dc, px| unsafe {
            let nombre = ancho("Segoe UI"); // Windows la cambia por la letra elegida.
            let (alto, peso) = (-tipo.alto.round() as i32, if tipo.negrita { 700 } else { 400 });
            let letra = CreateFontW(
                alto,
                0,
                0,
                0,
                peso,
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
            let anterior = SelectObject(dc, letra);
            SetTextColor(dc, 0x00FF_FFFF);
            SetBkMode(dc, TRANSPARENT as _);
            let mut t = ancho(texto);
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            let lado = match tipo.lado {
                Lado::Izquierda => DT_LEFT,
                Lado::Centro => DT_CENTER,
                Lado::Derecha => DT_RIGHT,
            };
            let modo = if tipo.parrafo { DT_WORDBREAK | DT_EDITCONTROL } else { DT_SINGLELINE | DT_VCENTER };
            DrawTextW(dc, t.as_mut_ptr(), -1, &mut r, lado | modo | DT_END_ELLIPSIS | DT_NOPREFIX);
            GdiFlush();
            SelectObject(dc, anterior);
            DeleteObject(letra);
            px.iter().map(|p| (p >> 8) as u8).collect()
        })
        .unwrap_or_default()
    }
}

/// Pinta una ventana normal.
pub fn volcar(v: HWND, w: i32, h: i32, pixeles: &[u32]) {
    con_mapa(w, h, |dc, px| unsafe {
        px.copy_from_slice(pixeles);
        let destino = GetDC(v);
        BitBlt(destino, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        ReleaseDC(v, destino);
    });
}

/// Pinta y coloca una ventana con transparencia propia.
pub fn volcar_capa(v: HWND, (x, y): (i32, i32), w: i32, h: i32, pixeles: &[u32]) {
    con_mapa(w, h, |dc, px| unsafe {
        px.copy_from_slice(pixeles);
        let (sitio, medida, cero) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
        let mezcla = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(v, ptr::null_mut(), &sitio, &medida, dc, &cero, 0, &mezcla, ULW_ALPHA);
    });
}

/// Lo que se ve detrás de una ventana nuestra. Se la excluye de la captura solo ese instante,
/// para que siga saliendo en las capturas de pantalla. Requiere Windows 10 2004 o posterior.
pub fn detras(v: HWND, r: &Zona) -> Option<Fondo> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        if SetWindowDisplayAffinity(v, WDA_EXCLUDEFROMCAPTURE) == 0 {
            return None;
        }
        DwmFlush();
        let copia = con_mapa(w, h, |dc, px| {
            let pantalla = GetDC(ptr::null_mut());
            BitBlt(dc, 0, 0, w, h, pantalla, r.left, r.top, SRCCOPY);
            ReleaseDC(ptr::null_mut(), pantalla);
            GdiFlush();
            px.to_vec()
        });
        SetWindowDisplayAffinity(v, WDA_NONE);
        Some(Fondo::nuevo(r.left, r.top, w as usize, h as usize, copia?))
    }
}

/// Carga una imagen y la recorta para llenar w por h.
pub fn imagen(ruta: &Path, w: i32, h: i32) -> Option<Vec<u32>> {
    let ruta = ancho(ruta.to_str()?);
    unsafe {
        let mut sesion = 0;
        let inicio = GdiplusStartupInput { GdiplusVersion: 1, ..mem::zeroed() };
        if GdiplusStartup(&mut sesion, &inicio, ptr::null_mut()) != 0 {
            return None;
        }
        let mut origen = ptr::null_mut();
        let mut salida = None;
        if GdipCreateBitmapFromFile(ruta.as_ptr(), &mut origen) == 0 {
            let (mut iw, mut ih) = (0, 0);
            GdipGetImageWidth(origen.cast(), &mut iw);
            GdipGetImageHeight(origen.cast(), &mut ih);
            let f = (iw as f32 / w as f32).min(ih as f32 / h as f32);
            let (cw, ch) = ((w as f32 * f) as i32, (h as f32 * f) as i32);
            let mut px = vec![0u32; (w * h) as usize];
            let (mut destino, mut g) = (ptr::null_mut(), ptr::null_mut());
            const RGB32: i32 = 0x0002_2009;
            if GdipCreateBitmapFromScan0(w, h, w * 4, RGB32, px.as_mut_ptr().cast(), &mut destino) == 0 {
                GdipGetImageGraphicsContext(destino.cast(), &mut g);
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
                let (cx, cy) = ((iw as i32 - cw) / 2, (ih as i32 - ch) / 2);
                let bien = GdipDrawImageRectRectI(
                    g,
                    origen.cast(),
                    0,
                    0,
                    w,
                    h,
                    cx,
                    cy,
                    cw,
                    ch,
                    UnitPixel,
                    ptr::null(),
                    0,
                    ptr::null_mut(),
                ) == 0;
                GdipDeleteGraphics(g);
                GdipDisposeImage(destino.cast());
                salida = bien.then_some(px);
            }
            GdipDisposeImage(origen.cast());
        }
        GdiplusShutdown(sesion);
        salida
    }
}

/// El fondo de escritorio tal como se ve en la pantalla principal.
pub fn fondo_escritorio() -> Fondo {
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN).max(1), GetSystemMetrics(SM_CYSCREEN).max(1));
        let mut b = [0u16; 512];
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, 512, b.as_mut_ptr().cast(), 0);
        let px = imagen(Path::new(&texto(&b)), w, h).unwrap_or_else(|| {
            let c = GetSysColor(COLOR_DESKTOP);
            vec![(c & 255) << 16 | c & 0xFF00 | c >> 16 & 255; (w * h) as usize]
        });
        Fondo::nuevo(0, 0, w as usize, h as usize, px)
    }
}

fn momento(s: &SYSTEMTIME) -> Momento {
    Momento {
        año: s.wYear as i32,
        mes: s.wMonth as u32,
        dia: s.wDay as u32,
        hora: s.wHour as u32,
        minuto: s.wMinute as u32,
        segundo: s.wSecond as u32,
    }
}

pub fn ahora() -> Momento {
    unsafe {
        let mut s: SYSTEMTIME = mem::zeroed();
        GetLocalTime(&mut s);
        momento(&s)
    }
}

/// La hora en cuatro ciudades, con el horario de verano de cada una.
pub fn mundo() -> Vec<(&'static str, Momento)> {
    const CIUDADES: [(&str, &str); 4] = [
        ("Los Ángeles", "Pacific Standard Time"),
        ("Nueva York", "Eastern Standard Time"),
        ("Londres", "GMT Standard Time"),
        ("Tokio", "Tokyo Standard Time"),
    ];
    unsafe {
        let mut utc: SYSTEMTIME = mem::zeroed();
        GetSystemTime(&mut utc);
        let mut horas = [None; 4];
        let mut z: DYNAMIC_TIME_ZONE_INFORMATION = mem::zeroed();
        let mut n = 0;
        while EnumDynamicTimeZoneInformation(n, &mut z) == 0 {
            n += 1;
            let nombre = texto(&z.TimeZoneKeyName);
            if let Some(i) = CIUDADES.iter().position(|c| c.1 == nombre) {
                let regla = TIME_ZONE_INFORMATION {
                    Bias: z.Bias,
                    StandardName: z.StandardName,
                    StandardDate: z.StandardDate,
                    StandardBias: z.StandardBias,
                    DaylightName: z.DaylightName,
                    DaylightDate: z.DaylightDate,
                    DaylightBias: z.DaylightBias,
                };
                let mut local: SYSTEMTIME = mem::zeroed();
                if SystemTimeToTzSpecificLocalTime(&regla, &utc, &mut local) != 0 {
                    horas[i] = Some(momento(&local));
                }
            }
        }
        CIUDADES.iter().zip(horas).filter_map(|(c, h)| Some((c.0, h?))).collect()
    }
}

/// Porcentaje de carga, si hay batería, y si está enchufada.
pub fn bateria() -> (Option<u32>, bool) {
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = mem::zeroed();
        GetSystemPowerStatus(&mut s);
        let sin = s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100;
        ((!sin).then_some(s.BatteryLifePercent as u32), s.ACLineStatus == 1)
    }
}

/// Abre un fichero de texto con el Bloc de notas.
pub fn editar(fichero: &Path) {
    let entre_comillas = ancho(&format!("\"{}\"", fichero.display()));
    let programa = ancho("notepad.exe");
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            programa.as_ptr(),
            entre_comillas.as_ptr(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
}

/// Carpeta con las opciones, las notas y los recordatorios de esta cuenta.
pub fn carpeta() -> PathBuf {
    let c = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("DeckCristal");
    let _ = std::fs::create_dir_all(&c);
    c
}

/// Lo que responde una dirección HTTPS, si responde bien.
pub fn descargar(servidor: &str, ruta: &str) -> Option<String> {
    unsafe {
        let (agente, get) = (ancho("deck-cristal"), ancho("GET"));
        let sesion = WinHttpOpen(agente.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, ptr::null(), ptr::null(), 0);
        WinHttpSetTimeouts(sesion, 10_000, 10_000, 10_000, 10_000);
        let conexion = WinHttpConnect(sesion, ancho(servidor).as_ptr(), 443, 0);
        let peticion = WinHttpOpenRequest(
            conexion,
            get.as_ptr(),
            ancho(ruta).as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        let mut cuerpo = vec![];
        let mut bien = !peticion.is_null()
            && WinHttpSendRequest(peticion, ptr::null(), 0, ptr::null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(peticion, ptr::null_mut()) != 0;
        let mut trozo = [0u8; 4096];
        while bien {
            let mut n = 0;
            bien = WinHttpReadData(peticion, trozo.as_mut_ptr().cast(), 4096, &mut n) != 0;
            if n == 0 || cuerpo.len() > 1 << 20 {
                break;
            }
            cuerpo.extend_from_slice(&trozo[..n as usize]);
        }
        for h in [peticion, conexion, sesion] {
            if !h.is_null() {
                WinHttpCloseHandle(h);
            }
        }
        bien.then(|| String::from_utf8_lossy(&cuerpo).into_owned())
    }
}
