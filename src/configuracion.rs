//! Configuración guardada en `~/.config/jwmedia`: el archivo `config.toml` y la
//! imagen de fondo del Reproductor, que siempre se llama `player.{extensión}`.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use relm4::gtk::{gdk, glib};
use serde::{Deserialize, Serialize};

use crate::medios::leer_imagen;
use crate::modelo::{Encuadre, Tipo};

const ARCHIVO: &str = "config.toml";
const IMAGEN: &str = "player";
/// Tamaños de letra admitidos.
pub const TAMANOS: RangeInclusive<u32> = 8..=300;
const DANADA: &str = "La imagen está dañada o no es JPG, PNG ni WebP";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    pub reproductor: Reproductor,
}

/// Lo que se ve en el Reproductor cuando no hay nada al aire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reproductor {
    pub fondo: TipoFondo,
    /// Con una imagen de fondo, es el color de los bordes que deje libres.
    pub color: Color,
    /// Parte de la imagen de fondo que se ve.
    pub encuadre: Encuadre,
    pub texto: Texto,
}

impl Default for Reproductor {
    fn default() -> Self {
        Self {
            fondo: TipoFondo::default(),
            color: Color::default(),
            encuadre: Encuadre::de_fondo(),
            texto: Texto::default(),
        }
    }
}

/// Texto centrado que se ve encima del color o de la imagen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texto {
    pub mostrar: bool,
    pub tramos: Vec<Tramo>,
}

/// Parte del texto con un mismo formato.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tramo {
    pub texto: String,
    #[serde(flatten)]
    pub formato: Formato,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Formato {
    pub fuente: String,
    /// Alto de la letra en píxeles cuando el Reproductor mide 960×540. En otros
    /// tamaños cambia en la misma proporción.
    pub tamano: u32,
    pub color: Color,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
}

impl Default for Formato {
    fn default() -> Self {
        Self {
            fuente: "Sans".into(),
            tamano: 48,
            color: Color([255, 255, 255]),
            negrita: false,
            cursiva: false,
            subrayado: false,
        }
    }
}

