//! Ventana de configuración. Los cambios se aplican al momento, salvo el encuadre de
//! la imagen y el texto: se preparan en la muestra y llegan al Reproductor al fijarlos.

use std::cell::Cell;
use std::rc::Rc;

use relm4::RelmWidgetExt;
use relm4::gtk::{self, gdk, gio, glib, prelude::*};

use super::editor::Editor;
use super::lienzo::{Fondo, Lienzo, PASO_BOTON};
use crate::configuracion::{Color, Reproductor, Texto, TipoFondo, Tramo};
use crate::modelo::{Encuadre, Gesto};

#[derive(Debug)]
pub enum Ajuste {
    Fondo(TipoFondo),
    Color(Color),
    ElegirImagen,
    /// Zoom o desplazamiento de la imagen en la muestra.
    Encuadrar(Gesto),
    MostrarTexto(bool),
    Escribir(Vec<Tramo>),
    /// Pasa el borrador al Reproductor.
    Fijar,
}

/// Lo que se ve en la muestra y quizá no se ha fijado.
#[derive(Clone, Debug, PartialEq)]
pub struct Borrador {
    pub encuadre: Encuadre,
    pub texto: Texto,
}

impl Borrador {
    pub fn de(guardado: &Reproductor) -> Self {
        Self {
            encuadre: guardado.encuadre,
            texto: guardado.texto.clone(),
        }
    }
}

pub struct Ajustes {
    pub ventana: gtk::Window,
    con_color: gtk::CheckButton,
    con_imagen: gtk::CheckButton,
    color: gtk::ColorDialogButton,
    elegir: gtk::Button,
    muestra: Lienzo,
    controles: gtk::Box,
    alejar: gtk::Button,
    porcentaje: gtk::Label,
    ajustar: gtk::Button,
    con_texto: gtk::CheckButton,
    editor: Editor,
    sin_fijar: gtk::Label,
    fijar: gtk::Button,
    /// Hay cambios sin fijar.
    pendiente: Rc<Cell<bool>>,
    error: gtk::Label,
    /// Mientras la app pone los valores, los controles no avisan.
    actualizando: Rc<Cell<bool>>,
}

