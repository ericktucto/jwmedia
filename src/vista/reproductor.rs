//! Ventana que se comparte en Zoom: solo contenido sobre fondo negro. El botón de
//! minimizar aparece únicamente con el ratón encima.

use relm4::gtk::{self, gdk, glib, prelude::*};

use super::lienzo::Lienzo;
use crate::modelo::{Encuadre, Gesto};

pub struct Reproductor {
    ventana: gtk::Window,
    lienzo: Lienzo,
    /// Bloqueos vigentes del apagado de la pantalla.
    bloqueos: Vec<u32>,
}

impl Reproductor {
    pub fn nuevo(al_cerrar: impl Fn() + 'static, al_gesto: impl Fn(Gesto) + 'static) -> Self {
        let lienzo = Lienzo::nuevo(al_gesto);
        let minimizar = gtk::Button::builder()
            .icon_name("window-minimize-symbolic")
            .tooltip_text("Minimizar")
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .margin_top(8)
            .margin_end(8)
            .focusable(false)
            .visible(false)
            .css_classes(["osd", "circular"])
            .build();
        let capas = gtk::Overlay::builder().child(&lienzo).build();
        capas.add_overlay(&minimizar);

        // Sin barra de título: así el contenido es 16:9 exacto y Zoom no la muestra.
        let ventana = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("JW Media - Reproductor")
            .default_width(960)
            .default_height(540)
            .decorated(false)
            .child(&capas)
            .build();
        ventana.add_css_class("reproductor");

        ventana.connect_close_request(move |ventana| {
            ventana.set_visible(false);
            al_cerrar();
            glib::Propagation::Stop
        });

        minimizar.connect_clicked(glib::clone!(
            #[weak]
            ventana,
            #[weak]
            minimizar,
            move |_| {
                // Al restaurar la ventana, el ratón puede ya no estar encima.
                minimizar.set_visible(false);
                ventana.minimize();
            }
        ));
        let raton = gtk::EventControllerMotion::new();
        raton.connect_contains_pointer_notify(move |raton| {
            minimizar.set_visible(raton.contains_pointer());
        });
        capas.add_controller(raton);

        // Como no hay barra de título, se mueve arrastrando el contenido.
        // Con zoom, arrastrar mueve la imagen; para mover la ventana se añade Ctrl.
        let clic = gtk::GestureClick::builder()
            .button(gdk::BUTTON_PRIMARY)
            .build();
        clic.connect_pressed(|gesto, _, x, y| {
            let lienzo = gesto.widget().and_downcast::<Lienzo>();
            let con_ctrl = gesto
                .current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK);
            if lienzo.is_some_and(|l| l.ampliado()) && !con_ctrl {
                return;
            }
            // Para que el mismo arrastre no mueva también la imagen.
            gesto.set_state(gtk::EventSequenceState::Claimed);
            let superficie = gesto
                .widget()
                .and_then(|w| w.native())
                .and_then(|n| n.surface())
                .and_downcast::<gdk::Toplevel>();
            if let (Some(superficie), Some(raton)) = (superficie, gesto.current_event_device()) {
                let hora = gesto.current_event_time();
                superficie.begin_move(&raton, gdk::BUTTON_PRIMARY as i32, x, y, hora);
            }
        });
        // En el lienzo y no en la ventana, para no estorbar al botón.
        lienzo.add_controller(clic);

        Self {
            ventana,
            lienzo,
            bloqueos: Vec::new(),
        }
    }

    pub fn abrir(&self) {
        if !self.ventana.is_visible() {
            self.ventana.present();
        }
    }

    pub fn dibujar(&self, contenido: Option<gdk::Paintable>, encuadre: Encuadre) {
        self.lienzo.mostrar(contenido, encuadre);
    }

    /// Con `true`, la pantalla no se apaga ni se bloquea hasta que se pase `false`.
    pub fn mantener_pantalla(&mut self, mantener: bool) {
        if mantener != self.bloqueos.is_empty() {
            return;
        }
        let app = relm4::main_application();
        if !mantener {
            for bloqueo in self.bloqueos.drain(..) {
                app.uninhibit(bloqueo);
            }
            return;
        }
        // Se pide por dos vías. Sin ventana lo atiende el escritorio (KDE, GNOME),
        // aunque el Reproductor no esté a la vista. Con ventana lo atiende el
        // compositor, que es lo único que hay en otros, como Hyprland.
        for ventana in [None, Some(&self.ventana)] {
            let bloqueo = app.inhibit(
                ventana,
                gtk::ApplicationInhibitFlags::IDLE,
                Some("Presentación al aire"),
            );
            // Cero significa que esa vía no está disponible.
            if bloqueo != 0 {
                self.bloqueos.push(bloqueo);
            }
        }
    }

    pub fn cambiar_tamano(&self, ancho: i32, alto: i32) {
        self.ventana.set_default_size(ancho, alto);
    }
}