impl Reproductor {
    /// Lleva a los límites lo que se haya editado a mano.
    fn corregir(&mut self) {
        self.encuadre = self.encuadre.corregido_para_fondo();
        for tramo in &mut self.texto.tramos {
            let tamano = &mut tramo.formato.tamano;
            *tamano = (*tamano).clamp(*TAMANOS.start(), *TAMANOS.end());
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoFondo {
    #[default]
    Color,
    Imagen,
}

/// Rojo, verde y azul. En el archivo se escribe `#rrggbb`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(pub [u8; 3]);

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(texto: String) -> Result<Self, String> {
        let numero = texto
            .strip_prefix('#')
            .filter(|t| t.len() == 6 && t.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|t| u32::from_str_radix(t, 16).ok())
            .ok_or_else(|| format!("«{texto}» no es un color como #1a2b3c"))?;
        let [_, r, g, b] = numero.to_be_bytes();
        Ok(Self([r, g, b]))
    }
}

pub fn carpeta() -> PathBuf {
    glib::user_config_dir().join("jwmedia")
}

impl Configuracion {
    /// Sin archivo, devuelve los valores iniciales.
    pub fn leer(carpeta: &Path) -> Result<Self, String> {
        let error = |e: &dyn fmt::Display| format!("No se pudo leer {ARCHIVO}: {e}");
        match fs::read_to_string(carpeta.join(ARCHIVO)) {
            Ok(texto) => {
                let mut leida: Self = toml::from_str(&texto).map_err(|e| error(&e.message()))?;
                leida.reproductor.corregir();
                Ok(leida)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(error(&e)),
        }
    }

    pub fn guardar(&self, carpeta: &Path) -> Result<(), String> {
        let texto = toml::to_string(self).map_err(|e| e.to_string())?;
        fs::create_dir_all(carpeta)
            .and_then(|()| fs::write(carpeta.join(ARCHIVO), texto))
            .map_err(|e| format!("No se pudo guardar la configuración: {e}"))
    }
}

/// Archivos `player.{extensión}` que sean imágenes. Lo normal es que haya uno.
fn imagenes(carpeta: &Path) -> Vec<PathBuf> {
    let mut rutas: Vec<_> = fs::read_dir(carpeta)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entrada| entrada.path())
        .filter(|r| r.file_stem().is_some_and(|n| n == IMAGEN))
        .filter(|r| Tipo::de(r) == Some(Tipo::Imagen))
        .collect();
    rutas.sort();
    rutas
}

/// Lee la imagen de fondo guardada, si la hay.
pub fn leer_fondo(carpeta: &Path) -> Result<Option<gdk::Texture>, String> {
    let Some(ruta) = imagenes(carpeta).into_iter().next() else {
        return Ok(None);
    };
    leer_imagen(&ruta)
        .map(Some)
        .map_err(|e| format!("No se pudo leer la imagen de fondo: {e}"))
}

/// Copia `origen` como imagen de fondo y quita la anterior. Si no se puede abrir,
/// la anterior se queda como estaba.
pub fn cambiar_fondo(carpeta: &Path, origen: &Path) -> Result<gdk::Texture, String> {
    let extension = origen
        .extension()
        .filter(|_| Tipo::de(origen) == Some(Tipo::Imagen))
        .ok_or(DANADA)?
        .to_ascii_lowercase();
    let destino = carpeta.join(IMAGEN).with_extension(extension);
    let copia = carpeta.join("nueva-imagen");

    let copiar = || fs::write(&copia, fs::read(origen)?);
    let resultado = fs::create_dir_all(carpeta)
        .and_then(|()| copiar())
        .map_err(|e| format!("No se pudo copiar la imagen: {e}"))
        .and_then(|()| leer_imagen(&copia).map_err(|_| DANADA.to_string()))
        .and_then(|textura| {
            fs::rename(&copia, &destino)
                .map(|()| textura)
                .map_err(|e| format!("No se pudo guardar la imagen: {e}"))
        });
    if resultado.is_err() {
        let _ = fs::remove_file(&copia);
    } else {
        for vieja in imagenes(carpeta).iter().filter(|r| **r != destino) {
            let _ = fs::remove_file(vieja);
        }
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Carpeta temporal que se borra al terminar la prueba.
    struct Temporal(PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            let ruta =
                std::env::temp_dir().join(format!("jwmedia-{}-{nombre}", std::process::id()));
            fs::create_dir_all(&ruta).unwrap();
            Self(ruta)
        }

        fn imagen(&self, nombre: &str) -> PathBuf {
            let ruta = self.0.join(nombre);
            image::RgbImage::new(4, 2).save(&ruta).unwrap();
            ruta
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn nombres(carpeta: &Path) -> Vec<String> {
        let mut nombres: Vec<_> = fs::read_dir(carpeta)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        nombres.sort();
        nombres
    }

    #[test]
    fn sin_archivo_el_fondo_es_negro() {
        let t = Temporal::nueva("vacia");
        let c = Configuracion::leer(&t.0.join("no-existe")).unwrap();
        assert_eq!(c.reproductor.fondo, TipoFondo::Color);
        assert_eq!(c.reproductor.color.to_string(), "#000000");
    }

    #[test]
    fn lo_guardado_se_lee_igual() {
        let t = Temporal::nueva("guardar");
        let carpeta = t.0.join("config/jwmedia");
        let c = Configuracion {
            reproductor: Reproductor {
                fondo: TipoFondo::Imagen,
                color: Color([26, 43, 60]),
                encuadre: Encuadre::de_fondo(),
                texto: Texto {
                    mostrar: true,
                    tramos: vec![
                        Tramo {
                            texto: "Texto «del año»\n".into(),
                            formato: Formato::default(),
                        },
                        Tramo {
                            texto: "Isaías 30:15".into(),
                            formato: Formato {
                                fuente: "Serif".into(),
                                tamano: 32,
                                color: Color([255, 204, 0]),
                                cursiva: true,
                                ..Formato::default()
                            },
                        },
                    ],
                },
            },
        };
        c.guardar(&carpeta).unwrap();
        assert_eq!(Configuracion::leer(&carpeta).unwrap(), c);
        let texto = fs::read_to_string(carpeta.join(ARCHIVO)).unwrap();
        for parte in [
            "fondo = \"imagen\"",
            "color = \"#1a2b3c\"",
            "cursiva = true",
        ] {
            assert!(texto.contains(parte), "falta {parte} en:\n{texto}");
        }
    }

    #[test]
    fn lo_que_falta_usa_el_valor_inicial_y_lo_invalido_avisa() {
        let t = Temporal::nueva("parcial");
        let leer = |texto: &str| {
            fs::write(t.0.join(ARCHIVO), texto).unwrap();
            Configuracion::leer(&t.0)
        };
        let c = leer("[reproductor]\ncolor = \"#FF0000\"").unwrap();
        assert_eq!(c.reproductor.color, Color([255, 0, 0]));
        assert_eq!(c.reproductor.fondo, TipoFondo::Color);
        for malo in ["red", "#12345", "#+12345", "#ñññ", ""] {
            assert!(leer(&format!("[reproductor]\ncolor = \"{malo}\"")).is_err());
        }
        assert!(leer("esto no es toml").is_err());
    }

    #[test]
    fn el_encuadre_escrito_a_mano_se_mantiene_dentro_de_los_limites() {
        let t = Temporal::nueva("encuadre");
        let leer = |texto: &str| {
            let texto = format!("[reproductor.encuadre]\n{texto}");
            fs::write(t.0.join(ARCHIVO), texto).unwrap();
            Configuracion::leer(&t.0).unwrap().reproductor.encuadre
        };
        assert_eq!(leer("zoom = 2").zoom(), 2.0);
        assert_eq!(leer("zoom = 100").zoom(), 8.0);
        assert_eq!(leer("zoom = 0.5").zoom(), 0.5);
        assert_eq!(leer("zoom = 0").zoom(), 0.1);
        assert_eq!(leer("zoom = nan"), Encuadre::de_fondo());
        assert_eq!(leer("zoom = 2\ncentro = [inf, 0.5]"), Encuadre::de_fondo());
    }

    #[test]
    fn un_tramo_solo_necesita_el_texto() {
        let t = Temporal::nueva("tramo");
        let texto = "[[reproductor.texto.tramos]]\ntexto = \"Hola\"\n\
                     [[reproductor.texto.tramos]]\ntexto = \"!\"\ntamano = 9999\n";
        fs::write(t.0.join(ARCHIVO), texto).unwrap();
        let c = Configuracion::leer(&t.0).unwrap().reproductor.texto;
        assert!(!c.mostrar);
        assert_eq!(c.tramos[0].texto, "Hola");
        assert_eq!(c.tramos[0].formato, Formato::default());
        assert_eq!(c.tramos[1].formato.tamano, *TAMANOS.end());
    }

    #[test]
    fn la_imagen_se_copia_como_player_y_reemplaza_a_la_anterior() {
        let (t, origen) = (Temporal::nueva("copiar"), Temporal::nueva("copiar-origen"));
        cambiar_fondo(&t.0, &origen.imagen("texto del año.JPG")).unwrap();
        assert_eq!(nombres(&t.0), ["player.jpg"]);
        // Aunque se borre la original, el fondo sigue.
        fs::remove_file(origen.0.join("texto del año.JPG")).unwrap();
        assert!(leer_fondo(&t.0).unwrap().is_some());

        cambiar_fondo(&t.0, &origen.imagen("otra.png")).unwrap();
        assert_eq!(nombres(&t.0), ["player.png"]);
        // Elegir la misma copia no la pierde.
        cambiar_fondo(&t.0, &t.0.join("player.png")).unwrap();
        assert_eq!(nombres(&t.0), ["player.png"]);
    }

    #[test]
    fn una_imagen_danada_no_quita_la_anterior() {
        let (t, origen) = (Temporal::nueva("danada"), Temporal::nueva("danada-origen"));
        cambiar_fondo(&t.0, &origen.imagen("buena.png")).unwrap();
        let mala = origen.0.join("mala.jpg");
        fs::write(&mala, "esto no es una imagen").unwrap();
        assert!(cambiar_fondo(&t.0, &mala).is_err());
        assert!(cambiar_fondo(&t.0, &origen.0.join("video.mp4")).is_err());
        assert_eq!(nombres(&t.0), ["player.png"]);
        assert!(leer_fondo(&t.0).unwrap().is_some());
    }
}