impl Ajustes {
    pub fn nuevo(
        principal: &impl IsA<gtk::Window>,
        al_ajustar: impl Fn(Ajuste) + Clone + 'static,
    ) -> Self {
        let actualizando = Rc::new(Cell::new(false));
        let avisar = {
            let actualizando = actualizando.clone();
            move |ajuste| {
                if !actualizando.get() {
                    al_ajustar(ajuste);
                }
            }
        };

        let titulo = gtk::Label::builder()
            .label("Fondo del Reproductor")
            .xalign(0.0)
            .css_classes(["heading"])
            .build();
        let explicacion = gtk::Label::builder()
            .label("Lo que se ve cuando no hay nada al aire.")
            .xalign(0.0)
            .css_classes(["dim-label"])
            .build();

        let muestra = Lienzo::nuevo({
            let avisar = avisar.clone();
            move |gesto| avisar(Ajuste::Encuadrar(gesto))
        });
        muestra.set_size_request(384, 216);
        let marco = gtk::AspectFrame::builder()
            .ratio(16.0 / 9.0)
            .obey_child(false)
            .child(&muestra)
            .build();

        let alejar = gtk::Button::from_icon_name("zoom-out-symbolic");
        alejar.set_tooltip_text(Some("Alejar"));
        let acercar = gtk::Button::from_icon_name("zoom-in-symbolic");
        acercar.set_tooltip_text(Some("Acercar"));
        for (boton, factor) in [(&alejar, 1.0 / PASO_BOTON), (&acercar, PASO_BOTON)] {
            let muestra = muestra.clone();
            boton.connect_clicked(move |_| muestra.acercar(factor));
        }
        let porcentaje = gtk::Label::builder()
            .width_chars(6)
            .css_classes(["numeric"])
            .build();
        let ajustar = gtk::Button::with_label("Ajustar");
        ajustar.set_tooltip_text(Some("Ver la imagen entera (clic derecho)"));
        ajustar.connect_clicked({
            let avisar = avisar.clone();
            move |_| avisar(Ajuste::Encuadrar(Gesto::Restablecer))
        });
        let fijar = gtk::Button::builder()
            .label("Fijar")
            .tooltip_text("Pasar lo que se ve en la muestra al Reproductor")
            .css_classes(["suggested-action"])
            .build();
        fijar.connect_clicked({
            let avisar = avisar.clone();
            move |_| avisar(Ajuste::Fijar)
        });
        let sin_fijar = gtk::Label::builder()
            .hexpand(true)
            .xalign(0.0)
            .css_classes(["dim-label"])
            .build();
        let fila_fijar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        fila_fijar.append(&sin_fijar);
        fila_fijar.append(&fijar);

        let con_texto = gtk::CheckButton::with_label("Mostrar texto");
        con_texto.connect_toggled({
            let avisar = avisar.clone();
            move |casilla| avisar(Ajuste::MostrarTexto(casilla.is_active()))
        });
        let editor = Editor::nuevo({
            let avisar = avisar.clone();
            move |tramos| avisar(Ajuste::Escribir(tramos))
        });
        let controles = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        controles.set_tooltip_text(Some(
            "La rueda acerca y aleja la imagen, y se mueve arrastrándola",
        ));
        controles.append(&alejar);
        controles.append(&porcentaje);
        controles.append(&acercar);
        controles.append(&ajustar);

        let con_color = gtk::CheckButton::with_label("Solo color");
        let con_imagen = gtk::CheckButton::with_label("Imagen");
        con_imagen.set_group(Some(&con_color));
        for (boton, tipo) in [
            (&con_color, TipoFondo::Color),
            (&con_imagen, TipoFondo::Imagen),
        ] {
            let avisar = avisar.clone();
            boton.set_hexpand(true);
            boton.connect_toggled(move |boton| {
                if boton.is_active() {
                    avisar(Ajuste::Fondo(tipo));
                }
            });
        }

        let dialogo = gtk::ColorDialog::builder()
            .title("Color de fondo")
            .with_alpha(false)
            .build();
        let color = gtk::ColorDialogButton::new(Some(dialogo));
        color.set_tooltip_text(Some(
            "Con una imagen, es el color de los bordes que deje libres",
        ));
        color.connect_rgba_notify({
            let avisar = avisar.clone();
            move |boton| avisar(Ajuste::Color(a_color(&boton.rgba())))
        });
        let elegir = gtk::Button::with_label("Elegir imagen…");
        elegir.connect_clicked({
            let avisar = avisar.clone();
            move |_| avisar(Ajuste::ElegirImagen)
        });

        let fila_color = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        fila_color.append(&con_color);
        fila_color.append(&color);
        let fila_imagen = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        fila_imagen.append(&con_imagen);
        fila_imagen.append(&elegir);

        let error = gtk::Label::builder()
            .wrap(true)
            .max_width_chars(40)
            .xalign(0.0)
            .visible(false)
            .css_classes(["error"])
            .build();

        let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
        caja.set_margin_all(16);
        caja.append(&titulo);
        caja.append(&explicacion);
        caja.append(&marco);
        caja.append(&controles);
        caja.append(&fila_color);
        caja.append(&fila_imagen);
        caja.append(&con_texto);
        caja.append(&editor.raiz);
        caja.append(&error);
        caja.append(&fila_fijar);

        let barra = gtk::HeaderBar::builder()
            .decoration_layout(":close")
            .build();
        let ventana = gtk::Window::builder()
            .title("Configuración")
            .transient_for(principal)
            .titlebar(&barra)
            .resizable(false)
            .child(&caja)
            .build();
        let pendiente = Rc::new(Cell::new(false));
        ventana.connect_close_request({
            let pendiente = pendiente.clone();
            move |ventana| {
                if pendiente.get() {
                    preguntar_si_fijar(ventana, avisar.clone());
                } else {
                    ventana.set_visible(false);
                }
                glib::Propagation::Stop
            }
        });
        let teclas = gtk::ShortcutController::new();
        teclas.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Escape"),
            Some(gtk::NamedAction::new("window.close")),
        ));
        ventana.add_controller(teclas);

        Self {
            ventana,
            con_color,
            con_imagen,
            color,
            elegir,
            muestra,
            controles,
            alejar,
            porcentaje,
            ajustar,
            con_texto,
            editor,
            sin_fijar,
            fijar,
            pendiente,
            error,
            actualizando,
        }
    }

    /// Pone en el editor el texto del borrador. Al escribir no hace falta: ya lo tiene.
    pub fn cargar_texto(&self, borrador: &Borrador) {
        self.editor.cargar(&borrador.texto.tramos);
    }

    /// `ocupado` indica que se está copiando una imagen.
    pub fn actualizar(
        &self,
        guardado: &Reproductor,
        imagen: Option<&gdk::Texture>,
        borrador: &Borrador,
        ocupado: bool,
        error: Option<&str>,
    ) {
        self.actualizando.set(true);
        let usa_imagen = guardado.fondo == TipoFondo::Imagen && imagen.is_some();
        self.con_imagen.set_active(usa_imagen);
        self.con_color.set_active(!usa_imagen);
        self.con_imagen.set_sensitive(imagen.is_some());
        self.elegir.set_sensitive(!ocupado);
        if a_color(&self.color.rgba()) != guardado.color {
            self.color.set_rgba(&a_rgba(guardado.color));
        }
        self.error.set_visible(error.is_some());
        self.error.set_label(error.unwrap_or_default());

        let encuadre = borrador.encuadre;
        self.controles.set_sensitive(usa_imagen);
        self.alejar.set_sensitive(encuadre.puede_alejar());
        self.ajustar.set_sensitive(encuadre != Encuadre::de_fondo());
        self.porcentaje
            .set_label(&format!("{:.0} %", encuadre.zoom() * 100.0));
        self.con_texto.set_active(borrador.texto.mostrar);
        self.editor.raiz.set_visible(borrador.texto.mostrar);
        self.editor.poner_color_de_fondo(guardado.color);

        let pendiente = *borrador != Borrador::de(guardado);
        self.pendiente.set(pendiente);
        self.fijar.set_sensitive(pendiente);
        self.sin_fijar
            .set_label(if pendiente { "Cambios sin fijar" } else { "" });
        self.muestra.poner_fondo(fondo(guardado, borrador, imagen));
        // Sin contenido, el encuadre solo le dice al lienzo si se puede arrastrar.
        let arrastrable = if usa_imagen {
            encuadre
        } else {
            Encuadre::default()
        };
        self.muestra.mostrar(None, arrastrable);
        self.actualizando.set(false);
    }
}

