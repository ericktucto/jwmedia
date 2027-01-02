//! Ventana que se comparte en Zoom: solo el contenido o, si no hay nada al aire, el
//! fondo elegido. El botón de minimizar aparece únicamente con el ratón encima.

use relm4::gtk::{self, gdk, glib, prelude::*};

use super::lienzo::{Fondo, Lienzo};
use crate::modelo::{Encuadre, Gesto};

pub struct Reproductor {
    ventana: gtk::Window,
    lienzo: Lienzo,
    al_aire: bool,
    /// El fondo tiene una imagen o texto, no solo un color.
    fondo_con_contenido: bool,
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

        // No se cierra sola: eso lo decide el Presentador para las dos ventanas.
        ventana.connect_close_request(move |_| {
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
            if lienzo.is_some_and(|l| l.se_mueve()) && !con_ctrl {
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
            al_aire: false,
            fondo_con_contenido: false,
            bloqueos: Vec::new(),
        }
    }

    pub fn abrir(&self) {
        self.ventana.present();
    }

    pub fn ventana(&self) -> &gtk::Window {
        &self.ventana
    }

    pub fn dibujar(
        &mut self,
        al_aire: bool,
        contenido: Option<gdk::Paintable>,
        encuadre: Encuadre,
    ) {
        self.al_aire = al_aire;
        self.mantener_pantalla();
        // Una imagen recién puesta al aire puede estar leyéndose todavía: hasta que
        // esté lista se queda lo que había.
        if al_aire && contenido.is_none() {
            return;
        }
        self.lienzo.mostrar(contenido, encuadre);
    }

    pub fn poner_fondo(&mut self, fondo: Fondo) {
        self.fondo_con_contenido = fondo.imagen.is_some() || !fondo.texto.is_empty();
        self.lienzo.poner_fondo(fondo);
        self.mantener_pantalla();
    }

    /// Evita que la pantalla se apague o se bloquee mientras haya algo que ver.
    fn mantener_pantalla(&mut self) {
        let mantener = self.al_aire || self.fondo_con_contenido;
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
                Some("Reproductor en uso"),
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
