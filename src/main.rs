mod controlador;
mod medios;
mod modelo;
mod vista;

use std::path::PathBuf;

use gstreamer as gst;
use relm4::RelmApp;
use relm4::gtk::{gio, glib};

fn main() {
    gst::init().expect("no se pudo iniciar GStreamer");
    gstgtk4::plugin_register_static().expect("no se pudo registrar el sink de GTK4");

    gio::resources_register_include!("jwmedia.gresource")
        .expect("no se pudieron cargar los recursos");

    // Carpeta inicial: la del argumento o, si no hay, la de videos del usuario.
    let carpeta = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| glib::user_special_dir(glib::UserDirectory::Videos))
        .unwrap_or_else(glib::home_dir);

    RelmApp::new("local.jwmedia")
        .with_args(Vec::new())
        .run::<vista::Presentador>(carpeta);
}
