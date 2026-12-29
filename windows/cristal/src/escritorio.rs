//! Las ventanas de los widgets y el panel para elegirlos.

use crate::{
    datos::{self, Prevision},
    dibujo::{self, Accion, Informe, MARGEN, PANEL},
    fondo,
    opciones::{repartir, Opciones, Widget, HUECO, PEQUEÑO},
    sistema::{self, Zona},
    vidrio::Fondo,
};
use std::{
    cell::{Cell, RefCell},
    env, fs,
    path::PathBuf,
    ptr,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn, ValidateRect},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
        WindowsAndMessaging::*,
    },
};

pub const CLASE: &str = "DeckWidget";
pub const CLASE_PANEL: &str = "DeckPanel";
const ARRASTRE: usize = 2;

/// Un widget en pantalla. (`x`, `y`) es la esquina de la lámina, sin contar la sombra.
struct Vivo {
    cual: Widget,
    ventana: HWND,
    x: i32,
    y: i32,
    /// Lo que enseñaba la última vez que se pintó.
    pintado: String,
}

#[derive(Clone, Copy)]
struct Arrastre {
    ventana: HWND,
    raton: (i32, i32),
    inicio: (i32, i32),
    movido: bool,
}

struct Estado {
    opciones: Opciones,
    vivos: Vec<Vivo>,
    informe: Informe,
    arrastre: Option<Arrastre>,
    panel: Option<HWND>,
    escribiendo: bool,
    encima: Option<Accion>,
    segundos: u64,
    fotos: usize,
    pedido: Option<Instant>,
}

thread_local!(static ESTADO: RefCell<Estado> = RefCell::new(Estado {
    opciones: leer_opciones(),
    vivos: vec![],
    informe: Informe::default(),
    arrastre: None,
    panel: None,
    escribiendo: false,
    encima: None,
    segundos: 0,
    fotos: 0,
    pedido: None,
}));

/// Igual que en `marcos`: nunca se llama a Windows con el estado prestado.
fn con<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    ESTADO.with(|e| f(&mut e.borrow_mut()))
}

fn fichero(nombre: &str) -> PathBuf {
    sistema::carpeta().join(nombre)
}

