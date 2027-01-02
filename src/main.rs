//! Capturas de pantalla: congela el monitor donde se está, se marca un trozo y se hace algo con él. Se abre, hace lo
//! suyo y se cierra; no queda nada en marcha. Con `edit`, abre el editor sobre una imagen.

mod acciones;
mod captura;
mod editor;
mod gl;
mod lamina;
mod menu;
mod orden;
mod pantalla;
mod pintar;
mod tema;
mod ventana;

use menu::Modo;
use pantalla::Trozo;
use std::process::ExitCode;

const AYUDA: &str = "\
irishot                abre el menú de capturas; si ya está abierto, lo cierra
irishot <modo>         lo abre en ese modo: shot, video, text, qr, lens o color
irishot close          lo cierra
irishot edit <imagen>  abre el editor: flechas, cajas, texto y difuminado

  --dry    para probar: no abre el navegador ni graba, solo lo apunta";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let en_seco = args.iter().any(|a| a == "--dry");
    args.retain(|a| a != "--dry");
    let modo = match args.first().map(String::as_str) {
        None => None,
        Some("-h" | "--help") => {
            println!("{AYUDA}");
            return ExitCode::SUCCESS;
        }
        Some("close") if args.len() == 1 => {
            orden::decir("close");
            return ExitCode::SUCCESS;
        }
        Some("edit") if args.len() == 2 => return editar(&args[1]),
        Some(m) => match Modo::leer(m) {
            Some(m) if args.len() == 1 => Some(m),
            _ => return error(&format!("no entiendo eso\n\n{AYUDA}")),
        },
    };
    // La que ya esté abierta se entera: sin modo, se cierra; con modo, pasa a él.
    if orden::decir(modo.map_or("toggle", Modo::nombre)) {
        return ExitCode::SUCCESS;
    }
    let turno = match orden::turno("irishot") {
        Ok(Some(t)) => t,
        Ok(None) => return ExitCode::SUCCESS, // otra se está abriendo
        Err(e) => return error(&e.to_string()),
    };
    terminar("No se pudo capturar", capturar(turno, modo, en_seco))
}

fn capturar(turno: orden::Turno, pedido: Option<Modo>, en_seco: bool) -> Result<(), String> {
    let (monitor, menu) = ventana::correr(turno, "irishot", || {
        // La foto se hace mientras se prepara lo demás, y siempre antes de poner nada encima.
        std::thread::spawn(move || {
            let grabando = acciones::grabando();
            let m = pantalla::enfocado()?;
            let i = pantalla::congelar(&m.nombre)?;
            Ok((m, captura::Captura::nueva(i, pedido, grabando)))
        })
    })?;
    let Some(captura::Elegido(modo, marcado)) = menu.elegido else { return Ok(()) };
    let (escala, imagen) = (menu.escala(), menu.imagen.clone());
    let trozo = marcado.map(|m| match modo {
        // El color es el del píxel donde se ha pulsado.
        Modo::Color => Trozo { ancho: 1, alto: 1, ..pantalla::trozo(m, escala, imagen.resolution()) },
        _ => pantalla::trozo(m, escala, imagen.resolution()),
    });
    let zona = marcado.map(|m| {
        let (x, y) = (monitor.x + m.min.x.round() as i32, monitor.y + m.min.y.round() as i32);
        format!("{x},{y} {}x{}", m.width().round().max(1.0), m.height().round().max(1.0))
    });
    acciones::hacer(acciones::Encargo { modo, imagen, trozo, zona, monitor, en_seco });
    Ok(())
}

fn editar(ruta: &str) -> ExitCode {
    let turno = match orden::turno("irishot-editor") {
        Ok(Some(t)) => t,
        Ok(None) => return ExitCode::SUCCESS, // ya hay uno abierto
        Err(e) => return error(&e.to_string()),
    };
    let ruta = std::path::PathBuf::from(ruta);
    let hecho = ventana::correr(turno, "irishot-editor", || {
        std::thread::spawn(move || Ok((pantalla::enfocado()?, editor::Editor::abrir(&ruta)?)))
    })
    .and_then(|(_, e)| e.acabar());
    terminar("No se pudo editar la captura", hecho)
}

/// Si ha fallado, además se avisa en pantalla: casi nunca hay un terminal delante.
fn terminar(que: &str, r: Result<(), String>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            acciones::avisar(acciones::fallo(que, Some(&e)));
            error(&e)
        }
    }
}

fn error(e: &str) -> ExitCode {
    eprintln!("irishot: {e}");
    ExitCode::FAILURE
}
