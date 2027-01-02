# JW Media: requisitos

> Propuesta a partir de `requisitos.md`. Lo marcado con **[propuesto]** no estaba
> en el original: es una suposición por confirmar.

## 1. Propósito

Aplicación de escritorio para mostrar imágenes y videos en las reuniones de
congregación de los testigos de Jehová por Zoom. Una persona opera la ventana
**Presentador**; en Zoom se comparte únicamente la ventana **Reproductor**.

Solo para Linux. Debe poder usarse con un solo monitor, con las dos ventanas a la
vez en pantalla.

## 2. Términos

| Término | Significado |
|---|---|
| **Presentador** | Ventana del operador: explorador, vista previa y controles. |
| **Reproductor** | Ventana que ve la congregación. Solo muestra contenido. |
| **Seleccionado** | Archivo elegido en el explorador; se ve en la vista previa. |
| **Al aire** | Archivo que se está mostrando en el Reproductor. |

Seleccionado y Al aire son independientes: pueden ser el mismo archivo o no.

## 3. Reproductor

- R1. Muestra una imagen, un video o nada.
- R2. Con algo al aire, el fondo es negro. Sin nada al aire se ve el fondo elegido en
  la configuración (ver 6): un color o una imagen, con o sin texto. Al principio es
  negro.
- R3. El contenido se ajusta al máximo tamaño que cabe entero, sin recortar ni
  deformar: si es alto llena el alto, si es ancho llena el ancho.
- R4. La ventana trabaja en 16:9. **[propuesto]** Se abre en 16:9 y ofrece tamaños
  exactos (960×540, 1280×720). Si el sistema impone otra proporción, el sobrante
  queda en negro. No lleva barra de título.
- R5. Un botón de minimizar aparece solo con el ratón encima de la ventana.
  **[propuesto]** No muestra ningún otro control, mensaje ni error.
- R6. La ventana sigue abierta, con el fondo, cuando no hay nada al
  aire. Si se cerrara, Zoom dejaría de compartir.
- R7. La ventana se mueve arrastrando el contenido. Si la imagen tiene zoom, con
  Ctrl + arrastrar. No debe depender de KDE.
- R8. Al parar una imagen o un video, y al terminar un video, el contenido se
  desvanece hasta el fondo en medio segundo; el sonido se corta al instante. Mostrar
  es inmediato, también durante el desvanecimiento.

### Zoom de imágenes

- Z1. La rueda acerca y aleja. **[propuesto]** El zoom se centra en el cursor,
  con mínimo 1× (ajustada) y máximo 8×.
- Z2. Con zoom, arrastrar con clic izquierdo mueve la imagen (cursor de mano).
  **[propuesto]** La imagen no se puede arrastrar fuera de la vista.
- Z3. Clic derecho vuelve al estado inicial.
- Z4. **[propuesto]** Al cambiar de archivo, el zoom se reinicia.
- Z5. Si la imagen seleccionada está al aire, el zoom hecho en la vista previa se
  refleja en el Reproductor, y viceversa.
- Z6. El Presentador tiene botones para alejar, acercar y ajustar, con el porcentaje.

## 4. Presentador

- P1. Panel izquierdo: explorador en árbol (ver 4.1).
- P2. Al tocar un archivo, pasa a ser el Seleccionado y se ve en la vista previa.
  Esto no cambia lo que está al aire.
- P3. La vista previa es 16:9 y se comporta como el Reproductor (R1 a R3, Z1 a Z4).
- P4. Botón **Mostrar**: pone al aire el Seleccionado, reemplazando lo que hubiera.
- P5. Botón **Parar presentación**: detiene lo que está al aire y el Reproductor
  queda con el fondo, con la ventana abierta.
- P6. **[propuesto]** Se indica siempre qué archivo está al aire, aunque se haya
  seleccionado otro.
- P7. Mostrar empieza el video siempre desde el inicio. **[propuesto]** La imagen
  sale con el zoom que tenga en la vista previa.
- P8. Se puede minimizar, y su barra de título muestra el botón en cualquier
  escritorio.

### 4.1 Explorador en árbol

Como el de VS Code.

- E1. Al abrir la aplicación está vacío, con un botón **Abrir carpeta**. También se
  puede arrastrar y soltar una carpeta sobre él. No acepta archivos ni varias
  carpetas a la vez. **[propuesto]** Con una carpeta ya abierta, soltar otra la
  reemplaza.
