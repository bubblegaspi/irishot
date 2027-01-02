//! Lo que se hace con lo marcado, ya sin la ventana.

use crate::menu::Modo;
use crate::orden::carpeta;
use crate::pantalla::{self, Monitor, Trozo};
use egui::ColorImage;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Los que graban la pantalla. El nombre de un proceso se corta en 15 letras.
const GRABADORES: [&str; 3] = ["wf-recorder", "wl-screenrec", "gpu-screen-reco"];

pub struct Encargo {
    pub modo: Modo,
    pub imagen: std::sync::Arc<ColorImage>,
    /// `None`: la pantalla entera.
    pub trozo: Option<Trozo>,
    /// Lo mismo en medidas del escritorio (`x,y AxB`), para grabar.
    pub zona: Option<String>,
    pub monitor: Monitor,
    pub en_seco: bool,
}

pub fn hacer(e: Encargo) {
    let entera = Trozo { x: 0, y: 0, ancho: e.imagen.resolution()[0], alto: e.imagen.resolution()[1] };
    let recorte = || pantalla::recortar(&e.imagen, e.trozo.unwrap_or(entera));
    let resultado = match e.modo {
        Modo::Captura => guardar(&recorte()),
        Modo::Video if grabando() => {
            parar();
            Ok(())
        }
        Modo::Video => grabar(e.zona.as_deref(), &e.monitor.nombre, e.en_seco),
        Modo::Texto => leer_texto(&recorte()),
        Modo::Qr => leer_qr(&recorte(), e.en_seco),
        Modo::Lens => buscar_en_lens(&recorte(), e.en_seco),
        Modo::Color => copiar_color(&e.imagen, e.trozo.unwrap_or(entera)),
    };
    if let Err(que) = resultado {
        avisar(fallo(&que, None));
    }
}

fn aviso(icono: &str, texto: &str, sub: Option<&str>) -> Value {
    let mut v = json!({"id": "capture-menu", "source": "capture", "icon": icono, "text": texto, "timeout": 3000});
    if let Some(s) = sub {
        v["subtitle"] = s.into();
    }
    v
}

pub fn fallo(texto: &str, sub: Option<&str>) -> Value {
    let mut v = aviso("\u{f0026}", texto, sub);
    v["level"] = "warning".into();
    v
}

/// Por irishell; sin ella, como notificación.
pub fn avisar(v: Value) {
    let json = v.to_string();
    let callado = |o: &mut Command| {
        o.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        o.status().is_ok_and(|s| s.success())
    };
    if callado(Command::new("irishell").args(["osd", &json])) {
        return;
    }
    let texto = v["text"].as_str().unwrap_or_default();
    // Una notificación normal no se puede pulsar para editar.
    let sub =
        if v["edit"].is_string() { "Copiada al portapapeles" } else { v["subtitle"].as_str().unwrap_or_default() };
    callado(Command::new("notify-send").args(["-a", "irishot", texto, sub]));
}

/// Lo que sale del editor: copiado y con su aviso, o además guardado como otra captura.
pub fn copiada(i: &RgbImage) -> Result<(), String> {
    let datos = png(i)?;
    copiar(&datos, Some("image/png"))?;
    // La miniatura del aviso.
    let guardada = carpeta().join("osd-capture-copied.png");
    std::fs::write(&guardada, &datos).map_err(|_| "No se pudo guardar la miniatura")?;
    let mut v = aviso("\u{f0100}", "Captura copiada", Some("Lista para pegar"));
    v["style"] = "capture".into();
    v["image"] = guardada.to_string_lossy().into_owned().into();
    v["timeout"] = 2200.into();
    avisar(v);
    Ok(())
}

fn png(i: &RgbImage) -> Result<Vec<u8>, String> {
    let mut b = Cursor::new(Vec::new());
    i.write_to(&mut b, ImageFormat::Png).map_err(|_| "No se pudo guardar la imagen")?;
    Ok(b.into_inner())
}

/// PPM binario, para zbarimg: lo lee como el PNG y no hay que comprimir ni descomprimir.
fn ppm(i: &RgbImage) -> Vec<u8> {
    let mut b = format!("P6\n{} {}\n255\n", i.width(), i.height()).into_bytes();
    b.extend_from_slice(i.as_raw());
    b
}

/// Lanza `orden` dándole `datos` y devuelve lo que escribe. `None` si no está instalada.
fn pasar(orden: &mut Command, datos: &[u8]) -> Result<std::process::Output, String> {
    let nombre = orden.get_program().to_string_lossy().into_owned();
    let mut h = orden.stdin(Stdio::piped()).spawn().map_err(|_| format!("Falta {nombre}"))?;
    if let Some(mut entrada) = h.stdin.take() {
        // Si se cierra antes de leerlo todo, ya lo dirá con su salida.
        _ = entrada.write_all(datos);
    }
    h.wait_with_output().map_err(|e| format!("{nombre}: {e}"))
}

