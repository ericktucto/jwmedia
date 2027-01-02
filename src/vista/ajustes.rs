//! Ventana de configuración. Los cambios se aplican al momento, salvo el encuadre de
//! la imagen: se prepara en la muestra y llega al Reproductor al fijarlo.

use std::cell::Cell;
use std::rc::Rc;

use relm4::RelmWidgetExt;
use relm4::gtk::{self, gdk, prelude::*};

use super::lienzo::{Fondo, Lienzo, PASO_BOTON};
use crate::configuracion::{Color, Reproductor, TipoFondo};
use crate::modelo::{Encuadre, Gesto};

#[derive(Debug)]
pub enum Ajuste {
    Fondo(TipoFondo),
    Color(Color),
    ElegirImagen,
    /// Zoom o desplazamiento de la imagen en la muestra.
    Encuadrar(Gesto),
    FijarEncuadre,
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
    fijar: gtk::Button,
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
            .tooltip_text("Usar este encuadre en el Reproductor")
            .hexpand(true)
            .halign(gtk::Align::End)
            .css_classes(["suggested-action"])
            .build();
        fijar.connect_clicked({
            let avisar = avisar.clone();
            move |_| avisar(Ajuste::FijarEncuadre)
        });
        let controles = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        controles.set_tooltip_text(Some(
            "La rueda acerca y aleja la imagen; con zoom, se mueve arrastrándola",
        ));
        controles.append(&alejar);
        controles.append(&porcentaje);
        controles.append(&acercar);
        controles.append(&ajustar);
        controles.append(&fijar);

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
        elegir.connect_clicked(move |_| avisar(Ajuste::ElegirImagen));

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
        caja.append(&error);

        let barra = gtk::HeaderBar::builder()
            .decoration_layout(":close")
            .build();
        let ventana = gtk::Window::builder()
            .title("Configuración")
            .transient_for(principal)
            .titlebar(&barra)
            .resizable(false)
            .hide_on_close(true)
            .child(&caja)
            .build();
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
            fijar,
            error,
            actualizando,
        }
    }

    /// `encuadre` es el de la muestra, que puede estar sin fijar. `ocupado` indica que
    /// se está copiando una imagen.
    pub fn actualizar(
        &self,
        guardado: &Reproductor,
        imagen: Option<&gdk::Texture>,
        encuadre: Encuadre,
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

        let ampliado = encuadre.zoom() > 1.0;
        self.controles.set_sensitive(usa_imagen);
        self.alejar.set_sensitive(ampliado);
        self.ajustar.set_sensitive(ampliado);
        self.porcentaje
            .set_label(&format!("{:.0} %", encuadre.zoom() * 100.0));
        self.fijar.set_sensitive(encuadre != guardado.encuadre);
        self.muestra.poner_fondo(Fondo {
            encuadre,
            ..fondo(guardado, imagen)
        });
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

/// Lo que debe dibujarse según lo guardado. Si falta la imagen, queda el color.
pub fn fondo(guardado: &Reproductor, imagen: Option<&gdk::Texture>) -> Fondo {
    Fondo {
        color: a_rgba(guardado.color),
        imagen: imagen
            .filter(|_| guardado.fondo == TipoFondo::Imagen)
            .cloned(),
        encuadre: guardado.encuadre,
    }
}

fn a_color(rgba: &gdk::RGBA) -> Color {
    Color([rgba.red(), rgba.green(), rgba.blue()].map(|c| (c * 255.0).round() as u8))
}

fn a_rgba(color: Color) -> gdk::RGBA {
    let [r, g, b] = color.0.map(|c| f32::from(c) / 255.0);
    gdk::RGBA::new(r, g, b, 1.0)
}
