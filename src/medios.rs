//! Carga de imágenes y reproducción de video. Cada fuente entrega un
//! `Paintable`, que puede dibujarse en varias ventanas a la vez.

use std::path::Path;
use std::rc::Rc;

use gst::prelude::*;
use gstreamer as gst;
use image::{DynamicImage, ImageDecoder, ImageReader};
use relm4::gtk::prelude::TextureExt;
use relm4::gtk::{gdk, gio, glib};

use crate::modelo::{Encuadre, Gesto, Medio, Tipo};

/// Avisos que una fuente envía al controlador, siempre en el hilo principal.
#[derive(Debug)]
pub enum Evento {
    ImagenLista(gdk::Texture),
    /// El video terminó de cargar o de saltar a otra posición.
    VideoListo,
    Fin,
    Error(String),
}

/// Recibe el id de la fuente que originó el evento.
pub type Emisor = Rc<dyn Fn(u64, Evento)>;

pub enum Fuente {
    Imagen(Imagen),
    Video(Video),
}

impl Fuente {
    /// Abre un medio. `al_aire` indica si va al Reproductor: solo entonces
    /// suena y arranca solo.
    pub fn abrir(
        medio: &Medio,
        id: u64,
        al_aire: bool,
        volumen: f64,
        emisor: Emisor,
    ) -> Result<Self, String> {
        match medio.tipo {
            Tipo::Imagen => {
                let ruta = medio.ruta.clone();
                // En otro hilo, para no congelar el video que esté al aire.
                glib::spawn_future_local(async move {
                    let evento = match gio::spawn_blocking(move || leer_imagen(&ruta)).await {
                        Ok(Ok(textura)) => Evento::ImagenLista(textura),
                        Ok(Err(error)) => Evento::Error(error.to_string()),
                        Err(_) => Evento::Error("no se pudo leer la imagen".into()),
                    };
                    emisor(id, evento);
                });
                Ok(Self::Imagen(Imagen::default()))
            }
            Tipo::Video => Video::abrir(&medio.ruta, id, al_aire, volumen, emisor).map(Self::Video),
        }
    }

    pub fn paintable(&self) -> Option<gdk::Paintable> {
        match self {
            Self::Imagen(imagen) => imagen.textura.clone().map(|t| t.upcast()),
            Self::Video(video) => Some(video.paintable.clone()),
        }
    }

    pub fn encuadre(&self) -> Encuadre {
        match self {
            Self::Imagen(imagen) => imagen.encuadre,
            Self::Video(_) => Encuadre::default(),
        }
    }
}

#[derive(Default)]
pub struct Imagen {
    /// `None` mientras se lee del disco.
    pub textura: Option<gdk::Texture>,
    encuadre: Encuadre,
}

impl Imagen {
    pub fn encuadrar(&mut self, gesto: Gesto) {
        if let Some(textura) = &self.textura {
            let tamano = (textura.width() as f64, textura.height() as f64);
            self.encuadre = self.encuadre.aplicar(gesto, tamano);
        }
    }
}

pub fn leer_imagen(ruta: &Path) -> image::ImageResult<gdk::Texture> {
    let mut lector = ImageReader::open(ruta)?
        .with_guessed_format()?
        .into_decoder()?;
    // Las fotos de celular guardan el giro en los metadatos.
    let giro = lector.orientation()?;
    let mut imagen = DynamicImage::from_decoder(lector)?;
    imagen.apply_orientation(giro);

    let pixeles = imagen.into_rgba8();
    let (ancho, alto) = pixeles.dimensions();
    Ok(gdk::MemoryTexture::new(
        ancho as i32,
        alto as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(pixeles.into_raw()),
        ancho as usize * 4,
    )
    .upcast())
}

pub struct Video {
    playbin: gst::Element,
    paintable: gdk::Paintable,
    reproduciendo: bool,
    /// Hay una carga o un salto en curso.
    ocupado: bool,
    /// Última posición pedida, mientras el video no llega a ella.
    destino: Option<gst::ClockTime>,
    /// El destino cambió mientras había otro salto en curso.
    pendiente: bool,
    _avisos: gst::bus::BusWatchGuard,
}