fn copiar(datos: &[u8], tipo: Option<&str>) -> Result<(), String> {
    let mut o = Command::new("wl-copy");
    if let Some(t) = tipo {
        o.args(["--type", t]);
    }
    // Se queda sirviendo lo copiado: sin salidas que esperar.
    pasar(o.stdout(Stdio::null()).stderr(Stdio::null()), datos).map(|_| ())
}

fn casa() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from)
}

/// `AAAA-MM-DD_HH-MM-SS`, en la hora de aquí.
fn fecha() -> String {
    // SAFETY: `tm` es solo números y un puntero que puede ser nulo; `localtime_r` la rellena.
    let t = unsafe {
        let ahora = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&ahora, &mut t);
        t
    };
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}

/// Una carpeta del usuario («PICTURES», «VIDEOS»), como la diga `user-dirs.dirs`; si no dice nada, `si_no` en casa.
fn carpeta_de(cual: &str, si_no: &str) -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| casa().join(".config"), PathBuf::from);
    let texto = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    de_user_dirs(&texto, cual, &casa()).unwrap_or_else(|| casa().join(si_no))
}

/// La línea `XDG_<cual>_DIR="$HOME/…"`. Solo valen las rutas enteras, y la casa sola quiere decir que no hay.
fn de_user_dirs(texto: &str, cual: &str, casa: &Path) -> Option<PathBuf> {
    let clave = format!("XDG_{cual}_DIR=");
    let valor = texto.lines().rev().find_map(|l| l.trim().strip_prefix(&clave))?.trim_matches('"');
    let ruta = match valor.strip_prefix("$HOME") {
        Some(resto) => casa.join(resto.trim_start_matches('/')),
        None => PathBuf::from(valor),
    };
    (ruta.is_absolute() && ruta != casa).then_some(ruta)
}

/// Un archivo nuevo en esa carpeta, sin pisar otro del mismo segundo.
fn nuevo(d: PathBuf, nombre: &str, extension: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&d).map_err(|_| format!("No se pudo crear {}", d.display()))?;
    let base = format!("{nombre}_{}", fecha());
    let mut f = d.join(format!("{base}.{extension}"));
    let mut n = 2;
    while f.exists() {
        f = d.join(format!("{base}_{n}.{extension}"));
        n += 1;
    }
    Ok(f)
}

/// Se guarda, se copia y se avisa. Con el mismo `id` que usa quien vigile la carpeta, para que no salgan dos.
pub fn guardar(i: &RgbImage) -> Result<(), String> {
    let datos = png(i)?;
    let f = nuevo(carpeta_de("PICTURES", "Pictures").join("Screenshots"), "screenshot", "png")?;
    std::fs::write(&f, &datos).map_err(|_| "No se pudo guardar la captura")?;
    println!("{}", f.display());
    copiar(&datos, Some("image/png"))?;
    let ruta = f.to_string_lossy();
    let mut v = aviso("\u{f0100}", "Captura guardada", Some("Clic para editarla"));
    v["id"] = "capture".into();
    v["style"] = "capture".into();
    v["image"] = ruta.as_ref().into();
    v["edit"] = ruta.as_ref().into();
    v["timeout"] = 5000.into();
    avisar(v);
    Ok(())
}

fn corto(s: &str) -> String {
    let una = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c: String = una.chars().take(60).collect();
    if c.len() < una.len() {
        c.push('…');
    }
    c
}

/// Letras oscuras sobre claro y más grandes, que es como mejor las lee tesseract.
fn para_leer(i: &RgbImage) -> Vec<u8> {
    let mut g = image::imageops::grayscale(i);
    let suma: u64 = g.pixels().map(|p| p.0[0] as u64).sum();
    if suma < 128 * (g.width() as u64 * g.height() as u64) {
        image::imageops::invert(&mut g);
    }
    // El doble, sin pasarse con lo que ya es grande.
    let veces = (2400.0 / g.width().max(g.height() * 2).max(1) as f32).clamp(1.0, 2.0);
    let (a, b) = ((g.width() as f32 * veces) as u32, (g.height() as f32 * veces) as u32);
    let g = image::imageops::resize(&g, a, b, image::imageops::FilterType::CatmullRom);
    // Con un margen alrededor: pegadas al borde se pierden letras.
    let mut con_margen = image::GrayImage::from_pixel(a + 40, b + 40, image::Luma([255]));
    image::imageops::replace(&mut con_margen, &g, 20, 20);
    let mut salida = Cursor::new(Vec::new());
    _ = DynamicImage::ImageLuma8(con_margen).write_to(&mut salida, ImageFormat::Png);
    salida.into_inner()
}

