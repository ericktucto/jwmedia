# JW Media

Aplicación de escritorio para Linux que muestra imágenes y videos en las reuniones
de congregación de los testigos de Jehová por Zoom.

Tiene dos ventanas:

- **Presentador:** la que usas tú. Tiene el explorador de archivos, la vista previa
  y los controles.
- **Reproductor:** la que compartes en Zoom. Solo muestra la imagen o el video y,
  cuando no hay nada al aire, el fondo que elijas.

Lo que eliges en el Presentador no se ve en el Reproductor hasta que pulsas
**Mostrar**. Así puedes preparar lo siguiente mientras un video sigue al aire.

## Uso

Ábrela desde el menú de aplicaciones.

1. Pulsa **Abrir carpeta**, o arrastra una carpeta hasta el panel izquierdo. No acepta
   archivos sueltos.
2. En Zoom, comparte solo la ventana «JW Media - Reproductor» y activa la opción de
   compartir sonido.
3. Elige un archivo en el árbol y pulsa **Mostrar**.
4. **Parar presentación** desvanece el contenido y deja el fondo.

Mientras hay algo al aire, la pantalla no se apaga ni se bloquea.

Las dos ventanas se cierran juntas. La app pide confirmación si hay algo al aire o si
cierras el Reproductor, para no cortar por accidente lo que compartes en Zoom.

Desde la terminal también puedes indicar la carpeta: `jwmedia /ruta/a/una/carpeta`.

El archivo al aire se ve resaltado en rojo en el árbol. Para volver a controlar un
video que sigue al aire, selecciónalo otra vez.

### Ratón, en las dos ventanas

| Acción | Resultado |
|---|---|
| Rueda | Acerca o aleja la imagen |
| Arrastrar, con zoom | Mueve la imagen |
| Clic derecho | Vuelve a la imagen entera |

La ventana del Reproductor no tiene barra de título. Se mueve arrastrándola, o con
Ctrl + arrastrar si la imagen tiene zoom.

### Formatos

- Imágenes: JPG, PNG y WebP.
- Videos: MP4, M4V, MKV y WebM. Los códecs dependen de los complementos de GStreamer
  instalados.

### Fondo del Reproductor

El botón del engranaje abre la configuración. Ahí eliges lo que se ve cuando no hay
nada al aire: un color, negro al principio, o una imagen, y encima un texto si quieres.
Con imagen o texto, la pantalla no se apaga mientras la app esté abierta.

Para acercar o alejar la imagen de fondo, usa la rueda o los botones sobre la
muestra, y arrástrala para colocarla. Si queda más pequeña que la ventana, el color
elegido llena el resto.

Con **Mostrar texto** escribes un texto centrado. Selecciona una parte para cambiarle la
tipografía, el tamaño, el color, la negrita (Ctrl+B), la cursiva (Ctrl+I) o el subrayado
(Ctrl+U).

La imagen colocada y el texto se ven en la muestra, y no pasan al Reproductor hasta que
pulsas **Fijar**.

Todo se guarda en `~/.config/jwmedia/`:

- `config.toml`: la configuración.
- `player.jpg`, `.png` o `.webp`: una copia de la imagen, así que puedes borrar la
  original.

```toml
[reproductor]
fondo = "imagen"   # o "color"
color = "#000000"

[reproductor.encuadre]
zoom = 1.0             # de 0.1 a 8; con 1 se ajusta a la ventana
centro = [0.5, 0.5]    # punto de la imagen que queda en el centro
```

## Instalación

Hace falta Rust 1.93, GTK 4.14 y GStreamer 1.24, o versiones posteriores. Instala
primero las dependencias de tu distribución.

### Debian 13 y Ubuntu 26.04

```
sudo apt install git rustup build-essential pkg-config libglib2.0-dev-bin \
  libgtk-4-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
rustup default stable
```

Se usa `rustup` porque el Rust que traen estas versiones es demasiado antiguo. Debian
12 y Ubuntu 22.04 no sirven: su GTK también lo es.

### Arch Linux

```
sudo pacman -Syu --needed git base-devel rust gtk4 glib2-devel gstreamer \
  gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav
```

### Void Linux

```
sudo xbps-install git rust cargo pkg-config glib-devel gtk4-devel gstreamer1-devel \
  gst-plugins-base1-devel gst-plugins-good1 gst-plugins-bad1
```

### Instalar JW Media

```
git clone https://github.com/ericktucto/jwmedia
cd jwmedia
./instalar.sh
```

Queda instalado para tu usuario, sin `sudo`, y aparece como «JW Media» en el menú de
aplicaciones.

- **Actualizar:** `git pull` y otra vez `./instalar.sh`.
- **Desinstalar:** `./instalar.sh --quitar`. Conserva tu configuración.

Si solo quieres el programa, sin acceso en el menú:

```
cargo install --locked --git https://github.com/ericktucto/jwmedia
```

## Desarrollo

```
cargo run -- /ruta/a/una/carpeta
cargo test
```

| Ruta | Contenido |
|---|---|
| `src/modelo.rs` | Estado y encuadre de las imágenes, sin GTK ni GStreamer |
| `src/controlador.rs` | Recibe los comandos de las vistas y cambia el modelo |
| `src/configuracion.rs` | Lectura y guardado de `~/.config/jwmedia` |
| `src/medios.rs` | Lectura de imágenes y reproducción de video |
| `src/vista/` | Ventanas y widgets de GTK4 con Relm4 |

Los requisitos están en `requisitos-pulido.md` y las ideas pendientes en `todo.md`.

## Licencia

[MIT](LICENSE)
