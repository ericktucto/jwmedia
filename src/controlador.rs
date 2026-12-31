//! Recibe los comandos de las vistas, cambia el modelo y maneja las fuentes.

use gstreamer as gst;
use relm4::gtk::gdk;

use crate::medios::{Emisor, Evento, Fuente, Video};
use crate::modelo::{Encuadre, Estado, Gesto, Medio};

#[derive(Debug)]
pub enum Comando {
    Seleccionar(Medio),
    Mostrar,
    Parar,
    AlternarPausa,
    /// Posición en segundos.
    Buscar(f64),
    /// De 0 a 1. Siempre es el volumen de lo que está al aire.
    Volumen(f64),
    /// Zoom o desplazamiento de la imagen en la vista previa.
    EncuadrarPrevia(Gesto),
    /// Lo mismo, hecho sobre el Reproductor.
    EncuadrarAire(Gesto),
    Medio(u64, Evento),
}

pub struct Controlador {
    estado: Estado,
    previa: Option<(u64, Fuente)>,
    aire: Option<(u64, Fuente)>,
    ultimo_id: u64,
    volumen: f64,
    error: Option<String>,
    emisor: Emisor,
}

impl Controlador {
    pub fn nuevo(emisor: Emisor) -> Self {
        Self {
            estado: Estado::default(),
            previa: None,
            aire: None,
            ultimo_id: 0,
            volumen: 1.0,
            error: None,
            emisor,
        }
    }

    pub fn ejecutar(&mut self, comando: Comando) {
        match comando {
            Comando::Seleccionar(medio) => {
                if self.estado.seleccionar(medio) {
                    self.error = None;
                    self.actualizar_previa();
                }
            }
            Comando::Mostrar => {
                if self.estado.mostrar() {
                    self.error = None;
                    // Primero se corta lo anterior, para que no suenen los dos.
                    self.aire = None;
                    self.aire = match self.previa.take() {
                        // La imagen pasa tal como se ve, con su zoom.
                        Some(previa @ (_, Fuente::Imagen(_))) => Some(previa),
                        _ => self.abrir(self.estado.al_aire().cloned(), true),
                    };
                    if self.aire.is_none() {
                        self.estado.parar();
                    }
                    self.actualizar_previa();
                }
            }
            Comando::Parar => self.parar(),
            Comando::AlternarPausa => {
                if let Some(video) = self.video_mut() {
                    video.reproducir(!video.reproduciendo());
                }
            }
            Comando::Buscar(segundos) => {
                if let Some(video) = self.video_mut() {
                    video.buscar(gst::ClockTime::from_seconds_f64(segundos.max(0.0)));
                }
            }
            Comando::Volumen(volumen) => {
                self.volumen = volumen;
                if let Some((_, Fuente::Video(video))) = &self.aire {
                    video.poner_volumen(volumen);
                }
            }
            Comando::EncuadrarPrevia(gesto) => {
                if let Some(Fuente::Imagen(imagen)) = self.fuente_controlada_mut() {
                    imagen.encuadrar(gesto);
                }
            }
            Comando::EncuadrarAire(gesto) => {
                if let Some((_, Fuente::Imagen(imagen))) = &mut self.aire {
                    imagen.encuadrar(gesto);
                }
            }
            Comando::Medio(id, evento) => self.atender(id, evento),
        }
    }

    fn atender(&mut self, id: u64, evento: Evento) {
        let es_aire = self.aire.as_ref().is_some_and(|(i, _)| *i == id);
        let ranura = if es_aire {
            &mut self.aire
        } else {
            &mut self.previa
        };
        // Un aviso de una fuente que ya se cerró no cuenta.
        let Some((_, fuente)) = ranura.as_mut().filter(|(i, _)| *i == id) else {
            return;
        };
        match (evento, fuente) {
            (Evento::ImagenLista(textura), Fuente::Imagen(imagen)) => {
                imagen.textura = Some(textura);
            }
            (Evento::VideoListo, Fuente::Video(video)) => video.listo(),
            (Evento::Fin, _) if es_aire => self.parar(),
            (Evento::Fin, Fuente::Video(video)) => {
                video.reproducir(false);
                video.buscar(gst::ClockTime::ZERO);
            }
            (Evento::Error(error), _) => {
                let medio = if es_aire {
                    self.estado.al_aire()
                } else {
                    self.estado.seleccionado()
                };
                let nombre = medio.map(Medio::nombre).unwrap_or_default();
                let error = format!("No se pudo abrir «{nombre}»: {error}");
                if es_aire {
                    self.parar();
                }
                if self.previa.as_ref().is_some_and(|(i, _)| *i == id) {
                    self.previa = None;
                }
                self.error = Some(error);
            }
            _ => (),
        }
    }

    fn parar(&mut self) {
        if self.estado.al_aire().is_none() {
            return;
        }
        let controlaba = self.estado.controla_al_aire();
        self.estado.parar();
        let aire = self.aire.take();
        if controlaba {
            match aire {
                Some((_, Fuente::Imagen(_))) => self.previa = aire,
                _ => self.actualizar_previa(),
            }
        }
    }

    /// Si lo seleccionado está al aire, la vista previa usa esa misma fuente.
    fn actualizar_previa(&mut self) {
        self.previa = None;
        if !self.estado.controla_al_aire() {
            self.previa = self.abrir(self.estado.seleccionado().cloned(), false);
        }
    }

    fn abrir(&mut self, medio: Option<Medio>, al_aire: bool) -> Option<(u64, Fuente)> {
        self.ultimo_id += 1;
        let id = self.ultimo_id;
        match Fuente::abrir(&medio?, id, al_aire, self.volumen, self.emisor.clone()) {
            Ok(fuente) => Some((id, fuente)),
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    fn fuente_controlada(&self) -> Option<&Fuente> {
        let ranura = if self.estado.controla_al_aire() {
            &self.aire
        } else {
            &self.previa
        };
        ranura.as_ref().map(|(_, fuente)| fuente)
    }

    fn fuente_controlada_mut(&mut self) -> Option<&mut Fuente> {
        let ranura = if self.estado.controla_al_aire() {
            &mut self.aire
        } else {
            &mut self.previa
        };
        ranura.as_mut().map(|(_, fuente)| fuente)
    }

    fn video_mut(&mut self) -> Option<&mut Video> {
        match self.fuente_controlada_mut() {
            Some(Fuente::Video(video)) => Some(video),
            _ => None,
        }
    }

    // Lo que leen las vistas.

    pub fn estado(&self) -> &Estado {
        &self.estado
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Video sobre el que actúan los controles, si lo hay.
    pub fn video(&self) -> Option<&Video> {
        match self.fuente_controlada() {
            Some(Fuente::Video(video)) => Some(video),
            _ => None,
        }
    }

    pub fn paintable_previa(&self) -> Option<gdk::Paintable> {
        self.fuente_controlada().and_then(Fuente::paintable)
    }

    pub fn encuadre_previa(&self) -> Encuadre {
        self.fuente_controlada()
            .map(Fuente::encuadre)
            .unwrap_or_default()
    }

    pub fn encuadre_aire(&self) -> Encuadre {
        self.aire
            .as_ref()
            .map(|(_, f)| f.encuadre())
            .unwrap_or_default()
    }

    pub fn paintable_aire(&self) -> Option<gdk::Paintable> {
        self.aire.as_ref().and_then(|(_, f)| f.paintable())
    }
}
