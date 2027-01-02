//! Ventana del operador: explorador, vista previa y controles.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gstreamer as gst;
use relm4::gtk::{self, gdk, gio, glib, prelude::*};
use relm4::{ComponentParts, ComponentSender, RelmWidgetExt, SimpleComponent};

use super::ajustes::{self, Ajuste, Ajustes, Borrador};
use super::explorador::Explorador;
use super::lienzo::{Lienzo, PASO_BOTON};
use super::reproductor::Reproductor;
use crate::configuracion::{self, Configuracion, TipoFondo};
use crate::controlador::{Comando, Controlador};
use crate::modelo::{Encuadre, Gesto, Medio, Tipo};

/// Extensiones que ofrece el selector de la imagen de fondo.
const IMAGENES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

#[derive(Debug)]
pub enum Entrada {
    Comando(Comando),
    /// Refresca la posición del video.
    Tic,
    ElegirCarpeta,
    AbrirCarpeta(PathBuf),
    TamanoReproductor(i32, i32),
    /// Se pidió cerrar una de las dos ventanas.
    Cerrar(Origen),
    /// Respuesta a la pregunta de si cerrar la aplicación.
    CierreRespondido(bool),
    AbrirAjustes,
    Ajuste(Ajuste),
    /// Imagen elegida como fondo, todavía sin copiar.
    CopiarFondo(PathBuf),
    /// La imagen de fondo guardada, leída al abrir la aplicación.
    FondoLeido(Result<Option<gdk::Texture>, String>),
    FondoCopiado(Result<gdk::Texture, String>),
}

/// Ventana que se intentó cerrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origen {
    Presentador,
    Reproductor,
}

pub struct Presentador {
    controlador: Controlador,
    explorador: Explorador,
    reproductor: Reproductor,
    ventana: gtk::ApplicationWindow,
    /// Hay una pregunta de cierre en pantalla.
    preguntando: bool,
    ajustes: Ajustes,
    configuracion: Configuracion,
    imagen_fondo: Option<gdk::Texture>,
    borrador: Borrador,
    copiando_fondo: bool,
    error_ajustes: Option<String>,
}

impl Presentador {
    /// Lleva la configuración al Reproductor y a la ventana de configuración.
    fn aplicar_configuracion(&mut self) {
        let guardado = &self.configuracion.reproductor;
        let imagen = self.imagen_fondo.as_ref();
        self.reproductor
            .poner_fondo(ajustes::fondo(guardado, &Borrador::de(guardado), imagen));
        self.actualizar_ajustes();
    }

    fn actualizar_ajustes(&self) {
        self.ajustes.actualizar(
            &self.configuracion.reproductor,
            self.imagen_fondo.as_ref(),
            &self.borrador,
            self.copiando_fondo,
            self.error_ajustes.as_deref(),
        );
    }

    fn guardar_configuracion(&mut self) {
        let guardado = self.configuracion.guardar(&configuracion::carpeta());
        self.error_ajustes = guardado.err();
    }

    fn ajustar(&mut self, ajuste: Ajuste, sender: ComponentSender<Self>) {
        match ajuste {
            Ajuste::Fondo(tipo) => self.configuracion.reproductor.fondo = tipo,
            Ajuste::Color(color) => self.configuracion.reproductor.color = color,
            Ajuste::Encuadrar(gesto) => {
                let con_imagen = self.configuracion.reproductor.fondo == TipoFondo::Imagen;
                if let Some(imagen) = self.imagen_fondo.as_ref().filter(|_| con_imagen) {
                    let tamano = (imagen.width() as f64, imagen.height() as f64);
                    self.borrador.encuadre = self.borrador.encuadre.aplicar(gesto, tamano);
                    self.actualizar_ajustes();
                }
                return;
            }
            Ajuste::MostrarTexto(mostrar) => {
                self.borrador.texto.mostrar = mostrar;
                return self.actualizar_ajustes();
            }
            Ajuste::Escribir(tramos) => {
                self.borrador.texto.tramos = tramos;
                return self.actualizar_ajustes();
            }
            Ajuste::Fijar => {
                let Borrador { encuadre, texto } = self.borrador.clone();
                self.configuracion.reproductor.encuadre = encuadre;
                self.configuracion.reproductor.texto = texto;
            }
            Ajuste::ElegirImagen => {
                let filtro = gtk::FileFilter::new();
                filtro.set_name(Some("Imágenes JPG, PNG y WebP"));
                for extension in IMAGENES {
                    filtro.add_suffix(extension);
                }
                gtk::FileDialog::builder()
                    .title("Elegir imagen de fondo")
                    .default_filter(&filtro)
                    .build()
                    .open(
                        Some(&self.ajustes.ventana),
                        gio::Cancellable::NONE,
                        move |archivo| {
                            if let Some(ruta) = archivo.ok().and_then(|a| a.path()) {
                                sender.input(Entrada::CopiarFondo(ruta));
                            }
                        },
                    );
                return;
            }
        }
        self.guardar_configuracion();
        self.aplicar_configuracion();
    }