/// Los idiomas en los que leer, de los que tenga tesseract.
fn idiomas() -> String {
    let lista = Command::new("tesseract").arg("--list-langs").stderr(Stdio::null()).output();
    elegir_idiomas(&lista.map_or_else(|_| String::new(), |o| String::from_utf8_lossy(&o.stdout).into_owned()))
}

/// Español, inglés y japonés si están; si no hay ninguno de los tres, todos los que haya.
fn elegir_idiomas(lista: &str) -> String {
    // La primera línea es el título, y `osd` no es un idioma.
    let hay: Vec<&str> = lista.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && *l != "osd").collect();
    let preferidos: Vec<&str> = ["spa", "eng", "jpn"].into_iter().filter(|p| hay.contains(p)).collect();
    let usar = if preferidos.is_empty() { hay } else { preferidos };
    if usar.is_empty() { "eng".into() } else { usar.join("+") }
}

fn leer_texto(i: &RgbImage) -> Result<(), String> {
    let mut o = Command::new("tesseract");
    o.args(["stdin", "stdout", "-l", &idiomas()]).stdout(Stdio::piped()).stderr(Stdio::null());
    let r = pasar(&mut o, &para_leer(i))?;
    if !r.status.success() {
        return Err("tesseract no ha podido leerlo".into());
    }
    let texto = String::from_utf8_lossy(&r.stdout).trim().to_owned();
    if texto.is_empty() {
        return Err("No se encontró texto".into());
    }
    copiar(texto.as_bytes(), None)?;
    avisar(aviso("\u{f014c}", "Texto copiado", Some(&corto(&texto))));
    Ok(())
}

fn leer_qr(i: &RgbImage, en_seco: bool) -> Result<(), String> {
    let mut o = Command::new("zbarimg");
    o.args(["--quiet", "--raw", "-Sdisable", "-Sqrcode.enable", "-"]).stdout(Stdio::piped()).stderr(Stdio::null());
    let r = pasar(&mut o, &ppm(i))?;
    let salida = String::from_utf8_lossy(&r.stdout);
    let dato = salida.lines().next().unwrap_or_default().trim();
    if dato.is_empty() {
        return Err("No se encontró ningún QR".into());
    }
    copiar(dato.as_bytes(), None)?;
    if dato.starts_with("http://") || dato.starts_with("https://") {
        avisar(aviso("\u{f0432}", "QR copiado, abriendo enlace", Some(&corto(dato))));
        abrir(dato, en_seco)?;
    } else {
        avisar(aviso("\u{f0432}", "QR copiado", Some(&corto(dato))));
    }
    Ok(())
}

/// Suelto, para que no muera con este programa.
fn suelto(o: &mut Command) -> Result<(), String> {
    let nombre = o.get_program().to_string_lossy().into_owned();
    o.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    o.spawn().map(|_| ()).map_err(|_| format!("Falta {nombre}"))
}

fn abrir(que: &str, en_seco: bool) -> Result<(), String> {
    if en_seco {
        println!("xdg-open {que}");
        return Ok(());
    }
    suelto(Command::new("xdg-open").arg(que))
}

