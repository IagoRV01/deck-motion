//! Lee modo.ini: líneas «clave=valor». Lo genera Crear-ISO.ps1 desde personalizar.psd1.

use std::{fs, path::Path};

#[derive(Debug, PartialEq)]
pub struct Config {
    /// Cargar el escritorio detrás del juego. Gasta más, pero hace falta para Game Pass.
    pub escritorio_detras: bool,
    /// Segundos que se espera a Steam antes de ir al escritorio.
    pub espera: u32,
    /// Texto que identifica la ventana de Big Picture.
    pub titulo: String,
    /// Poner los marcos de cristal al cargar el escritorio.
    pub marcos: bool,
    /// Programas que se abren junto al modo juego.
    pub arrancar: Vec<String>,
    /// Programas que se instalan en el primer inicio de cada cuenta.
    pub instalar: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            escritorio_detras: false,
            espera: 90,
            titulo: "Big Picture".into(),
            marcos: false,
            arrancar: vec![],
            instalar: vec![],
        }
    }
}

impl Config {
    pub fn leer(ruta: &Path) -> Self {
        Self::interpretar(&fs::read_to_string(ruta).unwrap_or_default())
    }

    /// Lo que falte o esté mal escrito se queda con su valor por defecto.
    fn interpretar(texto: &str) -> Self {
        let mut c = Config::default();
        for linea in texto.trim_start_matches('\u{feff}').lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue };
            let valor = valor.trim();
            if valor.is_empty() {
                continue;
            }
            match clave.trim() {
                "escritorio_detras" => c.escritorio_detras = valor.eq_ignore_ascii_case("true"),
                "espera" => c.espera = valor.parse().unwrap_or(c.espera),
                "titulo" => c.titulo = valor.into(),
                "marcos" => c.marcos = valor.eq_ignore_ascii_case("true"),
                "arrancar" => c.arrancar.push(valor.into()),
                "instalar" => c.instalar.push(valor.into()),
                _ => {}
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vacio_usa_los_valores_por_defecto() {
        assert_eq!(Config::interpretar(""), Config::default());
    }

    #[test]
    fn lee_todo_y_conserva_el_orden() {
        let c = Config::interpretar(
            "\u{feff}escritorio_detras=True\r\nespera=20\r\ntitulo=Grande\r\nmarcos=True\r\narrancar=a.exe\r\narrancar=b.exe -x=1\r\ninstalar=d.exe -s\r\n",
        );
        assert!(c.escritorio_detras && c.marcos);
        assert_eq!((c.espera, c.titulo.as_str()), (20, "Grande"));
        assert_eq!(c.arrancar, ["a.exe", "b.exe -x=1"]);
        assert_eq!(c.instalar, ["d.exe -s"]);
    }

    #[test]
    fn ignora_lo_que_no_entiende() {
        let c = Config::interpretar("espera=mucho\ntitulo=\nbasura\notra=1");
        assert_eq!(c, Config::default());
    }
}
