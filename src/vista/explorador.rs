//! Árbol de carpetas que solo lista carpetas, imágenes y videos. Mientras no hay
//! ninguna abierta, invita a abrir o soltar una.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk::{self, gdk, gio, glib, prelude::*};

use crate::modelo::Tipo;

const VACIO: &str = "vacio";
const ARBOL: &str = "arbol";

pub struct Explorador {
    pub raiz: gtk::Stack,
    lista: gtk::ListView,
    seleccion: gtk::SingleSelection,
    al_aire: Rc<RefCell<Option<PathBuf>>>,
    /// Filas creadas por la lista, para actualizar la marca de «al aire».
    filas: Rc<RefCell<Vec<glib::WeakRef<gtk::TreeExpander>>>>,
}

impl Explorador {
    /// `al_elegir` recibe la ruta de cada archivo que se selecciona, `al_pedir` avisa
    /// de que se quiere elegir una carpeta y `al_soltar` recibe la que se suelta.
    pub fn nuevo(
        al_elegir: impl Fn(PathBuf) + 'static,
        al_pedir: impl Fn() + 'static,
        al_soltar: impl Fn(PathBuf) + 'static,
    ) -> Self {
        let seleccion = gtk::SingleSelection::builder()
            .autoselect(false)
            .can_unselect(true)
            .build();
        seleccion.connect_selected_item_notify(move |seleccion| {
            let fila = seleccion.selected_item().and_downcast::<gtk::TreeListRow>();
            if let Some(info) = fila.as_ref().and_then(info_de)
                && !es_carpeta(&info)
                && let Some(ruta) = archivo_de(&info).and_then(|a| a.path())
            {
                al_elegir(ruta);
            }
        });

        let al_aire = Rc::default();
        let filas = Rc::default();
        let lista =
            gtk::ListView::new(Some(seleccion.clone()), Some(crear_filas(&al_aire, &filas)));
        lista.add_css_class("navigation-sidebar");
        let arbol = gtk::ScrolledWindow::builder()
            .child(&lista)
            .vexpand(true)
            .build();

        let raiz = gtk::Stack::new();
        raiz.add_css_class("explorador");
        raiz.add_named(&crear_vacio(al_pedir), Some(VACIO));
        raiz.add_named(&arbol, Some(ARBOL));
        raiz.add_controller(recibir_carpeta(al_soltar));
        Self {
            raiz,
            lista,
            seleccion,
            al_aire,
            filas,
        }
    }

    /// Resalta el archivo que está al aire y las carpetas que lo contienen.
    pub fn marcar_al_aire(&self, ruta: Option<&Path>) {
        if self.al_aire.borrow().as_deref() == ruta {
            return;
        }
        self.al_aire.replace(ruta.map(Path::to_path_buf));
        for fila in self.filas.borrow().iter().filter_map(|f| f.upgrade()) {
            resaltar(&fila, ruta);
        }
    }

    pub fn vacio(&self) -> bool {
        self.raiz.visible_child_name().as_deref() == Some(VACIO)
    }

    pub fn abrir(&self, carpeta: &Path) {
        self.raiz.set_visible_child_name(ARBOL);
        let arbol = gtk::TreeListModel::new(
            contenido(&gio::File::for_path(carpeta)),
            false,
            false,
            |objeto| {
                let info = objeto.downcast_ref::<gio::FileInfo>()?;
                if !es_carpeta(info) {
                    return None;
                }
                Some(contenido(&archivo_de(info)?).upcast())
            },
        );
        self.seleccion.set_model(Some(&arbol));
        self.seleccion.set_selected(gtk::INVALID_LIST_POSITION);
        self.lista.grab_focus();
    }
}

fn crear_vacio(al_pedir: impl Fn() + 'static) -> gtk::Box {
    let caja = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_start(12)
        .margin_end(12)
        .valign(gtk::Align::Center)
        .build();
    caja.append(
        &gtk::Image::builder()
            .icon_name("jw-carpeta-symbolic")
            .pixel_size(48)
            .css_classes(["icono-carpeta"])
            .build(),
    );
    let boton = gtk::Button::builder()
        .label("Abrir carpeta")
        .halign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    boton.connect_clicked(move |_| al_pedir());
    caja.append(&boton);
    caja.append(
        &gtk::Label::builder()
            .label("o arrastra una carpeta hasta aquí")
            .wrap(true)
            .justify(gtk::Justification::Center)
            .css_classes(["dim-label"])
            .build(),
    );
    caja
}

/// Acepta soltar una sola carpeta. Los archivos se rechazan.
fn recibir_carpeta(al_soltar: impl Fn(PathBuf) + 'static) -> gtk::DropTarget {
    let destino = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    // Se lee lo arrastrado antes de soltarlo, para poder avisar con el cursor.
    destino.set_preload(true);
    destino.connect_value_notify(|destino| {
        if destino
            .value()
            .is_some_and(|v| carpeta_soltada(&v).is_none())
        {
            destino.reject();
        }
    });
    destino.connect_drop(move |_, valor, _, _| {
        let carpeta = carpeta_soltada(valor);
        let aceptada = carpeta.is_some();
        if let Some(ruta) = carpeta {
            al_soltar(ruta);
        }
        aceptada
    });
    destino
}

fn carpeta_soltada(valor: &glib::Value) -> Option<PathBuf> {
    let archivos = valor.get::<gdk::FileList>().ok()?.files();
    let [archivo] = archivos.as_slice() else {
        return None;
    };
    archivo.path().filter(|ruta| ruta.is_dir())
}