fn base64(b: &[u8]) -> String {
    const LETRAS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for t in b.chunks(3) {
        let n = t.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            s.push(if i <= t.len() { LETRAS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// Una página que sube la imagen a Google Lens al abrirse. Es lo único que sale del equipo, y solo si se elige.
fn pagina_de_lens(png: &[u8]) -> String {
    format!(
        r#"<!doctype html>
<meta charset="utf-8">
<title>Google Lens</title>
<body style="font-family:sans-serif;background:#202124;color:#e8eaed">Subiendo a Google Lens…
<form id="f" method="POST" enctype="multipart/form-data" action="https://lens.google.com/v3/upload?hl=en&re=df&ep=gsbubb">
  <input type="file" name="encoded_image" id="i" hidden>
</form>
<script>
const bin = atob("{}");
const bytes = Uint8Array.from(bin, c => c.charCodeAt(0));
const dt = new DataTransfer();
dt.items.add(new File([bytes], "screenshot.png", {{type: "image/png"}}));
document.getElementById("i").files = dt.files;
const f = document.getElementById("f");
f.action += "&st=" + Date.now();
f.submit();
</script>
"#,
        base64(png)
    )
}

fn buscar_en_lens(i: &RgbImage, en_seco: bool) -> Result<(), String> {
    let pagina = carpeta().join(format!("irishot-lens-{}.html", std::process::id()));
    // Solo para quien la ha hecho: lleva la captura dentro.
    let mut a = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&pagina)
        .map_err(|_| "No se pudo preparar la búsqueda")?;
    a.write_all(pagina_de_lens(&png(i)?).as_bytes()).map_err(|_| "No se pudo preparar la búsqueda")?;
    if en_seco {
        println!("{}", pagina.display());
        return Ok(());
    }
    abrir(&pagina.to_string_lossy(), false)?;
    // El navegador tarda en leerla; después, fuera.
    suelto(Command::new("sh").args(["-c", "sleep 30; rm -f \"$1\"", "sh"]).arg(&pagina))
}

fn copiar_color(i: &ColorImage, t: Trozo) -> Result<(), String> {
    let p = i.pixels()[t.y * i.resolution()[0] + t.x];
    let hex = format!("#{:02X}{:02X}{:02X}", p.r(), p.g(), p.b());
    println!("{hex}");
    copiar(hex.as_bytes(), None)?;
    avisar(aviso("\u{f0447}", "Color copiado", Some(&hex)));
    Ok(())
}

/// Los procesos que están grabando.
fn grabadores() -> Vec<i32> {
    let Ok(d) = std::fs::read_dir("/proc") else { return Vec::new() };
    d.flatten()
        .filter_map(|e| {
            let pid: i32 = e.file_name().to_str()?.parse().ok()?;
            let nombre = std::fs::read_to_string(e.path().join("comm")).ok()?;
            GRABADORES.contains(&nombre.trim_end()).then_some(pid)
        })
        .collect()
}

pub fn grabando() -> bool {
    !grabadores().is_empty()
}

fn parar() {
    for pid in grabadores() {
        // SAFETY: solo manda una señal; si ya no está, falla sin más.
        unsafe { libc::kill(pid, libc::SIGINT) };
    }
}

/// Este programa pasa a ser el que graba: lo encuentran por su nombre el punto de la barra y el que lo para.
fn grabar(zona: Option<&str>, monitor: &str, en_seco: bool) -> Result<(), String> {
    let f = nuevo(carpeta_de("VIDEOS", "Videos"), "grabacion", "mp4")?;
    let mut o = Command::new("wf-recorder");
    o.arg("-f").arg(&f);
    match zona {
        Some(z) => o.args(["-g", z]),
        None => o.args(["-o", monitor]),
    };
    if en_seco {
        let args: Vec<_> = o.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        println!("wf-recorder {}", args.join(" "));
        return Ok(());
    }
    let e = crate::gl::sin_heredar(&mut o).stdin(Stdio::null()).exec();
    Err(format!("No se pudo grabar (wf-recorder: {e})"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_carpetas_salen_de_user_dirs() {
        let casa = Path::new("/home/x");
        let texto = "# c\nXDG_PICTURES_DIR=\"$HOME/Imágenes\"\nXDG_VIDEOS_DIR=\"/mnt/v\"\nXDG_MUSIC_DIR=\"$HOME/\"\n";
        let de = |cual| de_user_dirs(texto, cual, casa);
        assert_eq!(de("PICTURES"), Some("/home/x/Imágenes".into()));
        assert_eq!(de("VIDEOS"), Some("/mnt/v".into()));
        assert_eq!((de("MUSIC"), de("DESKTOP")), (None, None));
    }

    #[test]
    fn lee_en_los_idiomas_que_haya() {
        assert_eq!(elegir_idiomas("List (4):\neng\njpn\nosd\nspa\n"), "spa+eng+jpn");
        assert_eq!(elegir_idiomas("List (3):\ndeu\nfra\nosd\n"), "deu+fra");
        assert_eq!(elegir_idiomas(""), "eng");
    }

    #[test]
    fn base64_como_el_de_siempre() {
        for (de, a) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(de.as_bytes()), a);
        }
    }

    #[test]
    fn el_aviso_no_es_largo() {
        assert_eq!(corto("a  b\nc"), "a b c");
        assert_eq!(corto(&"ñ".repeat(70)).chars().count(), 61);
    }

    #[test]
    fn el_ppm_lleva_la_cabecera_y_los_bytes_tal_cual() {
        let i = RgbImage::from_raw(2, 1, vec![1, 2, 3, 10, 11, 12]).unwrap();
        assert_eq!(ppm(&i), b"P6\n2 1\n255\n\x01\x02\x03\x0a\x0b\x0c");
    }

    #[test]
    fn lee_letras_claras_sobre_oscuro_dandoles_la_vuelta() {
        let oscura = RgbImage::from_pixel(10, 10, image::Rgb([10, 10, 10]));
        let lista = image::load_from_memory(&para_leer(&oscura)).unwrap().to_luma8();
        assert_eq!(lista.dimensions(), (60, 60));
        assert_eq!(lista.get_pixel(30, 30).0[0], 245);
    }
}
