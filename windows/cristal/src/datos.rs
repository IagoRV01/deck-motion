//! Lo que enseñan los widgets. No depende de Windows.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Momento {
    pub año: i32,
    pub mes: u32,
    pub dia: u32,
    pub hora: u32,
    pub minuto: u32,
    pub segundo: u32,
}

pub const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Días desde el 1 de enero de 1970.
fn dias(año: i32, mes: u32, dia: u32) -> i64 {
    let y = (año - (mes <= 2) as i32) as i64;
    let siglo4 = y.div_euclid(400);
    let resto = y.rem_euclid(400);
    let del_año = (153 * ((mes as i64 + 9) % 12) + 2) / 5 + dia as i64 - 1;
    siglo4 * 146_097 + resto * 365 + resto / 4 - resto / 100 + del_año - 719_468
}

impl Momento {
    /// Columna del día 1 (0 es lunes) y número de días del mes.
    pub fn mes_en_curso(&self) -> (u32, u32) {
        let primero = dias(self.año, self.mes, 1);
        let siguiente = if self.mes == 12 { dias(self.año + 1, 1, 1) } else { dias(self.año, self.mes + 1, 1) };
        ((primero + 3).rem_euclid(7) as u32, (siguiente - primero) as u32)
    }

    pub fn minutos(&self) -> i64 {
        dias(self.año, self.mes, self.dia) * 1440 + (self.hora * 60 + self.minuto) as i64
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Prevision {
    pub ciudad: String,
    pub grados: f32,
    pub max: f32,
    pub min: f32,
    pub codigo: u32,
    pub dia: bool,
    /// Hora, grados y código de las próximas horas.
    pub horas: Vec<(u32, f32, u32)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cielo {
    Despejado,
    Nubes,
    Cubierto,
    Niebla,
    Lluvia,
    Nieve,
    Tormenta,
}

/// Códigos de la OMM que usa Open-Meteo.
pub fn cielo(codigo: u32) -> Cielo {
    match codigo {
        0 | 1 => Cielo::Despejado,
        2 => Cielo::Nubes,
        45 | 48 => Cielo::Niebla,
        51..=67 | 80..=82 => Cielo::Lluvia,
        71..=77 | 85 | 86 => Cielo::Nieve,
        95..=99 => Cielo::Tormenta,
        _ => Cielo::Cubierto,
    }
}

impl Cielo {
    pub fn nombre(self) -> &'static str {
        match self {
            Cielo::Despejado => "Despejado",
            Cielo::Nubes => "Algunas nubes",
            Cielo::Cubierto => "Nublado",
            Cielo::Niebla => "Niebla",
            Cielo::Lluvia => "Lluvia",
            Cielo::Nieve => "Nieve",
            Cielo::Tormenta => "Tormenta",
        }
    }
}

/// Lo que sigue a `clave` dentro del objeto o la lista que abre `seccion`.
fn valor<'a>(json: &'a str, seccion: &str, clave: &str) -> Option<&'a str> {
    let s = &json[json.find(seccion)? + seccion.len()..];
    let clave = format!("\"{clave}\":");
    Some(&s[s.find(&clave)? + clave.len()..])
}

fn numero(s: &str) -> Option<f32> {
    s[..s.find([',', '}', ']']).unwrap_or(s.len())].trim().parse().ok()
}

fn lista(s: &str) -> Option<Vec<f32>> {
    let s = s.strip_prefix('[')?;
    s[..s.find(']')?].split(',').map(|v| v.trim().parse().ok()).collect()
}

/// Nombre, latitud y longitud de la primera ciudad que devuelve el buscador.
pub fn leer_ciudad(json: &str) -> Option<(String, f32, f32)> {
    let nombre = valor(json, "\"results\":[", "name")?.strip_prefix('"')?;
    let nombre = nombre[..nombre.find('"')?].to_string();
    Some((
        nombre,
        numero(valor(json, "\"results\":[", "latitude")?)?,
        numero(valor(json, "\"results\":[", "longitude")?)?,
    ))
}

