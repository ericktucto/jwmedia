//! Superficie negra que dibuja una imagen o un video con su encuadre, y convierte
//! la rueda y los botones del ratón en gestos. Si se le pone un fondo, lo muestra
//! cuando no hay contenido, y el contenido que se quita se desvanece sobre él.

use std::cell::Cell;

use relm4::gtk::subclass::prelude::*;
use relm4::gtk::{self, gdk, glib, graphene, gsk, prelude::*};

use super::texto;
use crate::configuracion::Tramo;
use crate::modelo::{Encuadre, Gesto};

/// Aumento por cada paso de la rueda.
const PASO: f64 = 1.15;
/// Aumento de cada pulsación de los botones de zoom.
pub const PASO_BOTON: f64 = 1.25;
/// Píxeles de panel táctil que equivalen a un paso de la rueda.
const PIXELES_POR_PASO: f64 = 30.0;
/// Duración del desvanecimiento, en microsegundos.
const DESVANECER: f64 = 500_000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Fondo {
    /// Se ve alrededor de la imagen, o solo si no hay imagen.
    pub color: gdk::RGBA,
    pub imagen: Option<gdk::Texture>,
    pub encuadre: Encuadre,
    /// Va centrado, encima de la imagen.
    pub texto: Vec<Tramo>,
}

mod imp {
    use std::cell::{OnceCell, RefCell};

    use super::*;

    #[derive(Default)]
    pub struct Lienzo {
        pub contenido: RefCell<Option<(gdk::Paintable, Vec<glib::SignalHandlerId>)>>,
        pub encuadre: Cell<Encuadre>,
        pub raton: Cell<(f64, f64)>,
        pub arrastrado: Cell<(f64, f64)>,
        pub al_gesto: OnceCell<Box<dyn Fn(Gesto)>>,
        pub fondo: RefCell<Option<Fondo>>,
        /// Antes del contenido actual se veía el fondo.
        pub desde_fondo: Cell<bool>,
        /// El contenido tal como se dibujó la última vez. Un video se vacía en
        /// cuanto se detiene, así que para desvanecerlo hay que tenerlo guardado.
        pub ultimo: RefCell<Option<gsk::RenderNode>>,
        /// Contenido que se está desvaneciendo, con su opacidad.
        pub saliente: RefCell<Option<(gsk::RenderNode, f64)>>,
        pub animacion: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Lienzo {
        const NAME: &'static str = "JwLienzo";
        type Type = super::Lienzo;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Lienzo {
        fn dispose(&self) {
            self.obj().soltar_contenido();
            self.obj().cortar_desvanecido();
        }
    }

    impl WidgetImpl for Lienzo {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let nodo = self.nodo_del_contenido();
            // Un video tarda un poco en dar su primer cuadro; mientras tanto se
            // mantiene el fondo, para que no haya un parpadeo negro.
            let hay_contenido = self.contenido.borrow().is_some();
            if nodo.is_none() && (!hay_contenido || self.desde_fondo.get()) {
                self.dibujar_fondo(snapshot);
            }
            if let Some(nodo) = &nodo {
                snapshot.append_node(nodo);
            }
            self.ultimo.replace(nodo);
            if let Some((nodo, opacidad)) = self.saliente.borrow().as_ref() {
                snapshot.push_opacity(*opacidad);
                snapshot.append_node(nodo);
                snapshot.pop();
            }
        }
    }

    impl Lienzo {
        fn zona(&self) -> graphene::Rect {
            let (ancho, alto) = self.obj().area();
            graphene::Rect::new(0.0, 0.0, ancho as f32, alto as f32)
        }

        fn dibujar_fondo(&self, snapshot: &gtk::Snapshot) {
            if let Some(fondo) = self.fondo.borrow().as_ref() {
                snapshot.append_color(&fondo.color, &self.zona());
                if let Some(imagen) = &fondo.imagen {
                    self.dibujar(snapshot, imagen.upcast_ref(), fondo.encuadre);
                }
                let lienzo = self.obj();
                let contexto = lienzo.create_pango_context();
                texto::dibujar(snapshot, &contexto, &fondo.texto, lienzo.area());
            }
        }

