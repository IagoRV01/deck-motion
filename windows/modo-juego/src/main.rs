//! Modo juego de la Deck en Windows.
//!
//! Sin argumentos hace de shell: abre Steam a pantalla completa en lugar del escritorio y
//! se queda esperando, casi sin gastar memoria, hasta que se sale de Big Picture. Entonces
//! carga el escritorio. Si Steam falla o no aparece, el escritorio sale igualmente.
#![windows_subsystem = "windows"]

mod config;
mod win;

use config::Config;
use std::{env, path::PathBuf, process::Command, thread::sleep, time::Duration};

const SEGUNDO: Duration = Duration::from_secs(1);
/// Big Picture puede desaparecer un momento al recargarse; solo cuenta si dura.
const AUSENCIAS: u32 = 3;

fn main() {
    let cfg = Config::leer(&carpeta().join("modo.ini"));
    match env::args().nth(1).as_deref() {
        None => al_iniciar(&cfg),
        Some("juego") => desde_escritorio(&cfg),
        Some("escritorio") => abrir_escritorio(&cfg),
        Some("arranque") => cambiar_arranque(),
        Some("bienvenida") => bienvenida(&cfg),
        Some(otro) => {
            win::mensaje(&format!("No conozco la orden «{otro}»."), false);
        }
    }
}

fn carpeta() -> PathBuf {
    let exe = env::current_exe().unwrap_or_default();
    exe.parent().map(PathBuf::from).unwrap_or_default()
}

fn steam() -> Option<PathBuf> {
    let registrado = win::leer_registro(r"Software\Valve\Steam", "SteamExe").map(PathBuf::from);
    let habitual = env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join(r"Steam\steam.exe"));
    registrado.into_iter().chain(habitual).find(|p| p.is_file())
}

fn al_iniciar(cfg: &Config) {
    let abierto = steam().is_some_and(|s| Command::new(s).arg("-gamepadui").spawn().is_ok());
    if !abierto {
        return abrir_escritorio(cfg);
    }
    for programa in &cfg.arrancar {
        win::abrir(programa);
    }
    jugar(cfg);
}

fn desde_escritorio(cfg: &Config) {
    let Some(steam) = steam() else {
        win::mensaje("No encuentro Steam. Instálalo y vuelve a probar.", false);
        return;
    };
    let _ = Command::new(steam).arg("steam://open/bigpicture").spawn();
    if win::unica_instancia() {
        jugar(cfg);
    }
}

/// Espera a que aparezca Big Picture, descarga el escritorio y vigila hasta que se cierre.
fn jugar(cfg: &Config) {
    let aparece = (0..cfg.espera).any(|_| {
        sleep(SEGUNDO);
        win::hay_ventana(&cfg.titulo)
    });
    if !aparece {
        return abrir_escritorio(cfg);
    }
    if cfg.escritorio_detras {
        abrir_escritorio(cfg);
        return win::enfocar(&cfg.titulo);
    }
    win::cerrar_escritorio();
    win::soltar_memoria();
    let mut ausencias = 0;
    while ausencias < AUSENCIAS {
        sleep(SEGUNDO);
        ausencias = if win::hay_ventana(&cfg.titulo) || en_partida() { 0 } else { ausencias + 1 };
    }
    abrir_escritorio(cfg);
}

/// Steam puede ocultar Big Picture durante la partida. Se comprueba que Steam siga vivo
/// porque, si se cierra de golpe, deja el juego apuntado como abierto.
fn en_partida() -> bool {
    win::leer_numero(r"Software\Valve\Steam", "RunningAppID").is_some_and(|id| id != 0)
        && win::leer_numero(r"Software\Valve\Steam\ActiveProcess", "pid").is_some_and(win::proceso_vivo)
}

fn abrir_escritorio(cfg: &Config) {
    if win::hay_escritorio() {
        return;
    }
    // Explorer solo hace de escritorio si es el shell configurado, así que se quita el
    // nuestro un momento. Si algo se corta en medio, el próximo arranque va al escritorio.
    let shell = win::leer_shell();
    win::escribir_shell(None);
    let windows = env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_default();
    let _ = Command::new(windows.join("explorer.exe")).spawn();
    for _ in 0..40 {
        sleep(SEGUNDO / 2);
        if win::hay_escritorio() {
            win::escribir_shell(shell.as_deref());
            // Explorer solo abre los programas de inicio la primera vez en cada sesión.
            if cfg.marcos {
                let _ = Command::new(carpeta().join("deck-cristal.exe")).spawn();
            }
            return;
        }
    }
}

fn poner_modo_juego(activo: bool) {
    let exe = env::current_exe().unwrap_or_default();
    let shell = format!("\"{}\"", exe.display());
    win::escribir_shell(activo.then_some(shell.as_str()));
}

fn cambiar_arranque() {
    let activar = win::leer_shell().is_none();
    if activar && steam().is_none() {
        win::mensaje("No encuentro Steam. Instálalo antes de activar el modo juego.", false);
        return;
    }
    poner_modo_juego(activar);
    let modo = if activar { "en modo juego" } else { "en el escritorio" };
    win::mensaje(&format!("A partir de ahora la Deck arrancará {modo}."), false);
}

/// Primer inicio de cada cuenta.
fn bienvenida(cfg: &Config) {
    if win::pantalla_en_vertical() {
        let derecho = [1, 3].iter().any(|&giro| win::girar(giro) && win::mensaje("¿Se ve derecho?", true));
        if !derecho {
            win::girar(0);
        }
    }
    for programa in &cfg.instalar {
        win::abrir(programa);
    }
    if steam().is_none() {
        win::mensaje("Falta Steam. Instálalo desde store.steampowered.com para usar el modo juego.", false);
        return;
    }
    let activar = win::mensaje(
        "¿Quieres que la Deck arranque directamente en modo juego?\n\n\
         Podrás cambiarlo cuando quieras con «Cambiar arranque», en el escritorio.",
        true,
    );
    poner_modo_juego(activar);
}