/// Contenido filtrado y ordenado de una carpeta. Se actualiza solo si cambia.
fn contenido(carpeta: &gio::File) -> gtk::SortListModel {
    let archivos = gtk::DirectoryList::new(
        Some("standard::name,standard::display-name,standard::type,standard::is-hidden"),
        Some(carpeta),
    );
    let filtro = gtk::CustomFilter::new(|objeto| {
        objeto
            .downcast_ref::<gio::FileInfo>()
            .is_some_and(|i| !i.is_hidden() && (es_carpeta(i) || Tipo::de(&i.name()).is_some()))
    });
    let orden = gtk::CustomSorter::new(|a, b| {
        let clave = |objeto: &glib::Object| {
            let info = objeto.downcast_ref::<gio::FileInfo>().unwrap();
            let nombre = info.display_name().to_lowercase();
            (!es_carpeta(info), glib::FilenameCollationKey::from(nombre))
        };
        match clave(a).cmp(&clave(b)) {
            Ordering::Less => gtk::Ordering::Smaller,
            Ordering::Equal => gtk::Ordering::Equal,
            Ordering::Greater => gtk::Ordering::Larger,
        }
    });
    let filtrados = gtk::FilterListModel::new(Some(archivos), Some(filtro));
    gtk::SortListModel::new(Some(filtrados), Some(orden))
}

fn resaltar(fila: &gtk::TreeExpander, al_aire: Option<&Path>) {
    let info = fila.list_row().as_ref().and_then(info_de);
    let ruta = info.as_ref().and_then(archivo_de).and_then(|a| a.path());
    let (Some(info), Some(ruta), Some(marca)) = (info, ruta, parte(fila, 2)) else {
        return;
    };
    let es_este = al_aire == Some(&ruta);
    let lo_contiene = es_carpeta(&info) && al_aire.is_some_and(|a| a.starts_with(&ruta));
    if es_este {
        fila.add_css_class("al-aire");
    } else {
        fila.remove_css_class("al-aire");
    }
    marca.set_visible(es_este || lo_contiene);
}

/// Icono (0), nombre (1) o marca de «al aire» (2) de una fila.
fn parte(fila: &gtk::TreeExpander, posicion: usize) -> Option<gtk::Widget> {
    let mut hijo = fila.child()?.first_child()?;
    for _ in 0..posicion {
        hijo = hijo.next_sibling()?;
    }
    Some(hijo)
}

fn crear_filas(
    al_aire: &Rc<RefCell<Option<PathBuf>>>,
    filas: &Rc<RefCell<Vec<glib::WeakRef<gtk::TreeExpander>>>>,
) -> gtk::SignalListItemFactory {
    let fabrica = gtk::SignalListItemFactory::new();
    let filas = filas.clone();
    let al_aire = al_aire.clone();
    fabrica.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let caja = gtk::Box::builder().spacing(6).hexpand(true).build();
        caja.append(&gtk::Image::new());
        caja.append(
            &gtk::Label::builder()
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .build(),
        );
        caja.append(
            &gtk::Label::builder()
                .label("●")
                .tooltip_text("Al aire")
                .margin_end(6)
                .css_classes(["marca-al-aire"])
                .build(),
        );
        let fila = gtk::TreeExpander::builder().child(&caja).build();

        // Un clic en el nombre de la carpeta también la despliega.
        let clic = gtk::GestureClick::new();
        clic.connect_released(glib::clone!(
            #[weak]
            fila,
            move |_, _, _, _| {
                if let Some(nodo) = fila.list_row().filter(|n| n.is_expandable()) {
                    nodo.set_expanded(!nodo.is_expanded());
                }
            }
        ));
        caja.add_controller(clic);

        // El foco va a la fila del árbol, que atiende las flechas izquierda y derecha.
        item.set_focusable(false);
        item.set_child(Some(&fila));

        let mut filas = filas.borrow_mut();
        filas.retain(|f| f.upgrade().is_some());
        filas.push(fila.downgrade());
    });
    fabrica.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let nodo = item.item().and_downcast::<gtk::TreeListRow>().unwrap();
        let fila = item.child().and_downcast::<gtk::TreeExpander>().unwrap();
        let info = info_de(&nodo).unwrap();
        fila.set_list_row(Some(&nodo));

        let icono = parte(&fila, 0).and_downcast::<gtk::Image>().unwrap();
        let nombre = parte(&fila, 1).and_downcast::<gtk::Label>().unwrap();
        let (imagen, clase) = if es_carpeta(&info) {
            ("jw-carpeta-symbolic", "icono-carpeta")
        } else if Tipo::de(&info.name()) == Some(Tipo::Video) {
            ("jw-video-symbolic", "icono-video")
        } else {
            ("jw-imagen-symbolic", "icono-imagen")
        };
        icono.set_icon_name(Some(imagen));
        icono.set_css_classes(&[clase]);
        // Sin flecha falta su separación: así los archivos se alinean con las carpetas.
        icono.set_margin_start(if es_carpeta(&info) { 0 } else { 8 });
        nombre.set_label(&info.display_name());
        fila.set_tooltip_text(Some(&info.display_name()));
        resaltar(&fila, al_aire.borrow().as_deref());
    });
    fabrica
}

fn info_de(fila: &gtk::TreeListRow) -> Option<gio::FileInfo> {
    fila.item().and_downcast()
}

fn archivo_de(info: &gio::FileInfo) -> Option<gio::File> {
    info.attribute_object("standard::file").and_downcast()
}

fn es_carpeta(info: &gio::FileInfo) -> bool {
    info.file_type() == gio::FileType::Directory
}