/// Al cerrar con cambios sin fijar, para no perder lo escrito.
fn preguntar_si_fijar(ventana: &gtk::Window, avisar: impl Fn(Ajuste) + 'static) {
    let dialogo = gtk::AlertDialog::builder()
        .modal(true)
        .message("¿Fijar los cambios?")
        .detail("Lo que ves en la muestra todavía no está en el Reproductor.")
        .buttons(["Seguir editando", "Descartar", "Fijar"])
        .default_button(2)
        .cancel_button(0)
        .build();
    let configuracion = ventana.clone();
    dialogo.choose(Some(ventana), gio::Cancellable::NONE, move |boton| {
        if boton == Ok(2) {
            avisar(Ajuste::Fijar);
        }
        // Lo que no se fija se descarta al volver a abrirla.
        if matches!(boton, Ok(1 | 2)) {
            configuracion.set_visible(false);
        }
    });
}

/// Lo que debe dibujarse. Si falta la imagen, queda el color.
pub fn fondo(guardado: &Reproductor, borrador: &Borrador, imagen: Option<&gdk::Texture>) -> Fondo {
    Fondo {
        color: a_rgba(guardado.color),
        imagen: imagen
            .filter(|_| guardado.fondo == TipoFondo::Imagen)
            .cloned(),
        encuadre: borrador.encuadre,
        texto: if borrador.texto.mostrar {
            borrador.texto.tramos.clone()
        } else {
            Vec::new()
        },
    }
}

pub fn a_color(rgba: &gdk::RGBA) -> Color {
    Color([rgba.red(), rgba.green(), rgba.blue()].map(|c| (c * 255.0).round() as u8))
}

pub fn a_rgba(color: Color) -> gdk::RGBA {
    let [r, g, b] = color.0.map(|c| f32::from(c) / 255.0);
    gdk::RGBA::new(r, g, b, 1.0)
}
