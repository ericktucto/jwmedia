#!/bin/sh
# Instala JW Media para el usuario actual, con su acceso en el menú.
#   ./instalar.sh            instala o actualiza
#   ./instalar.sh --quitar   desinstala
set -eu

cd "$(dirname "$0")"
id=local.jwmedia
raiz="${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}"
datos="${XDG_DATA_HOME:-$HOME/.local/share}"
acceso="$datos/applications/$id.desktop"
icono="$datos/icons/hicolor/scalable/apps/$id.svg"

actualizar_menu() {
    if command -v update-desktop-database >/dev/null; then
        update-desktop-database -q "$datos/applications" || true
    fi
}

case "${1:-}" in
--quitar)
    cargo uninstall --root "$raiz" jwmedia || true
    rm -f "$acceso" "$icono"
    actualizar_menu
    echo "JW Media desinstalado."
    ;;
"")
    cargo install --locked --path . --root "$raiz"
    mkdir -p "$(dirname "$acceso")" "$(dirname "$icono")"
    cp "recursos/escritorio/$id.svg" "$icono"
    # Con la ruta completa: el menú no siempre busca en la carpeta de cargo.
    sed "s|^Exec=.*|Exec=\"$raiz/bin/jwmedia\"|" "recursos/escritorio/$id.desktop" >"$acceso"
    actualizar_menu
    echo "Listo: busca «JW Media» en el menú de aplicaciones."
    ;;
*)
    echo "Uso: ./instalar.sh [--quitar]" >&2
    exit 2
    ;;
esac
