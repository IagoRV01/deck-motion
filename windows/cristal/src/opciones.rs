//! Qué widgets se ven, dónde están y si las ventanas llevan marco. Se guarda en un fichero
//! de líneas «clave=valor» que se puede editar a mano.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Widget {
    Tiempo,
    Reloj,
    Calendario,
    Bateria,
    Notas,
    Mundial,
    Recordatorios,
    Fotos,
}

pub const PEQUEÑO: f32 = 156.0;
pub const HUECO: f32 = 14.0;
pub const MEDIANO: f32 = PEQUEÑO * 2.0 + HUECO;

impl Widget {
    /// En el orden en que se colocan solos.
    pub const TODOS: [Widget; 8] = [
        Widget::Tiempo,
        Widget::Reloj,
        Widget::Calendario,
        Widget::Bateria,
        Widget::Notas,
        Widget::Mundial,
        Widget::Recordatorios,
        Widget::Fotos,
    ];

    pub fn clave(self) -> &'static str {
        match self {
            Widget::Tiempo => "tiempo",
            Widget::Reloj => "reloj",
            Widget::Calendario => "calendario",
            Widget::Bateria => "bateria",
            Widget::Notas => "notas",
            Widget::Mundial => "mundial",
            Widget::Recordatorios => "recordatorios",
            Widget::Fotos => "fotos",
        }
    }

    /// Nombre y descripción que se ven en el panel.
    pub fn nombre(self) -> (&'static str, &'static str) {
        match self {
            Widget::Tiempo => ("Tiempo", "Previsión de tu ciudad"),
            Widget::Reloj => ("Reloj", "Con segundero"),
            Widget::Calendario => ("Calendario", "El mes de un vistazo"),
            Widget::Bateria => ("Batería", "Carga de la Deck"),
            Widget::Notas => ("Notas", "Pulsa para escribir"),
            Widget::Mundial => ("Reloj mundial", "Cuatro ciudades"),
            Widget::Recordatorios => ("Recordatorios", "Pulsa para completar"),
            Widget::Fotos => ("Fotos", "Tu carpeta Imágenes"),
        }
    }

    pub fn ancho(self) -> f32 {
        match self {
            Widget::Tiempo | Widget::Mundial | Widget::Fotos => MEDIANO,
            _ => PEQUEÑO,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Puesto {
    pub visible: bool,
    /// Sitio elegido arrastrando, en píxeles. Sin él se coloca solo.
    pub sitio: Option<(i32, i32)>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Opciones {
    pub widgets: bool,
    pub marcos: bool,
    pub ciudad: String,
    puestos: [Puesto; 8],
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones { widgets: true, marcos: true, ciudad: String::new(), puestos: Default::default() }
    }
}

impl Opciones {
    pub fn puesto(&self, w: Widget) -> &Puesto {
        &self.puestos[w as usize]
    }

    pub fn puesto_mut(&mut self, w: Widget) -> &mut Puesto {
        &mut self.puestos[w as usize]
    }

    /// Aplica un fichero encima de lo que haya. Lo que no se entienda se ignora.
    pub fn leer(mut self, texto: &str) -> Self {
        for linea in texto.trim_start_matches('\u{feff}').lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue };
            let (clave, valor) = (clave.trim(), valor.trim());
            let si = |v: &str| v == "1" || v.eq_ignore_ascii_case("true");
            match clave {
                "widgets" => self.widgets = si(valor),
                "marcos" => self.marcos = si(valor),
                "ciudad" => self.ciudad = valor.into(),
                _ => {
                    if let Some(w) = Widget::TODOS.into_iter().find(|w| w.clave() == clave) {
                        let mut partes = valor.split(',').map(str::trim);
                        let visible = partes.next().is_some_and(si);
                        let mut numero = || partes.next()?.parse().ok();
                        let sitio = numero().zip(numero());
                        *self.puesto_mut(w) = Puesto { visible, sitio };
                    }
                }
            }
        }
        self
    }

    pub fn escribir(&self) -> String {
        let mut s =
            format!("widgets={}\r\nmarcos={}\r\nciudad={}\r\n", self.widgets as u8, self.marcos as u8, self.ciudad);
        for w in Widget::TODOS {
            let p = self.puesto(w);
            s += &format!("{}={}", w.clave(), p.visible as u8);
            if let Some((x, y)) = p.sitio {
                s += &format!(",{x},{y}");
            }
            s += "\r\n";
        }
        s
    }
}

/// Coloca los widgets sin sitio propio en columnas dobles desde la derecha. Todo en unidades
/// lógicas; `alto` es lo que queda libre sobre la barra de tareas.
pub fn repartir(cuales: &[Widget], ancho: f32, alto: f32) -> Vec<(f32, f32)> {
    let mut x = ancho - HUECO - MEDIANO;
    let (mut y, mut media) = (HUECO, false);
    let paso = PEQUEÑO + HUECO;
    let mut sitios = vec![];
    for w in cuales {
        let grande = w.ancho() > PEQUEÑO;
        if grande && media {
            (y, media) = (y + paso, false);
        }
        if y + PEQUEÑO > alto && y > HUECO {
            (x, y) = (x - MEDIANO - HUECO, HUECO);
        }
        sitios.push((if media { x + paso } else { x }, y));
        media = !grande && !media;
        if !media {
            y += paso;
        }
    }
    sitios
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let mut o = Opciones { ciudad: "A Coruña".into(), marcos: false, ..Default::default() };
        *o.puesto_mut(Widget::Fotos) = Puesto { visible: true, sitio: Some((-40, 90)) };
        assert_eq!(Opciones::default().leer(&o.escribir()), o);
    }

    #[test]
    fn el_fichero_del_usuario_manda_sobre_el_de_fabrica() {
        let o =
            Opciones::default().leer("\u{feff}reloj=1\r\ntiempo=1\r\nciudad=Lugo").leer("reloj=0\nbasura\nbateria=1,x");
        assert!(!o.puesto(Widget::Reloj).visible && o.puesto(Widget::Tiempo).visible);
        assert_eq!(o.puesto(Widget::Bateria), &Puesto { visible: true, sitio: None });
        assert_eq!(o.ciudad, "Lugo");
    }

    #[test]
    fn se_reparten_sin_pisarse_ni_salirse() {
        for (ancho, alto) in [(1280.0, 760.0), (853.0, 490.0)] {
            let s = repartir(&Widget::TODOS, ancho, alto);
            for (i, a) in s.iter().enumerate() {
                assert!(a.1 + PEQUEÑO <= alto, "{a:?}");
                for (j, b) in s.iter().enumerate().skip(i + 1) {
                    let libre = a.0 + Widget::TODOS[i].ancho() <= b.0
                        || b.0 + Widget::TODOS[j].ancho() <= a.0
                        || a.1 + PEQUEÑO <= b.1
                        || b.1 + PEQUEÑO <= a.1;
                    assert!(libre, "{i} y {j}");
                }
            }
        }
    }
}
