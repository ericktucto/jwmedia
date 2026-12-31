fn main() {
    glib_build_tools::compile_resources(
        &["recursos"],
        "recursos/jwmedia.gresource.xml",
        "jwmedia.gresource",
    );
}