        /// El contenido sobre negro, o `None` si todavía no hay nada que dibujar.
        fn nodo_del_contenido(&self) -> Option<gsk::RenderNode> {
            let contenido = self.contenido.borrow();
            let (paintable, _) = contenido.as_ref()?;
            let capa = gtk::Snapshot::new();
            capa.append_color(&gdk::RGBA::BLACK, &self.zona());
            self.dibujar(&capa, paintable, self.encuadre.get())
                .then(|| capa.to_node())
                .flatten()
        }

        fn dibujar(
            &self,
            snapshot: &gtk::Snapshot,
            paintable: &gdk::Paintable,
            encuadre: Encuadre,
        ) -> bool {
            let tamano = (
                paintable.intrinsic_width() as f64,
                paintable.intrinsic_height() as f64,
            );
            // Un video no tiene tamaño hasta que llega su primer cuadro.
            if tamano.0 <= 0.0 || tamano.1 <= 0.0 {
                return false;
            }
            let r = encuadre.rectangulo(self.obj().area(), tamano);
            if let Some(textura) = paintable.downcast_ref::<gdk::Texture>() {
                // Una foto grande reducida se ve mejor con filtro trilineal.
                let zona =
                    graphene::Rect::new(r.x as f32, r.y as f32, r.ancho as f32, r.alto as f32);
                snapshot.append_scaled_texture(textura, gsk::ScalingFilter::Trilinear, &zona);
            } else {
                snapshot.translate(&graphene::Point::new(r.x as f32, r.y as f32));
                paintable.snapshot(snapshot, r.ancho, r.alto);
            }
            true
        }
    }
}

glib::wrapper! {
    pub struct Lienzo(ObjectSubclass<imp::Lienzo>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Lienzo {
    pub fn nuevo(al_gesto: impl Fn(Gesto) + 'static) -> Self {
        let lienzo: Self = glib::Object::new();
        lienzo.set_overflow(gtk::Overflow::Hidden);
        lienzo.set_hexpand(true);
        lienzo.set_vexpand(true);
        lienzo.add_css_class("lienzo");
        let _ = lienzo.imp().al_gesto.set(Box::new(al_gesto));
        lienzo.conectar_raton();
        lienzo
    }

    pub fn mostrar(&self, contenido: Option<gdk::Paintable>, encuadre: Encuadre) {
        let imp = self.imp();
        if imp.encuadre.replace(encuadre) != encuadre {
            self.set_cursor_from_name(self.se_mueve().then_some("grab"));
            self.queue_draw();
        }
        if imp.contenido.borrow().as_ref().map(|(p, _)| p) == contenido.as_ref() {
            return;
        }
        let habia = self.soltar_contenido();
        let anterior = imp.ultimo.take();
        self.cortar_desvanecido();
        if contenido.is_none() {
            let animar = imp.fondo.borrow().is_some();
            if let Some(nodo) = anterior.filter(|_| animar) {
                self.desvanecer(nodo);
            }
        } else {
            imp.desde_fondo
                .set(!habia || (anterior.is_none() && imp.desde_fondo.get()));
        }
        if let Some(paintable) = contenido {
            let redibujar = glib::clone!(
                #[weak(rename_to = lienzo)]
                self,
                move |_: &gdk::Paintable| lienzo.queue_draw()
            );
            let avisos = vec![
                paintable.connect_invalidate_contents(redibujar.clone()),
                paintable.connect_invalidate_size(redibujar),
            ];
            imp.contenido.replace(Some((paintable, avisos)));
        }
        self.queue_draw();
    }

    pub fn poner_fondo(&self, fondo: Fondo) {
        self.imp().fondo.replace(Some(fondo));
        self.queue_draw();
    }

    fn desvanecer(&self, nodo: gsk::RenderNode) {
        let imp = self.imp();
        imp.saliente.replace(Some((nodo, 1.0)));
        let inicio = Cell::new(None);
        let animacion = self.add_tick_callback(move |lienzo, reloj| {
            let ahora = reloj.frame_time();
            let desde = inicio.get().unwrap_or(ahora);
            inicio.set(Some(desde));
            let avance = (ahora - desde) as f64 / DESVANECER;
            lienzo.queue_draw();
            if avance >= 1.0 {
                lienzo.imp().saliente.take();
                lienzo.imp().animacion.take();
                return glib::ControlFlow::Break;
            }
            if let Some((_, opacidad)) = lienzo.imp().saliente.borrow_mut().as_mut() {
                // Arranca y termina suave.
                *opacidad = 1.0 - avance * avance * (3.0 - 2.0 * avance);
            }
            glib::ControlFlow::Continue
        });
        imp.animacion.replace(Some(animacion));
    }

    fn cortar_desvanecido(&self) {
        self.imp().saliente.take();
        if let Some(animacion) = self.imp().animacion.take() {
            animacion.remove();
        }
    }

    /// Zoom sobre el centro, para los botones.
    pub fn acercar(&self, factor: f64) {
        let area = self.area();
        self.emitir(Gesto::Acercar {
            factor,
            punto: (area.0 / 2.0, area.1 / 2.0),
            area,
        });
    }

    pub fn se_mueve(&self) -> bool {
        self.imp().encuadre.get().se_mueve()
    }

    fn area(&self) -> (f64, f64) {
        (self.width() as f64, self.height() as f64)
    }

    fn emitir(&self, gesto: Gesto) {
        if let Some(al_gesto) = self.imp().al_gesto.get() {
            al_gesto(gesto);
        }
    }

    /// Devuelve `false` si no había contenido.
    fn soltar_contenido(&self) -> bool {
        let Some((paintable, avisos)) = self.imp().contenido.take() else {
            return false;
        };
        for aviso in avisos {
            paintable.disconnect(aviso);
        }
        true
    }

    fn conectar_raton(&self) {
        let movimiento = gtk::EventControllerMotion::new();
        let seguir = glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_: &gtk::EventControllerMotion, x, y| lienzo.imp().raton.set((x, y))
        );
        movimiento.connect_enter(seguir.clone());
        movimiento.connect_motion(seguir);
        self.add_controller(movimiento);

        let rueda = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        rueda.connect_scroll(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |rueda, _, dy| {
                let pasos = match rueda.unit() {
                    gdk::ScrollUnit::Surface => dy / PIXELES_POR_PASO,
                    _ => dy,
                };
                lienzo.emitir(Gesto::Acercar {
                    factor: PASO.powf(-pasos),
                    punto: lienzo.imp().raton.get(),
                    area: lienzo.area(),
                });
                glib::Propagation::Stop
            }
        ));
        self.add_controller(rueda);

        let arrastre = gtk::GestureDrag::builder()
            .button(gdk::BUTTON_PRIMARY)
            .build();
        arrastre.connect_drag_begin(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_, _, _| {
                lienzo.imp().arrastrado.set((0.0, 0.0));
                if lienzo.se_mueve() {
                    lienzo.set_cursor_from_name(Some("grabbing"));
                }
            }
        ));
        arrastre.connect_drag_update(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_, x, y| {
                let (antes_x, antes_y) = lienzo.imp().arrastrado.replace((x, y));
                if lienzo.se_mueve() {
                    lienzo.emitir(Gesto::Mover {
                        dx: x - antes_x,
                        dy: y - antes_y,
                        area: lienzo.area(),
                    });
                }
            }
        ));
        arrastre.connect_drag_end(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_, _, _| lienzo.set_cursor_from_name(lienzo.se_mueve().then_some("grab"))
        ));
        self.add_controller(arrastre);

        let derecho = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        derecho.connect_pressed(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_, _, _, _| lienzo.emitir(Gesto::Restablecer)
        ));
        self.add_controller(derecho);
    }
}