    /// Las dos ventanas se cierran juntas. Desde el Reproductor se pregunta siempre,
    /// porque cerrarlo corta lo que se comparte en Zoom.
    fn cerrar(&mut self, origen: Origen, sender: ComponentSender<Self>) {
        if self.preguntando {
            return;
        }
        let detalle = match self.controlador.estado().al_aire() {
            Some(medio) => format!(
                "«{}» está al aire. Se cerrarán las dos ventanas y dejará de verse en Zoom.",
                medio.nombre()
            ),
            None if origen == Origen::Reproductor => {
                "Se cerrarán las dos ventanas y Zoom dejará de compartir el Reproductor.".into()
            }
            None => return relm4::main_application().quit(),
        };
        self.preguntando = true;
        // Sobre el Presentador, para no tapar lo que se comparte. Si está minimizado,
        // la pregunta no se vería ahí.
        let encima: &gtk::Window = if self.ventana.is_suspended() {
            self.reproductor.ventana()
        } else {
            self.ventana.upcast_ref()
        };
        encima.present();
        gtk::AlertDialog::builder()
            // Bloquea también las demás ventanas de la aplicación.
            .modal(true)
            .message("¿Cerrar JW Media?")
            .detail(detalle)
            .buttons(["Cancelar", "Cerrar"])
            // Ni Intro ni Escape cierran por accidente.
            .default_button(0)
            .cancel_button(0)
            .build()
            .choose(Some(encima), gio::Cancellable::NONE, move |boton| {
                sender.input(Entrada::CierreRespondido(boton == Ok(1)))
            });
    }

    fn segundos(&self, dato: impl Fn(&crate::medios::Video) -> gst::ClockTime) -> f64 {
        self.controlador
            .video()
            .map_or(0.0, |v| dato(v).seconds_f64())
    }

    fn posicion(&self) -> f64 {
        self.segundos(|v| v.posicion())
    }

    fn duracion(&self) -> f64 {
        self.segundos(|v| v.duracion())
    }

    fn reproduciendo(&self) -> bool {
        self.controlador.video().is_some_and(|v| v.reproduciendo())
    }

    fn muestra_imagen(&self) -> bool {
        let seleccionado = self.controlador.estado().seleccionado();
        seleccionado.is_some_and(|m| m.tipo == Tipo::Imagen)
    }

    fn zoom(&self) -> f64 {
        self.controlador.encuadre_previa().zoom()
    }

    fn texto_al_aire(&self) -> String {
        match self.controlador.estado().al_aire() {
            Some(medio) => format!("● Al aire: {}", medio.nombre()),
            None => "Nada al aire".into(),
        }
    }
}

/// Hace el trabajo sin congelar las ventanas y envía el resultado al Presentador.
fn en_otro_hilo<T: Send + 'static>(
    sender: &ComponentSender<Presentador>,
    trabajo: impl FnOnce() -> Result<T, String> + Send + 'static,
    entrada: impl FnOnce(Result<T, String>) -> Entrada + 'static,
) {
    let sender = sender.clone();
    glib::spawn_future_local(async move {
        let resultado = gio::spawn_blocking(trabajo).await;
        let resultado = resultado.unwrap_or_else(|_| Err("No se pudo leer la imagen".into()));
        sender.input(entrada(resultado));
    });
}