fn leer(nombre: &str) -> String {
    fs::read(fichero(nombre)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Las de fábrica, junto al programa, y encima las que haya elegido el usuario.
fn leer_opciones() -> Opciones {
    let fabrica = env::current_exe().ok().and_then(|e| fs::read_to_string(e.with_file_name("widgets.ini")).ok());
    Opciones::default().leer(&fabrica.unwrap_or_default()).leer(&leer("widgets.ini"))
}

pub fn quiere_marcos() -> bool {
    con(|e| e.opciones.marcos)
}

fn guardar() {
    let _ = fs::write(fichero("widgets.ini"), con(|e| e.opciones.escribir()));
}

/// Crea las ventanas que falten y cierra las que sobren.
pub fn ajustar(activos: bool) {
    let (o, vivos) = con(|e| (e.opciones.clone(), e.vivos.iter().map(|v| v.cual).collect::<Vec<_>>()));
    let quiere = |w: Widget| activos && o.widgets && o.puesto(w).visible;
    for w in vivos.iter().copied().filter(|&w| !quiere(w)) {
        let sobra = con(|e| e.vivos.iter().position(|v| v.cual == w).map(|i| e.vivos.remove(i).ventana));
        sobra.map(|v| unsafe { DestroyWindow(v) });
    }
    if !activos {
        return cerrar_panel();
    }
    let nuevos = Widget::TODOS.into_iter().filter(|&w| quiere(w) && !vivos.contains(&w)).count();
    if nuevos > 0 {
        informar(true);
    }
    colocar();
}

/// Da su sitio a cada widget visible: el elegido, si cabe en la pantalla, o el que le toque.
fn colocar() {
    let o = con(|e| e.opciones.clone());
    if !o.widgets {
        return;
    }
    let (e, z) = (sistema::escala(), sistema::zona_libre());
    let (ancho, alto) = ((z.right - z.left) as f32 / e, (z.bottom - z.top) as f32 / e);
    let visibles: Vec<Widget> = Widget::TODOS.into_iter().filter(|&w| o.puesto(w).visible).collect();
    let sueltos: Vec<Widget> = visibles.iter().copied().filter(|&w| o.puesto(w).sitio.is_none()).collect();
    let mut turno = repartir(&sueltos, ancho, alto).into_iter();
    for w in visibles {
        let (x, y) = o.puesto(w).sitio.unwrap_or_else(|| {
            let (x, y) = turno.next().unwrap_or_default();
            (z.left + (x * e) as i32, z.top + (y * e) as i32)
        });
        let hasta = |fin: i32, lado: f32| fin - (lado * e) as i32;
        let x = x.min(hasta(z.right, w.ancho())).max(z.left);
        let y = y.min(hasta(z.bottom, PEQUEÑO)).max(z.top);
        let nueva = con(|e| match e.vivos.iter_mut().find(|v| v.cual == w) {
            Some(v) if (v.x, v.y) == (x, y) => false,
            Some(v) => {
                (v.x, v.y, v.pintado) = (x, y, String::new());
                false
            }
            None => true,
        });
        if nueva {
            let estilo = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let ventana = crear(CLASE, estilo);
            con(|e| e.vivos.push(Vivo { cual: w, ventana, x, y, pintado: String::new() }));
            pintar(ventana);
            unsafe {
                ShowWindow(ventana, SW_SHOWNOACTIVATE);
                ordenando(|| SetWindowPos(ventana, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE));
            }
        }
    }
    repintar();
}

thread_local!(static ORDENANDO: Cell<bool> = const { Cell::new(false) });

/// Los widgets solo cambian de altura aquí dentro; si no, taparían las ventanas al repintarse.
fn ordenando<T>(f: impl FnOnce() -> T) -> T {
    ORDENANDO.set(true);
    let r = f();
    ORDENANDO.set(false);
    r
}

fn crear(clase: &str, estilo: u32) -> HWND {
    let (clase, titulo) = (sistema::ancho(clase), sistema::ancho("Widgets"));
    unsafe {
        let modulo = GetModuleHandleW(ptr::null());
        let nadie = ptr::null_mut();
        CreateWindowExW(
            estilo,
            clase.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            nadie,
            nadie,
            modulo,
            ptr::null(),
        )
    }
}

/// Cada segundo.
pub fn latido() {
    con(|e| e.segundos += 1);
    if con(|e| e.vivos.is_empty()) {
        return;
    }
    informar(false);
    repintar();
    let ventanas: Vec<HWND> = con(|e| e.vivos.iter().map(|v| v.ventana).collect());
    ordenando(|| ventanas.into_iter().for_each(sistema::asentar));
}

/// Pone al día lo que saben los widgets visibles.
fn informar(todo: bool) {
    let ahora = sistema::ahora();
    let (o, segundos, minuto) = con(|e| {
        let cambia = e.informe.ahora.minuto != ahora.minuto;
        e.informe.ahora = ahora;
        (e.opciones.clone(), e.segundos, cambia)
    });
    let ve = |w: Widget| o.widgets && o.puesto(w).visible;
    if (todo || minuto) && ve(Widget::Mundial) {
        let mundo = sistema::mundo();
        con(|e| e.informe.mundo = mundo);
    }
    if todo || segundos % 5 == 0 {
        let bateria = sistema::bateria();
        let (notas, recordatorios) = (leer("notas.txt"), leer("recordatorios.txt"));
        con(|e| (e.informe.bateria, e.informe.notas, e.informe.recordatorios) = (bateria, notas, recordatorios));
    }
    if ve(Widget::Fotos) && (todo || segundos % 600 == 0) {
        siguiente_foto();
    }
    if ve(Widget::Tiempo) {
        pedir_prevision(&o.ciudad);
    }
}

fn siguiente_foto() {
    let carpeta = PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures");
    let mut fotos: Vec<PathBuf> = fs::read_dir(carpeta)
        .into_iter()
        .flatten()
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|f| {
            let tipo = f.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            ["jpg", "jpeg", "png", "bmp"].contains(&tipo.as_str())
        })
        .collect();
    fotos.sort();
    let n = con(|e| {
        e.fotos += 1;
        e.fotos - 1
    });
    let e = sistema::escala();
    let (w, h) = (((Widget::Fotos.ancho() - 14.0) * e) as i32, ((PEQUEÑO - 14.0) * e) as i32);
    let foto = fotos.get(n % fotos.len().max(1)).and_then(|f| sistema::imagen(f, w, h));
    con(|e| e.informe.foto = foto.map(|px| Fondo::nuevo(0, 0, w as usize, h as usize, px)));
}

static LLEGADA: Mutex<Option<Option<Prevision>>> = Mutex::new(None);

/// Pide el tiempo cada media hora, o cada cinco minutos si falló. A Open-Meteo solo le llega
/// el nombre de la ciudad.
fn pedir_prevision(ciudad: &str) {
    if let Some(p) = LLEGADA.lock().ok().and_then(|mut l| l.take()) {
        con(|e| e.informe.prevision = p);
    }
    let toca = con(|e| {
        e.informe.sin_ciudad = ciudad.trim().is_empty();
        if e.informe.sin_ciudad {
            e.informe.prevision = None;
            return false;
        }
        let espera = Duration::from_secs(if e.informe.prevision.is_some() { 1800 } else { 300 });
        let toca = e.pedido.is_none_or(|t| t.elapsed() > espera);
        if toca {
            e.pedido = Some(Instant::now());
        }
        toca
    });
    if toca {
        let ciudad = ciudad.trim().to_string();
        thread::spawn(move || {
            let p = prevision(&ciudad);
            if let Ok(mut l) = LLEGADA.lock() {
                *l = Some(p);
            }
        });
    }
}

fn prevision(ciudad: &str) -> Option<Prevision> {
    let nombre: String = ciudad.bytes().map(|b| format!("%{b:02X}")).collect();
    let busca = format!("/v1/search?count=1&language=es&name={nombre}");
    let (nombre, lat, lon) = datos::leer_ciudad(&sistema::descargar("geocoding-api.open-meteo.com", &busca)?)?;
    let ruta = format!(
        "/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day\
         &hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=2"
    );
    datos::leer_prevision(&sistema::descargar("api.open-meteo.com", &ruta)?, &nombre)
}

/// Lo que cambia el aspecto de un widget.
fn contenido(w: Widget, i: &Informe) -> String {
    let m = &i.ahora;
    match w {
        Widget::Reloj => format!("{m:?}"),
        Widget::Mundial => format!("{:?}", i.mundo),
        Widget::Calendario => format!("{} {} {}", m.año, m.mes, m.dia),
        Widget::Tiempo => format!("{:?} {}", i.prevision, i.sin_ciudad),
        Widget::Bateria => format!("{:?}", i.bateria),
        Widget::Notas => format!("n{}", i.notas),
        Widget::Recordatorios => format!("r{}", i.recordatorios),
        Widget::Fotos => format!("{} {}", i.foto.is_some(), i.foto.as_ref().map_or(0, |f| f.px.as_ptr() as usize)),
    }
}

/// Pinta los widgets que hayan cambiado.
fn repintar() {
    let cambiados: Vec<HWND> = con(|e| {
        let i = &e.informe;
        e.vivos.iter().filter(|v| v.pintado != contenido(v.cual, i)).map(|v| v.ventana).collect()
    });
    cambiados.into_iter().for_each(pintar);
}

fn pintar(ventana: HWND) {
    let (escala, f) = (sistema::escala(), fondo::actual());
    let m = (MARGEN * escala).round() as i32;
    // Aquí solo se dibuja en memoria: GDI para las letras no devuelve el control a las ventanas.
    let listo = con(|e| {
        let i = &e.informe;
        let v = e.vivos.iter_mut().find(|v| v.ventana == ventana)?;
        v.pintado = contenido(v.cual, i);
        let origen = (v.x - m, v.y - m);
        Some((origen, dibujo::widget(v.cual, i, &f, origen, escala, &sistema::Gdi)))
    });
    if let Some((origen, l)) = listo {
        sistema::volcar_capa(ventana, origen, l.w, l.h, &l.bgra());
    }
}

/// Ha cambiado el fondo o la pantalla.
pub fn renovar() {
    fondo::olvidar();
    con(|e| e.vivos.iter_mut().for_each(|v| v.pintado.clear()));
    colocar();
    pintar_panel();
}

fn punto(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}

pub unsafe extern "system" fn al_widget(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp == ARRASTRE => arrastrar(w),
        WM_WINDOWPOSCHANGING if !ORDENANDO.get() => (*(lp as *mut WINDOWPOS)).flags |= SWP_NOZORDER,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            let c = sistema::cursor();
            con(|e| {
                let inicio = e.vivos.iter().find(|v| v.ventana == w).map_or((0, 0), |v| (v.x, v.y));
                e.arrastre = Some(Arrastre { ventana: w, raton: (c.x, c.y), inicio, movido: false });
            });
            SetTimer(w, ARRASTRE, 10, None);
        }
        WM_LBUTTONUP => {
            let quieto = con(|e| e.arrastre.is_some_and(|a| !a.movido));
            arrastrar(w);
            if quieto && con(|e| e.arrastre.is_none()) {
                pulsar(w, punto(lp));
            }
        }
        WM_RBUTTONUP => abrir_panel(),
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

/// Mueve el widget con el ratón. Al soltarlo se alinea con los de al lado y se recuerda el sitio.
unsafe fn arrastrar(w: HWND) {
    let Some(mut a) = con(|e| e.arrastre.filter(|a| a.ventana == w)) else {
        KillTimer(w, ARRASTRE);
        return;
    };
    let c = sistema::cursor();
    let (dx, dy) = (c.x - a.raton.0, c.y - a.raton.1);
    a.movido |= dx.abs() + dy.abs() > 5;
    let suelto = !sistema::boton_pulsado();
    let (escala, z) = (sistema::escala(), sistema::zona_libre());
    let movido = con(|e| {
        e.arrastre = (!suelto).then_some(a);
        if !a.movido {
            return false;
        }
        let px = |v: f32| (v * escala) as i32;
        let Some(i) = e.vivos.iter().position(|v| v.ventana == w) else { return false };
        let (cual, antes) = (e.vivos[i].cual, (e.vivos[i].x, e.vivos[i].y));
        let (mut x, mut y) = (a.inicio.0 + dx, a.inicio.1 + dy);
        if suelto {
            let (h, mio) = (px(HUECO), px(cual.ancho()));
            let otros = || e.vivos.iter().filter(|v| v.ventana != w);
            let en_x = otros().flat_map(|v| [v.x, v.x + px(v.cual.ancho()) + h, v.x - mio - h]);
            x = iman(x, en_x.chain([z.left + h, z.right - mio - h]), px(14.0));
            let en_y = otros().flat_map(|v| [v.y, v.y + px(PEQUEÑO) + h, v.y - px(PEQUEÑO) - h]);
            y = iman(y, en_y.chain([z.top + h, z.bottom - px(PEQUEÑO) - h]), px(14.0));
            e.opciones.puesto_mut(cual).sitio = Some((x, y));
        }
        (e.vivos[i].x, e.vivos[i].y) = (x, y);
        antes != (x, y)
    });
    if movido {
        pintar(w);
    }
    if suelto {
        KillTimer(w, ARRASTRE);
        if a.movido {
            guardar();
            colocar();
        }
    }
}

/// El valor más cercano a `v` de la lista, si está a menos de `alcance`.
fn iman(v: i32, lista: impl Iterator<Item = i32>, alcance: i32) -> i32 {
    lista.filter(|o| (o - v).abs() <= alcance).min_by_key(|o| (o - v).abs()).unwrap_or(v)
}

fn pulsar(w: HWND, (x, y): (i32, i32)) {
    let Some(cual) = con(|e| e.vivos.iter().find(|v| v.ventana == w).map(|v| v.cual)) else { return };
    let e = sistema::escala();
    let (x, y) = (x as f32 / e - MARGEN, y as f32 / e - MARGEN);
    match cual {
        Widget::Notas => abrir_texto("notas.txt"),
        Widget::Recordatorios => {
            let texto = leer("recordatorios.txt");
            match dibujo::recordatorio_en(x, y).filter(|&n| n < datos::recordatorios(&texto).len()) {
                Some(n) => {
                    let _ = fs::write(fichero("recordatorios.txt"), datos::alternar(&texto, n));
                }
                None => abrir_texto("recordatorios.txt"),
            }
        }
        Widget::Fotos => siguiente_foto(),
        Widget::Tiempo if con(|e| e.informe.sin_ciudad) => abrir_panel(),
        _ => return,
    }
    informar(true);
    repintar();
}

fn abrir_texto(nombre: &str) {
    let f = fichero(nombre);
    if !f.exists() {
        // Con la marca UTF-8, el Bloc de notas conserva las tildes.
        let _ = fs::write(&f, "\u{feff}");
    }
    sistema::editar(&f);
}

// ---- Panel ----

fn escala_panel() -> f32 {
    let z = sistema::zona_libre();
    let cabe = ((z.right - z.left) as f32 / (PANEL.0 + 20.0)).min((z.bottom - z.top) as f32 / (PANEL.1 + 20.0));
    sistema::escala().min(cabe)
}

pub fn abrir_panel() {
    unsafe {
        if let Some(p) = con(|e| e.panel) {
            SetForegroundWindow(p);
            return;
        }
        let (e, z) = (escala_panel(), sistema::zona_libre());
        let (w, h) = ((PANEL.0 * e).round() as i32, (PANEL.1 * e).round() as i32);
        let p = crear(CLASE_PANEL, WS_EX_APPWINDOW);
        con(|e| e.panel = Some(p));
        let radio = (32.0 * 1.5 * e) as i32;
        SetWindowRgn(p, CreateRoundRectRgn(0, 0, w + 1, h + 1, radio, radio), 0);
        let (x, y) = ((z.left + z.right - w) / 2, (z.top + z.bottom - h) / 2);
        SetWindowPos(p, HWND_TOP, x, y, w, h, SWP_SHOWWINDOW);
        SetForegroundWindow(p);
        SetFocus(p);
        pintar_panel();
    }
}

fn cerrar_panel() {
    if let Some(p) = con(|e| e.panel.take()) {
        dejar_de_escribir();
        unsafe { DestroyWindow(p) };
    }
}

pub fn pintar_panel() {
    let Some(p) = con(|e| e.panel) else { return };
    let mut r = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(p, &mut r) };
    let z = Zona { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    let f = sistema::detras(p, &z).unwrap_or_else(|| fondo::recorte(&z));
    let escala = (r.right - r.left) as f32 / PANEL.0;
    let l = con(|e| dibujo::panel(&e.opciones, e.escribiendo, e.encima, &f, escala, &sistema::Gdi));
    // Las esquinas suavizadas se funden con lo que hay detrás.
    let px: Vec<u32> = l.bgra().iter().zip(&f.px).map(|(&p, &d)| fundir(p, d)).collect();
    if (l.w, l.h) == (f.w as i32, f.h as i32) {
        sistema::volcar(p, l.w, l.h, &px);
    }
}

fn fundir(p: u32, detras: u32) -> u32 {
    let falta = 255 - (p >> 24);
    let canal = |s: u32| ((p >> s & 255) + (detras >> s & 255) * falta / 255).min(255) << s;
    0xFF00_0000 | canal(16) | canal(8) | canal(0)
}

fn dejar_de_escribir() {
    if con(|e| std::mem::take(&mut e.escribiendo)) {
        con(|e| (e.pedido, e.informe.prevision) = (None, None));
        guardar();
        informar(false);
        repintar();
    }
}

pub unsafe extern "system" fn al_panel(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let sobre = || {
        let ((x, y), e) = (punto(lp), escala_panel());
        dibujo::accion_en(x as f32 / e, y as f32 / e)
    };
    match m {
        WM_PAINT => {
            ValidateRect(w, ptr::null());
            pintar_panel();
        }
        WM_ERASEBKGND => return 1,
        WM_MOVE => pintar_panel(),
        WM_CLOSE => cerrar_panel(),
        WM_LBUTTONDOWN if sobre().is_none() => {
            dejar_de_escribir();
            // Windows la mueve como si se tirase de una barra de título.
            SendMessageW(w, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
        }
        WM_LBUTTONUP => {
            if let Some(a) = sobre() {
                hacer(a);
            }
        }
        WM_MOUSEMOVE => {
            let t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: w,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut { t });
            resaltar(sobre());
        }
        WM_MOUSELEAVE => resaltar(None),
        WM_CHAR => teclear(char::from_u32(wp as u32).unwrap_or_default()),
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

fn resaltar(a: Option<Accion>) {
    if con(|e| std::mem::replace(&mut e.encima, a) != a) {
        pintar_panel();
    }
}

fn hacer(a: Accion) {
    if a != Accion::Ciudad {
        dejar_de_escribir();
    }
    con(|e| {
        let o = &mut e.opciones;
        match a {
            Accion::Widgets => o.widgets = !o.widgets,
            Accion::Marcos => o.marcos = !o.marcos,
            Accion::Alternar(w) => {
                let p = o.puesto_mut(w);
                p.visible = !p.visible;
                // Al elegir uno con todos ocultos, se entiende que se quieren ver.
                o.widgets |= o.puesto(w).visible;
            }
            Accion::Ordenar => Widget::TODOS.iter().for_each(|&w| o.puesto_mut(w).sitio = None),
            Accion::Ciudad => e.escribiendo = true,
            Accion::Cerrar => {}
        }
    });
    if a == Accion::Cerrar {
        return cerrar_panel();
    }
    guardar();
    ajustar(true);
    if a == Accion::Marcos {
        crate::marcos::repasar(quiere_marcos());
    }
    pintar_panel();
}

fn teclear(c: char) {
    match c {
        '\u{1b}' => return cerrar_panel(),
        '\r' => dejar_de_escribir(),
        _ => con(|e| {
            if !e.escribiendo {
                return;
            }
            if c == '\u{8}' {
                e.opciones.ciudad.pop();
            } else if !c.is_control() && e.opciones.ciudad.chars().count() < 40 {
                e.opciones.ciudad.push(c);
            }
        }),
    }
    pintar_panel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_iman_solo_tira_de_cerca() {
        assert_eq!(iman(100, [80, 108, 95].into_iter(), 14), 95);
        assert_eq!(iman(100, [300].into_iter(), 14), 100);
    }

    #[test]
    fn fundir_respeta_lo_opaco_y_lo_vacio() {
        assert_eq!(fundir(0xFF11_2233, 0x00FF_FFFF), 0xFF11_2233);
        assert_eq!(fundir(0, 0x0044_5566), 0xFF44_5566);
    }
}