impl Video {
    fn abrir(
        ruta: &Path,
        id: u64,
        al_aire: bool,
        volumen: f64,
        emisor: Emisor,
    ) -> Result<Self, String> {
        let uri = glib::filename_to_uri(ruta, None).map_err(|e| e.to_string())?;
        let (salida, paintable) = salida_de_video().map_err(|e| e.to_string())?;
        // La vista previa ni siquiera abre el audio.
        let partes = if al_aire {
            "video+audio+soft-volume"
        } else {
            "video"
        };
        let playbin = gst::ElementFactory::make("playbin3")
            .property("uri", uri.as_str())
            .property("video-sink", &salida)
            .property_from_str("flags", partes)
            .build()
            .map_err(|e| e.to_string())?;

        let avisos = playbin
            .bus()
            .expect("playbin3 siempre tiene bus")
            .add_watch_local(move |_, mensaje| {
                use gst::MessageView;
                match mensaje.view() {
                    MessageView::AsyncDone(_) => emisor(id, Evento::VideoListo),
                    MessageView::Eos(_) => emisor(id, Evento::Fin),
                    MessageView::Error(e) => {
                        eprintln!("GStreamer: {} ({:?})", e.error(), e.debug());
                        emisor(id, Evento::Error(e.error().to_string()));
                    }
                    _ => (),
                }
                glib::ControlFlow::Continue
            })
            .map_err(|e| e.to_string())?;

        let video = Self {
            playbin,
            paintable,
            reproduciendo: al_aire,
            ocupado: true,
            destino: None,
            pendiente: false,
            _avisos: avisos,
        };
        video.poner_volumen(volumen);
        video.aplicar_estado()?;
        Ok(video)
    }

    fn aplicar_estado(&self) -> Result<(), String> {
        let estado = if self.reproduciendo {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        self.playbin
            .set_state(estado)
            .map(|_| ())
            .map_err(|_| "no se pudo reproducir el video".into())
    }

    pub fn reproduciendo(&self) -> bool {
        self.reproduciendo
    }

    pub fn reproducir(&mut self, si: bool) {
        self.reproduciendo = si;
        // Si falla, el bus lo avisa como error.
        let _ = self.aplicar_estado();
    }

    /// `volumen` va de 0 a 1 y se percibe de forma pareja.
    pub fn poner_volumen(&self, volumen: f64) {
        self.playbin.set_property("volume", volumen.powi(3));
    }

    pub fn duracion(&self) -> gst::ClockTime {
        self.playbin.query_duration().unwrap_or_default()
    }

    pub fn posicion(&self) -> gst::ClockTime {
        self.destino
            .or_else(|| self.playbin.query_position())
            .unwrap_or_default()
    }

    /// Al arrastrar la barra llegan muchos saltos seguidos: se hace uno a la vez
    /// y al terminar se atiende solo el último pedido.
    pub fn buscar(&mut self, posicion: gst::ClockTime) {
        self.destino = Some(posicion);
        if self.ocupado {
            self.pendiente = true;
        } else {
            self.saltar(posicion);
        }
    }

    pub fn listo(&mut self) {
        self.ocupado = false;
        match self.destino {
            Some(posicion) if self.pendiente => self.saltar(posicion),
            _ => self.destino = None,
        }
    }

    fn saltar(&mut self, posicion: gst::ClockTime) {
        self.pendiente = false;
        let banderas = gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE;
        self.ocupado = self.playbin.seek_simple(banderas, posicion).is_ok();
        if !self.ocupado {
            self.destino = None;
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.playbin.set_state(gst::State::Null);
    }
}

fn salida_de_video() -> Result<(gst::Element, gdk::Paintable), glib::BoolError> {
    let sink = gst::ElementFactory::make("gtk4paintablesink").build()?;
    let paintable = sink.property::<gdk::Paintable>("paintable");
    let con_gl = paintable
        .property::<Option<gdk::GLContext>>("gl-context")
        .is_some();
    let salida = if con_gl {
        gst::ElementFactory::make("glsinkbin")
            .property("sink", &sink)
            .build()?
    } else {
        sink
    };
    Ok((salida, paintable))
}