- E2. Las carpetas se despliegan y contraen con un clic, dentro del mismo árbol.
- E3. Lista solo carpetas, imágenes y videos, con un icono de
  color según el tipo.
- E4. **[propuesto]** Primero carpetas y luego archivos, en orden natural (2 antes
  que 10). No se muestran los ocultos.
- E5. **[propuesto]** Se actualiza solo si cambian los archivos en el disco.
- E6. **[propuesto]** Se recorre con el teclado: flechas para moverse, derecha e
  izquierda para desplegar y contraer.
- E7. El archivo al aire va resaltado en el árbol, y las carpetas que lo contienen
  llevan un punto rojo.
- E8. Es de solo lectura: no renombra, mueve ni borra archivos.

## 5. Control de video

- V1. Controles: reproducir/pausar, posición y volumen.
- V2. Si el Seleccionado está al aire, los controles actúan sobre el Reproductor y
  la vista previa muestra la misma posición.
- V3. Si se selecciona otro archivo, el video al aire sigue reproduciéndose.
- V4. Al volver a seleccionar el archivo que está al aire, se recupera su control
  en el punto donde va, sin reiniciarlo.
- V5. **[propuesto]** Solo suena lo que está al aire. La vista previa va en silencio.
- V6. Al terminar un video, el Reproductor queda con el fondo y no hay nada al aire.
- V7. **[propuesto]** Al seleccionar un video que no está al aire, la vista previa
  queda en pausa al inicio.

### Comportamiento esperado

| Seleccionado | Al aire | Acción | Resultado |
|---|---|---|---|
| A | nada | Mostrar | A al aire |
| A | A (video) | Pausar | Se pausa A en el Reproductor |
| A | A (video) | Seleccionar B | Vista previa muestra B; A sigue |
| B | A (video) | Seleccionar A | Vuelve el control de A donde va |
| B | A | Mostrar | B reemplaza a A |
| cualquiera | A | Parar | Reproductor con el fondo; la selección no cambia |

## 6. Configuración

- C1. Un botón del Presentador abre la ventana de configuración. Los cambios se
  guardan y se aplican al momento.
- C2. Se guarda en `~/.config/jwmedia/config.toml`. Si falta o tiene un error, se usan
  los valores iniciales y el error se ve en la ventana de configuración.
- C3. Fondo del Reproductor: solo un color, o una imagen JPG, PNG o WebP. La imagen se
  ve entera al principio, y el color elegido llena los bordes que queden libres.
- C4. La imagen elegida se copia como `~/.config/jwmedia/player.{extensión}` y
  reemplaza a la anterior, así que la original se puede borrar. Si no se puede abrir,
  se conserva la anterior.
- C5. Si la imagen guardada falta o está dañada, se ve el color.
- C6. En la muestra de la configuración, la imagen de fondo admite zoom y se mueve
  arrastrándola. A diferencia de lo que se presenta, puede alejarse hasta el 10 % y
  colocarse en cualquier parte de la ventana, sin salirse. El Reproductor no cambia
  hasta pulsar **Fijar**, que también lo guarda.
- C7. En el Reproductor el fondo está fijo: ni la rueda ni arrastrar lo cambian.
- C8. Encima del color o de la imagen puede ir un texto centrado. Tipografía, tamaño,
  color, negrita, cursiva y subrayado se aplican a lo seleccionado o, sin selección, a
  lo que se escriba después. Si no cabe, se reduce. También hay que fijarlo.
- C9. Al cerrar la configuración con cambios sin fijar, pregunta si fijarlos.

## 7. Otros **[propuesto]**

- O1. Imágenes: JPG, PNG, WebP. Videos: MP4 (H.264/AAC), MKV, WebM.
- O2. Un archivo dañado muestra el error en el Presentador, nunca en el Reproductor.
- O3. Las dos ventanas se cierran juntas. Cerrar el Presentador pide confirmación si
  hay algo al aire; cerrar el Reproductor la pide siempre.
- O4. Mientras se pide la confirmación, las dos ventanas están bloqueadas y lo que
  esté al aire sigue.
- O5. Mientras hay algo al aire, o el fondo del Reproductor tiene imagen o texto, la
  pantalla no se apaga ni se bloquea.
- O6. El sonido llega a Zoom con su opción de compartir sonido.

## 8. Tecnología

Rust, GTK4 con Relm4 y GStreamer.

Las ideas para más adelante están en `todo.md`.
