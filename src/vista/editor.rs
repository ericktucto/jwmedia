//! Editor del texto del fondo. El formato se aplica a lo seleccionado o, si no hay
//! selección, a lo que se escriba después. Cada letra lleva una sola etiqueta, que
//! corresponde a un `Formato` completo.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, glib, pango, prelude::*};

use super::ajustes::{a_color, a_rgba};
use super::texto::etiqueta;
use crate::configuracion::{Color, Formato, TAMANOS, Tramo};

/// La muestra mide 384 de ancho y el texto se compone para 960: con esta escala, las
/// letras se ven aquí del mismo tamaño que en la muestra.
const ESCALA: f64 = 0.4;

pub struct Editor {
    pub raiz: gtk::Box,
    partes: Rc<Partes>,
}

struct Partes {
    vista: gtk::TextView,
    buffer: gtk::TextBuffer,
    fuente: gtk::FontDialogButton,
    tamano: gtk::SpinButton,
    color: gtk::ColorDialogButton,
    negrita: gtk::ToggleButton,
    cursiva: gtk::ToggleButton,
    subrayado: gtk::ToggleButton,
    estilo: gtk::CssProvider,
    /// Formato de lo próximo que se escriba.
    actual: RefCell<Formato>,
    etiquetas: RefCell<Vec<(Formato, gtk::TextTag)>>,
    /// Última selección atendida, para no perder el formato elegido al volver a
    /// pulsar en el mismo sitio.
    seleccion: Cell<(i32, i32)>,
    /// La app está poniendo valores: no son cambios de quien escribe.
    cargando: Cell<bool>,
    aviso_pendiente: Cell<bool>,
    al_cambiar: Box<dyn Fn(Vec<Tramo>)>,
}