fn reloj(segundos: f64) -> String {
    let s = segundos as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[relm4::component(pub)]
impl SimpleComponent for Presentador {
    type Init = Option<PathBuf>;
    type Input = Entrada;
    type Output = ();

    view! {
        gtk::ApplicationWindow {
            set_title: Some("JW Media - Presentador"),
            set_default_size: (900, 600),

            #[wrap(Some)]
            set_titlebar = &gtk::HeaderBar {
                // Sin esto, según el escritorio, GTK puede mostrar solo el de cerrar.
                set_decoration_layout: Some(":minimize,maximize,close"),
                pack_start = &gtk::Button {
                    set_label: "Abrir carpeta",
                    // Con el explorador vacío, el botón está en él.
                    #[watch]
                    set_visible: !model.explorador.vacio(),
                    connect_clicked => Entrada::ElegirCarpeta,
                },
                pack_end = &gtk::Button {
                    set_icon_name: "jw-ajustes-symbolic",
                    set_tooltip_text: Some("Configuración"),
                    connect_clicked => Entrada::AbrirAjustes,
                },
                pack_end = &gtk::Box {
                    add_css_class: "linked",
                    set_tooltip_text: Some("Tamaño del Reproductor"),
                    gtk::Button {
                        set_label: "960×540",
                        connect_clicked => Entrada::TamanoReproductor(960, 540),
                    },
                    gtk::Button {
                        set_label: "1280×720",
                        connect_clicked => Entrada::TamanoReproductor(1280, 720),
                    },
                },
            },

            gtk::Paned {
                set_position: 260,
                set_shrink_start_child: false,
                set_shrink_end_child: false,
                set_resize_start_child: false,

                #[wrap(Some)]
                #[local_ref]
                set_start_child = explorador -> gtk::Stack {
                    set_width_request: 180,
                },

                #[wrap(Some)]
                set_end_child = &gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 8,
                    set_margin_all: 8,

                    // Misma proporción que el Reproductor, para ver el mismo encuadre.
                    gtk::AspectFrame {
                        set_ratio: 16.0 / 9.0,
                        set_obey_child: false,
                        set_vexpand: true,

                        #[wrap(Some)]
                        #[local_ref]
                        set_child = previa -> Lienzo {
                            #[watch]
                            mostrar: (
                                model.controlador.paintable_previa(),
                                model.controlador.encuadre_previa(),
                            ),
                        },
                    },

                    gtk::Label {
                        add_css_class: "error",
                        set_wrap: true,
                        #[watch]
                        set_visible: model.controlador.error().is_some(),
                        #[watch]
                        set_label: model.controlador.error().unwrap_or_default(),
                    },

                    gtk::Box {
                        set_spacing: 8,
                        set_halign: gtk::Align::Center,
                        #[watch]
                        set_visible: model.muestra_imagen(),

                        gtk::Button {
                            set_icon_name: "zoom-out-symbolic",
                            set_tooltip_text: Some("Alejar"),
                            #[watch]
                            set_sensitive: model.zoom() > 1.0,
                            connect_clicked[previa] => move |_| previa.acercar(1.0 / PASO_BOTON),
                        },
                        gtk::Label {
                            add_css_class: "numeric",
                            set_width_chars: 6,
                            #[watch]
                            set_label: &format!("{:.0} %", model.zoom() * 100.0),
                        },
                        gtk::Button {
                            set_icon_name: "zoom-in-symbolic",
                            set_tooltip_text: Some("Acercar"),
                            connect_clicked[previa] => move |_| previa.acercar(PASO_BOTON),
                        },
                        gtk::Button {
                            set_label: "Ajustar",
                            set_tooltip_text: Some("Ver la imagen entera (clic derecho)"),
                            #[watch]
                            set_sensitive: model.zoom() > 1.0,
                            connect_clicked => {
                                Entrada::Comando(Comando::EncuadrarPrevia(Gesto::Restablecer))
                            },
                        },
                    },

                    gtk::Box {
                        set_spacing: 8,
                        #[watch]
                        set_visible: !model.muestra_imagen(),
                        #[watch]
                        set_sensitive: model.controlador.video().is_some(),

                        gtk::Button {
                            #[watch]
                            set_icon_name: if model.reproduciendo() {
                                "media-playback-pause-symbolic"
                            } else {
                                "media-playback-start-symbolic"
                            },
                            set_tooltip_text: Some("Reproducir o pausar"),
                            connect_clicked => Entrada::Comando(Comando::AlternarPausa),
                        },
                        gtk::Scale {
                            set_hexpand: true,
                            #[watch]
                            set_range: (0.0, model.duracion().max(0.1)),
                            #[watch]
                            set_value: model.posicion(),
                            connect_change_value[sender] => move |_, _, segundos| {
                                sender.input(Entrada::Comando(Comando::Buscar(segundos)));
                                glib::Propagation::Proceed
                            },
                        },
                        gtk::Label {
                            add_css_class: "numeric",
                            #[watch]
                            set_label: &format!(
                                "{} / {}",
                                reloj(model.posicion()),
                                reloj(model.duracion()),
                            ),
                        },
                    },

                    gtk::Box {
                        set_spacing: 8,

                        gtk::Label {
                            set_hexpand: true,
                            set_xalign: 0.0,
                            set_ellipsize: gtk::pango::EllipsizeMode::Middle,
                            #[watch]
                            set_label: &model.texto_al_aire(),
                            #[watch]
                            set_class_active: (
                                "marca-al-aire",
                                model.controlador.estado().al_aire().is_some(),
                            ),
                        },
                        gtk::Image {
                            set_icon_name: Some("audio-volume-high-symbolic"),
                        },
                        gtk::Scale {
                            set_width_request: 110,
                            set_range: (0.0, 1.0),
                            set_value: 1.0,
                            set_tooltip_text: Some("Volumen de lo que está al aire"),
                            connect_value_changed[sender] => move |barra| {
                                sender.input(Entrada::Comando(Comando::Volumen(barra.value())));
                            },
                        },
                        gtk::Button {
                            set_label: "Parar presentación",
                            add_css_class: "destructive-action",
                            #[watch]
                            set_sensitive: model.controlador.estado().al_aire().is_some(),
                            connect_clicked => Entrada::Comando(Comando::Parar),
                        },
                        gtk::Button {
                            set_label: "Mostrar",
                            add_css_class: "suggested-action",
                            #[watch]
                            set_sensitive: model.controlador.estado().puede_mostrar(),
                            connect_clicked => Entrada::Comando(Comando::Mostrar),
                        },
                    },
                },
            },
        }
    }

    fn init(
        carpeta: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        relm4::set_global_css(include_str!("../../recursos/estilo.css"));
        gtk::IconTheme::for_display(&WidgetExt::display(&root))
            .add_resource_path("/local/jwmedia/icons");

        let entrada = sender.input_sender().clone();
        let emisor = Rc::new(move |id, evento| {
            entrada.emit(Entrada::Comando(Comando::Medio(id, evento)));
        });
        let entrada = sender.input_sender().clone();
        let pedir = entrada.clone();
        let soltar = entrada.clone();
        let explorador = Explorador::nuevo(
            move |ruta| {
                if let Some(medio) = Medio::nuevo(ruta) {
                    entrada.emit(Entrada::Comando(Comando::Seleccionar(medio)));
                }
            },
            move || pedir.emit(Entrada::ElegirCarpeta),
            move |ruta| soltar.emit(Entrada::AbrirCarpeta(ruta)),
        );
        let entrada = sender.input_sender().clone();
        let gestos = entrada.clone();
        let reproductor = Reproductor::nuevo(
            move || entrada.emit(Entrada::Cerrar(Origen::Reproductor)),
            move |gesto| gestos.emit(Entrada::Comando(Comando::EncuadrarAire(gesto))),
        );
        let entrada = sender.input_sender().clone();
        let previa = &Lienzo::nuevo(move |gesto| {
            entrada.emit(Entrada::Comando(Comando::EncuadrarPrevia(gesto)));
        });

        let entrada = sender.input_sender().clone();
        let ajustes = Ajustes::nuevo(&root, move |ajuste| entrada.emit(Entrada::Ajuste(ajuste)));
        let leida = Configuracion::leer(&configuracion::carpeta());
        let error_ajustes = leida.as_ref().err().cloned();

        let configuracion = leida.unwrap_or_default();

        let mut model = Self {
            controlador: Controlador::nuevo(emisor),
            explorador,
            reproductor,
            ventana: root.clone(),
            preguntando: false,
            ajustes,
            borrador: Borrador::de(&configuracion.reproductor),
            configuracion,
            imagen_fondo: None,
            copiando_fondo: false,
            error_ajustes,
        };
        // Primero la ventana: hace falta para evitar que se apague la pantalla.
        model.reproductor.abrir();
        model.aplicar_configuracion();
        en_otro_hilo(
            &sender,
            || configuracion::leer_fondo(&configuracion::carpeta()),
            Entrada::FondoLeido,
        );
        if let Some(carpeta) = carpeta {
            model.explorador.abrir(&carpeta);
        }
        let explorador = &model.explorador.raiz;
        let widgets = view_output!();

        let entrada = sender.input_sender().clone();
        root.connect_close_request(move |_| {
            entrada.emit(Entrada::Cerrar(Origen::Presentador));
            glib::Propagation::Stop
        });
        glib::timeout_add_local(Duration::from_millis(200), move || {
            sender.input(Entrada::Tic);
            glib::ControlFlow::Continue
        });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, entrada: Entrada, sender: ComponentSender<Self>) {
        match entrada {
            Entrada::Tic => (),
            Entrada::Comando(comando) => {
                self.controlador.ejecutar(comando);
                self.reproductor.dibujar(
                    self.controlador.estado().al_aire().is_some(),
                    self.controlador.paintable_aire(),
                    self.controlador.encuadre_aire(),
                );
                let al_aire = self.controlador.estado().al_aire();
                self.explorador
                    .marcar_al_aire(al_aire.map(|m| m.ruta.as_path()));
            }
            Entrada::ElegirCarpeta => {
                let ventana = relm4::main_application().active_window();
                gtk::FileDialog::builder()
                    .title("Abrir carpeta")
                    .build()
                    .select_folder(ventana.as_ref(), gio::Cancellable::NONE, move |carpeta| {
                        if let Some(ruta) = carpeta.ok().and_then(|c| c.path()) {
                            sender.input(Entrada::AbrirCarpeta(ruta));
                        }
                    });
            }
            Entrada::AbrirCarpeta(ruta) => self.explorador.abrir(&ruta),
            Entrada::TamanoReproductor(ancho, alto) => {
                self.reproductor.cambiar_tamano(ancho, alto);
            }
            Entrada::Cerrar(origen) => self.cerrar(origen, sender),
            Entrada::AbrirAjustes => {
                // Lo que se dejó sin fijar la vez anterior se descarta.
                if !self.ajustes.ventana.is_visible() {
                    self.borrador = Borrador::de(&self.configuracion.reproductor);
                    self.ajustes.cargar_texto(&self.borrador);
                    self.actualizar_ajustes();
                }
                self.ajustes.ventana.present();
            }
            Entrada::Ajuste(ajuste) => self.ajustar(ajuste, sender),
            Entrada::CopiarFondo(ruta) => {
                self.copiando_fondo = true;
                self.error_ajustes = None;
                self.aplicar_configuracion();
                en_otro_hilo(
                    &sender,
                    move || configuracion::cambiar_fondo(&configuracion::carpeta(), &ruta),
                    Entrada::FondoCopiado,
                );
            }
            Entrada::FondoLeido(leido) => {
                match leido {
                    // Si entretanto se eligió otra, vale la otra.
                    Ok(imagen) => self.imagen_fondo = self.imagen_fondo.take().or(imagen),
                    Err(error) => self.error_ajustes = Some(error),
                }
                self.aplicar_configuracion();
            }
            Entrada::FondoCopiado(copiado) => {
                self.copiando_fondo = false;
                match copiado {
                    Ok(imagen) => {
                        self.imagen_fondo = Some(imagen);
                        self.borrador.encuadre = Encuadre::de_fondo();
                        self.configuracion.reproductor.encuadre = self.borrador.encuadre;
                        self.configuracion.reproductor.fondo = TipoFondo::Imagen;
                        self.guardar_configuracion();
                    }
                    Err(error) => self.error_ajustes = Some(error),
                }
                self.aplicar_configuracion();
            }
            Entrada::CierreRespondido(cerrar) => {
                self.preguntando = false;
                if cerrar {
                    relm4::main_application().quit();
                }
            }
        }
    }
}