pub fn leer_prevision(json: &str, ciudad: &str) -> Option<Prevision> {
    let actual = |c| valor(json, "\"current\":{", c);
    let ahora: usize = actual("time")?.get(12..14)?.parse().ok()?;
    let grados = lista(valor(json, "\"hourly\":{", "temperature_2m")?)?;
    let codigos = lista(valor(json, "\"hourly\":{", "weather_code")?)?;
    Some(Prevision {
        ciudad: ciudad.into(),
        grados: numero(actual("temperature_2m")?)?,
        codigo: numero(actual("weather_code")?)? as u32,
        dia: numero(actual("is_day")?)? != 0.0,
        max: *lista(valor(json, "\"daily\":{", "temperature_2m_max")?)?.first()?,
        min: *lista(valor(json, "\"daily\":{", "temperature_2m_min")?)?.first()?,
        horas: (ahora + 1..ahora + 6)
            .filter_map(|h| Some((h as u32 % 24, *grados.get(h)?, *codigos.get(h)? as u32)))
            .collect(),
    })
}

/// Un recordatorio por línea; las que empiezan por «x » están hechas.
pub fn recordatorios(texto: &str) -> Vec<(bool, &str)> {
    texto
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| l.strip_prefix("x ").map_or((false, l), |r| (true, r)))
        .collect()
}

/// El texto con el recordatorio `n` cambiado de pendiente a hecho, o al revés.
pub fn alternar(texto: &str, n: usize) -> String {
    let mut s = String::new();
    for (i, (hecho, t)) in recordatorios(texto).into_iter().enumerate() {
        s += if hecho != (i == n) { "x " } else { "" };
        s += t;
        s += "\r\n";
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_mes_empieza_el_dia_que_toca() {
        let mes = |año, mes| Momento { año, mes, dia: 1, ..Default::default() }.mes_en_curso();
        assert_eq!(mes(2026, 12), (1, 31)); // martes
        assert_eq!(mes(2024, 2), (3, 29)); // jueves y bisiesto
        assert_eq!(mes(2027, 2), (0, 28)); // lunes
    }

    #[test]
    fn entiende_a_open_meteo() {
        let ciudad =
            r#"{"results":[{"id":3119841,"name":"A Coruña","latitude":43.37135,"longitude":-8.396,"elevation":21.0}]}"#;
        assert_eq!(leer_ciudad(ciudad), Some(("A Coruña".into(), 43.37135, -8.396)));
        assert_eq!(leer_ciudad(r#"{"generationtime_ms":0.5}"#), None);

        let h: Vec<String> = (0..48).map(|h| h.to_string()).collect();
        let json = format!(
            r#"{{"latitude":43.3,"current_units":{{"time":"iso8601","temperature_2m":"C"}},"current":{{"time":"2026-12-26T22:15","interval":900,"temperature_2m":11.4,"weather_code":61,"is_day":0}},"hourly_units":{{"temperature_2m":"C"}},"hourly":{{"time":["a","b"],"temperature_2m":[{0}],"weather_code":[{0}]}},"daily_units":{{}},"daily":{{"time":["x"],"temperature_2m_max":[14.2,13.0],"temperature_2m_min":[-1.5,8.0]}}}}"#,
            h.join(",")
        );
        let p = leer_prevision(&json, "A Coruña").unwrap();
        assert_eq!((p.grados, p.max, p.min, p.codigo, p.dia), (11.4, 14.2, -1.5, 61, false));
        assert_eq!(p.horas.iter().map(|h| h.0).collect::<Vec<_>>(), [23, 0, 1, 2, 3]);
        assert_eq!(cielo(p.codigo), Cielo::Lluvia);
        assert_eq!(leer_prevision("{}", ""), None);
    }

    #[test]
    fn los_recordatorios_se_marcan_y_desmarcan() {
        let t = "comprar pan\n\nx llamar\n";
        assert_eq!(recordatorios(t), [(false, "comprar pan"), (true, "llamar")]);
        assert_eq!(alternar(t, 0), "x comprar pan\r\nx llamar\r\n");
        assert_eq!(alternar(t, 1), "comprar pan\r\nllamar\r\n");
    }
}
