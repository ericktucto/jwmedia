//! Estado de la presentación. No depende de GTK ni de GStreamer.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const IMAGENES: &[&str] = &["jpg", "jpeg", "png", "webp"];
const VIDEOS: &[&str] = &["mp4", "m4v", "mkv", "webm"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Imagen,
    Video,
}

impl Tipo {
    pub fn de(ruta: &Path) -> Option<Self> {
        let extension = ruta.extension()?.to_str()?.to_lowercase();
        if IMAGENES.contains(&extension.as_str()) {
            Some(Self::Imagen)
        } else if VIDEOS.contains(&extension.as_str()) {
            Some(Self::Video)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Medio {
    pub ruta: PathBuf,
    pub tipo: Tipo,
}

impl Medio {
    /// `None` si el archivo no es una imagen ni un video admitido.
    pub fn nuevo(ruta: PathBuf) -> Option<Self> {
        let tipo = Tipo::de(&ruta)?;
        Some(Self { ruta, tipo })
    }

    pub fn nombre(&self) -> String {
        self.ruta
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

/// Lo seleccionado y lo que está al aire son independientes.
#[derive(Debug, Default)]
pub struct Estado {
    seleccionado: Option<Medio>,
    al_aire: Option<Medio>,
}

impl Estado {
    pub fn seleccionado(&self) -> Option<&Medio> {
        self.seleccionado.as_ref()
    }

    pub fn al_aire(&self) -> Option<&Medio> {
        self.al_aire.as_ref()
    }

    /// Devuelve `false` si ya estaba seleccionado.
    pub fn seleccionar(&mut self, medio: Medio) -> bool {
        if self.seleccionado.as_ref() == Some(&medio) {
            return false;
        }
        self.seleccionado = Some(medio);
        true
    }

    pub fn puede_mostrar(&self) -> bool {
        self.seleccionado.is_some() && !self.controla_al_aire()
    }

    /// Pone al aire lo seleccionado. Devuelve `false` si no hay nada que cambiar.
    pub fn mostrar(&mut self) -> bool {
        if !self.puede_mostrar() {
            return false;
        }
        self.al_aire = self.seleccionado.clone();
        true
    }

    pub fn parar(&mut self) {
        self.al_aire = None;
    }

    /// Los controles actúan sobre el Reproductor solo si lo seleccionado está al aire.
    pub fn controla_al_aire(&self) -> bool {
        self.al_aire.is_some() && self.seleccionado == self.al_aire
    }
}

const ZOOM_MAXIMO: f64 = 8.0;

/// Parte de una imagen que se ve. Es relativo a la imagen, así que sirve igual
/// para ventanas de distinto tamaño.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Encuadre {
    /// 1 es la imagen entera, ajustada a la ventana.
    zoom: f64,
    /// Punto de la imagen que queda en el centro, de 0 a 1 en cada eje.
    centro: (f64, f64),
}

/// Acción del ratón sobre una imagen. Las medidas van en píxeles de la ventana.
#[derive(Clone, Copy, Debug)]
pub enum Gesto {
    /// Zoom que deja quieto el `punto` que está bajo el cursor.
    Acercar {
        factor: f64,
        punto: (f64, f64),
        area: (f64, f64),
    },
    Mover {
        dx: f64,
        dy: f64,
        area: (f64, f64),
    },
    Restablecer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangulo {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

impl Default for Encuadre {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            centro: (0.5, 0.5),
        }
    }
}

impl Encuadre {
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// Lo mismo dentro de los límites, por si se leyó de un archivo editado a mano.
    pub fn corregido(self) -> Self {
        let (x, y) = self.centro;
        if ![self.zoom, x, y].iter().all(|n| n.is_finite()) {
            return Self::default();
        }
        Self {
            zoom: self.zoom.clamp(1.0, ZOOM_MAXIMO),
            centro: (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)),
        }
    }

    /// Dónde dibujar la imagen dentro del área, sin deformarla. En el eje en que
    /// sobra espacio queda centrada; en el otro nunca deja un hueco.
    pub fn rectangulo(&self, area: (f64, f64), imagen: (f64, f64)) -> Rectangulo {
        let escala = (area.0 / imagen.0).min(area.1 / imagen.1) * self.zoom;
        let (ancho, alto) = (imagen.0 * escala, imagen.1 * escala);
        let ubicar = |area: f64, largo: f64, centro: f64| {
            if largo <= area {
                (area - largo) / 2.0
            } else {
                (area / 2.0 - centro * largo).clamp(area - largo, 0.0)
            }
        };
        Rectangulo {
            x: ubicar(area.0, ancho, self.centro.0),
            y: ubicar(area.1, alto, self.centro.1),
            ancho,
            alto,
        }
    }

    pub fn aplicar(self, gesto: Gesto, imagen: (f64, f64)) -> Self {
        match gesto {
            Gesto::Restablecer => Self::default(),
            Gesto::Mover { dx, dy, area } => {
                let r = self.rectangulo(area, imagen);
                self.ubicado_en(r.x + dx, r.y + dy, area, imagen)
            }
            Gesto::Acercar {
                factor,
                punto,
                area,
            } => {
                let antes = self.rectangulo(area, imagen);
                let nuevo = Self {
                    zoom: (self.zoom * factor).clamp(1.0, ZOOM_MAXIMO),
                    ..self
                };
                let crecio = nuevo.zoom / self.zoom;
                nuevo.ubicado_en(
                    punto.0 - (punto.0 - antes.x) * crecio,
                    punto.1 - (punto.1 - antes.y) * crecio,
                    area,
                    imagen,
                )
            }
        }
    }

    /// Mueve la esquina de la imagen a `x`, `y`, o a lo más cerca que se permite.
    fn ubicado_en(mut self, x: f64, y: f64, area: (f64, f64), imagen: (f64, f64)) -> Self {
        let r = self.rectangulo(area, imagen);
        self.centro = ((area.0 / 2.0 - x) / r.ancho, (area.1 / 2.0 - y) / r.alto);
        // Se guarda ya corregido: si no, habría que deshacer el exceso al volver.
        let r = self.rectangulo(area, imagen);
        self.centro = (
            (area.0 / 2.0 - r.x) / r.ancho,
            (area.1 / 2.0 - r.y) / r.alto,
        );
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (f64, f64) = (1600.0, 900.0);

    fn acercar(factor: f64, punto: (f64, f64)) -> Gesto {
        Gesto::Acercar {
            factor,
            punto,
            area: AREA,
        }
    }

    fn casi(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn sin_zoom_la_imagen_se_ve_entera_y_centrada() {
        let alta = Encuadre::default().rectangulo(AREA, (300.0, 900.0));
        assert_eq!(
            (alta.x, alta.y, alta.ancho, alta.alto),
            (650.0, 0.0, 300.0, 900.0)
        );
        let ancha = Encuadre::default().rectangulo(AREA, (3200.0, 900.0));
        assert_eq!(
            (ancha.x, ancha.y, ancha.ancho, ancha.alto),
            (0.0, 225.0, 1600.0, 450.0)
        );
    }

    #[test]
    fn el_zoom_deja_quieto_el_punto_bajo_el_cursor() {
        let imagen = (3200.0, 1800.0);
        let punto = (400.0, 700.0);
        let mut encuadre = Encuadre::default();
        let antes = encuadre.rectangulo(AREA, imagen);
        for _ in 0..5 {
            encuadre = encuadre.aplicar(acercar(1.2, punto), imagen);
        }
        let r = encuadre.rectangulo(AREA, imagen);
        assert!(casi(
            (punto.0 - r.x) / r.ancho,
            (punto.0 - antes.x) / antes.ancho
        ));
        assert!(casi(
            (punto.1 - r.y) / r.alto,
            (punto.1 - antes.y) / antes.alto
        ));
    }

    #[test]
    fn el_zoom_tiene_limites_y_al_alejar_vuelve_al_inicio() {
        let imagen = (1600.0, 900.0);
        let cerca = Encuadre::default().aplicar(acercar(100.0, (10.0, 10.0)), imagen);
        assert_eq!(cerca.zoom(), ZOOM_MAXIMO);
        let lejos = cerca.aplicar(acercar(0.001, (10.0, 10.0)), imagen);
        assert_eq!(lejos, Encuadre::default());
        assert_eq!(
            cerca.aplicar(Gesto::Restablecer, imagen),
            Encuadre::default()
        );
    }

    #[test]
    fn no_se_puede_arrastrar_la_imagen_fuera_de_la_vista() {
        let imagen = (1600.0, 900.0);
        let mover = |dx| Gesto::Mover {
            dx,
            dy: 0.0,
            area: AREA,
        };
        let cerca = Encuadre::default().aplicar(acercar(2.0, (800.0, 450.0)), imagen);
        let borde = cerca.aplicar(mover(99999.0), imagen);
        assert_eq!(borde.rectangulo(AREA, imagen).x, 0.0);
        // El exceso no se acumula: al volver, la imagen responde de inmediato.
        let vuelta = borde.aplicar(mover(-100.0), imagen);
        assert!(casi(vuelta.rectangulo(AREA, imagen).x, -100.0));
    }

    #[test]
    fn el_encuadre_es_el_mismo_en_ventanas_de_distinto_tamano() {
        let imagen = (4000.0, 3000.0);
        let e = Encuadre::default().aplicar(acercar(3.0, (300.0, 200.0)), imagen);
        let grande = e.rectangulo(AREA, imagen);
        let chica = e.rectangulo((800.0, 450.0), imagen);
        assert!(casi(grande.x, chica.x * 2.0) && casi(grande.y, chica.y * 2.0));
        assert!(casi(grande.ancho, chica.ancho * 2.0));
    }

    fn medio(nombre: &str) -> Medio {
        Medio::nuevo(nombre.into()).unwrap()
    }

    #[test]
    fn reconoce_tipos_por_extension() {
        assert_eq!(Tipo::de(Path::new("a.JPG")), Some(Tipo::Imagen));
        assert_eq!(Tipo::de(Path::new("a.mp4")), Some(Tipo::Video));
        assert_eq!(Tipo::de(Path::new("a.txt")), None);
        assert_eq!(Tipo::de(Path::new("mp4")), None);
    }

    #[test]
    fn seleccionar_no_cambia_lo_que_esta_al_aire() {
        let mut estado = Estado::default();
        estado.seleccionar(medio("a.mp4"));
        assert!(estado.mostrar());
        assert!(estado.controla_al_aire());

        estado.seleccionar(medio("b.jpg"));
        assert_eq!(estado.al_aire(), Some(&medio("a.mp4")));
        assert!(!estado.controla_al_aire());
    }

    #[test]
    fn volver_a_seleccionar_recupera_el_control() {
        let mut estado = Estado::default();
        estado.seleccionar(medio("a.mp4"));
        estado.mostrar();
        estado.seleccionar(medio("b.jpg"));
        estado.seleccionar(medio("a.mp4"));
        assert!(estado.controla_al_aire());
    }

    #[test]
    fn mostrar_reemplaza_y_no_reinicia_lo_que_ya_esta_al_aire() {
        let mut estado = Estado::default();
        assert!(!estado.mostrar());
        estado.seleccionar(medio("a.mp4"));
        assert!(estado.mostrar());
        assert!(!estado.mostrar());
        estado.seleccionar(medio("b.jpg"));
        assert!(estado.mostrar());
        assert_eq!(estado.al_aire(), Some(&medio("b.jpg")));
    }

    #[test]
    fn parar_conserva_la_seleccion() {
        let mut estado = Estado::default();
        estado.seleccionar(medio("a.mp4"));
        estado.mostrar();
        estado.parar();
        assert_eq!(estado.al_aire(), None);
        assert_eq!(estado.seleccionado(), Some(&medio("a.mp4")));
        assert!(!estado.controla_al_aire());
    }
}
