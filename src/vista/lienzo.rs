//! Superficie negra que dibuja una imagen o un video con su encuadre, y convierte
//! la rueda y los botones del ratón en gestos.

use relm4::gtk::subclass::prelude::*;
use relm4::gtk::{self, gdk, glib, graphene, gsk, prelude::*};

use crate::modelo::{Encuadre, Gesto};

/// Aumento por cada paso de la rueda.
const PASO: f64 = 1.15;
/// Píxeles de panel táctil que equivalen a un paso de la rueda.
const PIXELES_POR_PASO: f64 = 30.0;

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use super::*;

    #[derive(Default)]
    pub struct Lienzo {
        pub contenido: RefCell<Option<(gdk::Paintable, Vec<glib::SignalHandlerId>)>>,
        pub encuadre: Cell<Encuadre>,
        pub raton: Cell<(f64, f64)>,
        pub arrastrado: Cell<(f64, f64)>,
        pub al_gesto: OnceCell<Box<dyn Fn(Gesto)>>,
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
        }
    }

    impl WidgetImpl for Lienzo {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let contenido = self.contenido.borrow();
            let Some((paintable, _)) = contenido.as_ref() else {
                return;
            };
            let tamano = (
                paintable.intrinsic_width() as f64,
                paintable.intrinsic_height() as f64,
            );
            // Un video no tiene tamaño hasta que llega su primer cuadro.
            if tamano.0 <= 0.0 || tamano.1 <= 0.0 {
                return;
            }
            let r = self.encuadre.get().rectangulo(self.obj().area(), tamano);
            if let Some(textura) = paintable.downcast_ref::<gdk::Texture>() {
                // Una foto grande reducida se ve mejor con filtro trilineal.
                let zona =
                    graphene::Rect::new(r.x as f32, r.y as f32, r.ancho as f32, r.alto as f32);
                snapshot.append_scaled_texture(textura, gsk::ScalingFilter::Trilinear, &zona);
            } else {
                snapshot.translate(&graphene::Point::new(r.x as f32, r.y as f32));
                paintable.snapshot(snapshot, r.ancho, r.alto);
            }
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
            self.set_cursor_from_name(self.ampliado().then_some("grab"));
            self.queue_draw();
        }
        if imp.contenido.borrow().as_ref().map(|(p, _)| p) == contenido.as_ref() {
            return;
        }
        self.soltar_contenido();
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

    /// Zoom sobre el centro, para los botones.
    pub fn acercar(&self, factor: f64) {
        let area = self.area();
        self.emitir(Gesto::Acercar {
            factor,
            punto: (area.0 / 2.0, area.1 / 2.0),
            area,
        });
    }

    pub fn ampliado(&self) -> bool {
        self.imp().encuadre.get().zoom() > 1.0
    }

    fn area(&self) -> (f64, f64) {
        (self.width() as f64, self.height() as f64)
    }

    fn emitir(&self, gesto: Gesto) {
        if let Some(al_gesto) = self.imp().al_gesto.get() {
            al_gesto(gesto);
        }
    }

    fn soltar_contenido(&self) {
        if let Some((paintable, avisos)) = self.imp().contenido.take() {
            for aviso in avisos {
                paintable.disconnect(aviso);
            }
        }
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
                if lienzo.ampliado() {
                    lienzo.set_cursor_from_name(Some("grabbing"));
                }
            }
        ));
        arrastre.connect_drag_update(glib::clone!(
            #[weak(rename_to = lienzo)]
            self,
            move |_, x, y| {
                let (antes_x, antes_y) = lienzo.imp().arrastrado.replace((x, y));
                if lienzo.ampliado() {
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
            move |_, _, _| lienzo.set_cursor_from_name(lienzo.ampliado().then_some("grab"))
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