impl Editor {
    pub fn nuevo(al_cambiar: impl Fn(Vec<Tramo>) + 'static) -> Self {
        let fuente = gtk::FontDialogButton::builder()
            .dialog(&gtk::FontDialog::builder().title("Tipografía").build())
            .level(gtk::FontLevel::Family)
            .use_font(false)
            .use_size(false)
            .hexpand(true)
            .tooltip_text("Tipografía")
            .build();
        let (menor, mayor) = (f64::from(*TAMANOS.start()), f64::from(*TAMANOS.end()));
        let tamano = gtk::SpinButton::with_range(menor, mayor, 2.0);
        tamano.set_tooltip_text(Some("Tamaño"));
        let color = gtk::ColorDialogButton::new(Some(
            gtk::ColorDialog::builder()
                .title("Color del texto")
                .with_alpha(false)
                .build(),
        ));
        color.set_tooltip_text(Some("Color del texto"));

        let alternar = |letra: &str, ayuda: &str| {
            let etiqueta = gtk::Label::builder().label(letra).use_markup(true).build();
            gtk::ToggleButton::builder()
                .child(&etiqueta)
                .tooltip_text(ayuda)
                // Para no sacar el cursor del texto.
                .focus_on_click(false)
                .build()
        };
        let negrita = alternar("<b>N</b>", "Negrita (Ctrl+B)");
        let cursiva = alternar("<i>K</i>", "Cursiva (Ctrl+I)");
        let subrayado = alternar("<u>S</u>", "Subrayado (Ctrl+U)");
        let estilos = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        estilos.add_css_class("linked");
        estilos.append(&negrita);
        estilos.append(&cursiva);
        estilos.append(&subrayado);

        let fila_fuente = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        fila_fuente.append(&fuente);
        fila_fuente.append(&tamano);
        let fila_estilo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        fila_estilo.append(&estilos);
        fila_estilo.append(&color);

        let vista = gtk::TextView::builder()
            .justification(gtk::Justification::Center)
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(16)
            .right_margin(16)
            .css_classes(["editor-texto"])
            .build();
        let marco = gtk::ScrolledWindow::builder()
            .child(&vista)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .height_request(120)
            .has_frame(true)
            .build();

        let raiz = gtk::Box::new(gtk::Orientation::Vertical, 8);
        raiz.append(&fila_fuente);
        raiz.append(&fila_estilo);
        raiz.append(&marco);

        let estilo = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&vista),
            &estilo,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        let partes = Rc::new(Partes {
            buffer: vista.buffer(),
            vista,
            fuente,
            tamano,
            color,
            negrita,
            cursiva,
            subrayado,
            estilo,
            actual: RefCell::default(),
            etiquetas: RefCell::default(),
            seleccion: Cell::default(),
            cargando: Cell::default(),
            aviso_pendiente: Cell::default(),
            al_cambiar: Box::new(al_cambiar),
        });
        partes.conectar_texto();
        partes.conectar_controles();
        partes.mostrar_formato();
        Self { raiz, partes }
    }

    /// Reemplaza todo el texto.
    pub fn cargar(&self, tramos: &[Tramo]) {
        let partes = &self.partes;
        let buffer = &partes.buffer;
        partes.cargando.set(true);
        // Para que Deshacer no vuelva al texto anterior.
        buffer.begin_irreversible_action();
        buffer.set_text("");
        for tramo in tramos {
            partes.actual.replace(tramo.formato.clone());
            buffer.insert(&mut buffer.end_iter(), &tramo.texto);
        }
        buffer.end_irreversible_action();
        if tramos.is_empty() {
            partes.actual.take();
        }
        buffer.place_cursor(&buffer.end_iter());
        partes.cargando.set(false);
        partes.mostrar_formato();
    }

    /// Color sobre el que se escribe, igual al del fondo.
    pub fn poner_color_de_fondo(&self, color: Color) {
        let [r, g, b] = color.0.map(u32::from);
        let cursor = if r * 299 + g * 587 + b * 114 > 128_000 {
            "black"
        } else {
            "white"
        };
        self.partes.estilo.load_from_string(&format!(
            ".editor-texto, .editor-texto text {{ background: {color}; caret-color: {cursor}; }}
             .editor-texto text selection {{ background: #3584e4; color: white; }}"
        ));
    }
}

impl Partes {
    fn conectar_texto(self: &Rc<Self>) {
        // Después del propio GTK: el texto ya está puesto y falta darle formato.
        self.buffer.connect_closure(
            "insert-text",
            true,
            glib::closure_local!(
                #[weak(rename_to = partes)]
                self,
                move |buffer: gtk::TextBuffer, fin: gtk::TextIter, texto: &str, _bytes: i32| {
                    let mut inicio = fin;
                    inicio.backward_chars(texto.chars().count() as i32);
                    let etiqueta = partes.etiqueta(&partes.actual.borrow());
                    buffer.apply_tag(&etiqueta, &inicio, &fin);
                }
            ),
        );
        // Una etiqueta reemplaza a la que hubiera, también al pegar texto con formato.
        self.buffer.connect_apply_tag(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |buffer, nueva, inicio, fin| {
                for (_, etiqueta) in partes.etiquetas.borrow().iter() {
                    if etiqueta != nueva {
                        buffer.remove_tag(etiqueta, inicio, fin);
                    }
                }
                partes.avisar();
            }
        ));
        self.buffer.connect_changed(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |_| partes.avisar()
        ));
        self.buffer.connect_mark_set(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |_, _, marca| {
                let nombre = marca.name();
                if matches!(nombre.as_deref(), Some("insert" | "selection_bound")) {
                    partes.seguir_cursor();
                }
            }
        ));
    }

    fn conectar_controles(self: &Rc<Self>) {
        self.fuente.connect_font_desc_notify(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |boton| {
                let familia = boton.font_desc().and_then(|d| d.family());
                if let Some(familia) = familia {
                    partes.cambiar(|f| f.fuente = familia.to_string());
                    partes.vista.grab_focus();
                }
            }
        ));
        self.color.connect_rgba_notify(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |boton| {
                let color = a_color(&boton.rgba());
                partes.cambiar(|f| f.color = color);
                partes.vista.grab_focus();
            }
        ));
        self.tamano.connect_value_changed(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |numero| {
                let tamano = numero.value_as_int() as u32;
                partes.cambiar(|f| f.tamano = tamano);
            }
        ));
        self.tamano.connect_activate(glib::clone!(
            #[weak(rename_to = partes)]
            self,
            move |_| {
                partes.vista.grab_focus();
            }
        ));

        let atajos = gtk::ShortcutController::new();
        type Poner = fn(&mut Formato, bool);
        let botones: [(&gtk::ToggleButton, &str, Poner); 3] = [
            (&self.negrita, "<Control>b", |f, si| f.negrita = si),
            (&self.cursiva, "<Control>i", |f, si| f.cursiva = si),
            (&self.subrayado, "<Control>u", |f, si| f.subrayado = si),
        ];
        for (boton, tecla, poner) in botones {
            boton.connect_toggled(glib::clone!(
                #[weak(rename_to = partes)]
                self,
                move |boton| partes.cambiar(|f| poner(f, boton.is_active()))
            ));
            let accion = gtk::CallbackAction::new(glib::clone!(
                #[weak]
                boton,
                #[upgrade_or]
                glib::Propagation::Proceed,
                move |_, _| {
                    boton.set_active(!boton.is_active());
                    glib::Propagation::Stop
                }
            ));
            atajos.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(tecla),
                Some(accion),
            ));
        }
        self.vista.add_controller(atajos);
    }

    /// Cambia el formato de lo seleccionado y de lo próximo que se escriba.
    fn cambiar(&self, cambio: impl Fn(&mut Formato)) {
        if self.cargando.get() {
            return;
        }
        cambio(&mut self.actual.borrow_mut());
        if let Some((inicio, fin)) = self.buffer.selection_bounds() {
            for (desde, hasta, mut formato) in self.partes_entre(&inicio, &fin) {
                cambio(&mut formato);
                let etiqueta = self.etiqueta(&formato);
                self.buffer.apply_tag(
                    &etiqueta,
                    &self.buffer.iter_at_offset(desde),
                    &self.buffer.iter_at_offset(hasta),
                );
            }
        }
    }

    /// Al mover el cursor, los controles muestran el formato de ese lugar.
    fn seguir_cursor(&self) {
        let (inicio, hay_seleccion) = match self.buffer.selection_bounds() {
            Some((inicio, _)) => (inicio, true),
            None => (self.buffer.iter_at_mark(&self.buffer.get_insert()), false),
        };
        let fin = self.buffer.iter_at_mark(&self.buffer.selection_bound());
        let lugar = (
            self.buffer.iter_at_mark(&self.buffer.get_insert()).offset(),
            fin.offset(),
        );
        if self.seleccion.replace(lugar) == lugar || self.cargando.get() {
            return;
        }
        let mut letra = inicio;
        // Sin selección se sigue escribiendo con el formato de la letra anterior.
        if !hay_seleccion {
            letra.backward_char();
        }
        if let Some(formato) = self.formato_en(&letra) {
            self.actual.replace(formato);
            self.mostrar_formato();
        }
    }

    fn mostrar_formato(&self) {
        let formato = self.actual.borrow().clone();
        let antes = self.cargando.replace(true);
        let mut fuente = pango::FontDescription::new();
        fuente.set_family(&formato.fuente);
        self.fuente.set_font_desc(&fuente);
        self.tamano.set_value(f64::from(formato.tamano));
        self.color.set_rgba(&a_rgba(formato.color));
        self.negrita.set_active(formato.negrita);
        self.cursiva.set_active(formato.cursiva);
        self.subrayado.set_active(formato.subrayado);
        self.cargando.set(antes);
    }

    fn etiqueta(&self, formato: &Formato) -> gtk::TextTag {
        let mut etiquetas = self.etiquetas.borrow_mut();
        if let Some((_, etiqueta)) = etiquetas.iter().find(|(f, _)| f == formato) {
            return etiqueta.clone();
        }
        let nueva = etiqueta(formato, ESCALA);
        self.buffer.tag_table().add(&nueva);
        etiquetas.push((formato.clone(), nueva.clone()));
        nueva
    }

    fn formato_en(&self, lugar: &gtk::TextIter) -> Option<Formato> {
        let etiquetas = self.etiquetas.borrow();
        let (formato, _) = etiquetas.iter().find(|(_, e)| lugar.has_tag(e))?;
        Some(formato.clone())
    }

    /// Divide el texto donde cambia el formato. Las posiciones van en letras.
    fn partes_entre(
        &self,
        inicio: &gtk::TextIter,
        fin: &gtk::TextIter,
    ) -> Vec<(i32, i32, Formato)> {
        let mut partes = Vec::new();
        let mut desde = *inicio;
        while desde < *fin {
            let mut hasta = desde;
            if !hasta.forward_to_tag_toggle(None::<&gtk::TextTag>) || hasta > *fin {
                hasta = *fin;
            }
            let formato = self.formato_en(&desde).unwrap_or_default();
            partes.push((desde.offset(), hasta.offset(), formato));
            desde = hasta;
        }
        partes
    }

    /// Avisa una sola vez aunque una acción produzca varios cambios seguidos.
    fn avisar(self: &Rc<Self>) {
        if self.cargando.get() || self.aviso_pendiente.replace(true) {
            return;
        }
        let partes = self.clone();
        glib::idle_add_local_full(glib::Priority::DEFAULT, move || {
            partes.aviso_pendiente.set(false);
            (partes.al_cambiar)(partes.tramos());
            glib::ControlFlow::Break
        });
    }

    fn tramos(&self) -> Vec<Tramo> {
        let (inicio, fin) = self.buffer.bounds();
        let mut tramos: Vec<Tramo> = Vec::new();
        for (desde, hasta, formato) in self.partes_entre(&inicio, &fin) {
            let (desde, hasta) = (
                self.buffer.iter_at_offset(desde),
                self.buffer.iter_at_offset(hasta),
            );
            let texto = self.buffer.text(&desde, &hasta, true);
            match tramos.last_mut() {
                Some(anterior) if anterior.formato == formato => anterior.texto.push_str(&texto),
                _ => tramos.push(Tramo {
                    texto: texto.into(),
                    formato,
                }),
            }
        }
        tramos
    }
}
