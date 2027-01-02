<div align="center">

<img src="recursos/irishot.svg" width="112" alt="">

# irishot

Capturas para Hyprland: imagen, vídeo, texto, QR, Lens y color, en Rust + egui.

*Screenshots, screen recording, OCR, QR and colour picking for Hyprland. The interface is in Spanish.*

</div>

![El editor de irishot sobre una imagen de ejemplo](recursos/captura.png)

Al abrirlo congela el monitor donde estás. Se elige abajo qué hacer y se arrastra sobre lo que interesa; encima del
recuadro va cuánto mide.

| modo | qué hace |
|---|---|
| Captura | la guarda en `Screenshots`, dentro de tu carpeta de imágenes, y la copia |
| Vídeo | graba ese trozo en tu carpeta de vídeos, sin sonido; volver a elegirlo detiene la grabación |
| Texto | lee lo que pone y lo copia (en español, inglés y japonés si están instalados; si no, en los idiomas que haya) |
| QR | copia lo que dice y, si es un enlace, lo abre |
| Lens | busca el trozo en Google Lens, en el navegador |
| Color | un clic copia el color de ese píxel, con una lupa para acertar |

## Uso

    irishot            abre el menú; si ya está abierto, lo cierra
    irishot <modo>     lo abre en ese modo: shot, video, text, qr, lens o color
    irishot close      lo cierra
    irishot edit <imagen>   abre el editor sobre esa imagen

← → , Tab, la rueda o los números del 1 al 6 cambian de modo, Enter usa la pantalla entera (en Color, el píxel bajo el
ratón) y Esc o el clic derecho cancelan. Sin decir modo sale el que se usó la última vez.

Con `--dry` no abre el navegador ni graba, solo lo apunta.

Nada queda en marcha al cerrarlo. La captura solo sale del equipo si se elige **Lens**, que la sube a Google.

Con [irishell](https://github.com/bubblegaspi/irishell) en marcha, lo mismo se pide con `irishell capture`.

## Editor

Flechas, cajas, texto, difuminado y lápiz a mano alzada sobre una captura (o cualquier imagen), y después copiarla o guardarla como otra. La
original se queda como estaba. El nombre de cada botón de la barra sale al dejar el ratón encima. Con irishell en marcha se abre al pulsar el aviso «Captura guardada».
Las carpetas son las de `~/.config/user-dirs.dirs` (`~/Pictures` y `~/Videos` si no lo hay).

| tecla | qué hace |
|---|---|
| 1 a 5 | flecha, caja, texto, difuminar o lápiz |
| rueda, + y − | grosor |
| Ctrl+Z, Ctrl+Mayús+Z o Ctrl+Y | deshacer y rehacer |
| Enter o Ctrl+C | copiar y cerrar |
| Ctrl+S | guardar como otra captura (y copiarla) |
| Esc | salir; con cambios, dos veces |

Al escribir un texto, Enter o un clic fuera lo dejan puesto y Esc lo descarta.

## En Hyprland

Para abrirlo con la tecla Impr, en `hyprland.lua`:

    hl.bind("Print", hl.dsp.exec_cmd("$HOME/.local/bin/irishot"))
    hl.layer_rule({ match = { namespace = "^irishot$" }, no_anim = true })
    hl.layer_rule({ match = { namespace = "^irishot-editor$" }, blur = true, ignore_alpha = 0.1, no_anim = true })

Las reglas son para que no se deslicen al salir (ya se funden solos) y para desenfocar detrás del editor.

## Hace falta

Hyprland (usa `hyprctl`) y OpenGL ES. Para compilar, Rust (con edición 2024). Probado en CachyOS, con una gráfica NVIDIA.

| programa | para qué |
|---|---|
| `grim` | congelar la pantalla (imprescindible) |
| `wl-clipboard` | copiar |
| `wf-recorder` | vídeo |
| `tesseract` y los datos de sus idiomas | texto |
| `zbar` (`zbarimg`) | QR |
| `xdg-utils` | abrir enlaces y Lens |
| `irishell` o `libnotify` (`notify-send`) | los avisos |

## Qué no hace

Traducir lo que lee, grabar con sonido ni capturar varios monitores a la vez.

## Cómo está hecho

| archivo | qué hace |
|---|---|
| `ventana.rs` | la ventana de Wayland: el ratón, el teclado y los fundidos |
| `captura.rs`, `pintar.rs` | el menú: lo que se marca, y cómo se ven el recuadro, la lupa y la píldora de los modos |
| `editor.rs`, `lamina.rs` | el editor, y las marcas sobre la imagen |
| `pantalla.rs` | el monitor donde se está, su imagen y los recortes |
| `acciones.rs` | lo que se hace con lo marcado, ya sin la ventana |
| `menu.rs` | los modos y las teclas |
| `orden.rs` | un solo menú a la vez |
| `gl.rs`, `tema.rs` | OpenGL, y los colores del escritorio |

## Instalar

    git clone https://github.com/bubblegaspi/irishot
    cd irishot
    recursos/instalar.sh            # en ~/.local; --quitar para quitarlo

## Licencia

MIT, iconos incluidos: se dibujan en `recursos/iconos.py`, que genera `assets/Iconos.ttf` (hacen falta Inkscape y
fontTools, solo para cambiarlos). La letra Inter tiene la suya, la SIL Open Font License (`assets/LICENCIA.txt`).
