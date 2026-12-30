//! Un solo menú a la vez: el que está abierto escucha en un socket, y el que llega después se lo dice y se va.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

/// Donde van el socket y lo temporal.
pub fn carpeta() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from)
}

pub struct Turno {
    pub escucha: UnixListener,
    _candado: File,
}

/// `None` si ya hay otro.
/// Cada ventana tiene el suyo (`irishot`, el menú; `irishot-editor`): con el editor abierto se puede capturar encima.
pub fn turno(cual: &str) -> std::io::Result<Option<Turno>> {
    let candado =
        OpenOptions::new().create(true).truncate(false).write(true).open(carpeta().join(format!("{cual}.lock")))?;
    if candado.try_lock().is_err() {
        return Ok(None);
    }
    let sitio = carpeta().join(format!("{cual}.sock"));
    _ = std::fs::remove_file(&sitio);
    let escucha = UnixListener::bind(sitio)?;
    escucha.set_nonblocking(true)?;
    Ok(Some(Turno { escucha, _candado: candado }))
}

/// Se lo dice al que esté abierto. `false` si no hay ninguno.
pub fn decir(que: &str) -> bool {
    let Ok(mut s) = UnixStream::connect(carpeta().join("irishot.sock")) else { return false };
    s.write_all(que.as_bytes()).is_ok()
}

/// Lo que ha dicho quien se ha conectado.
pub fn oir(mut s: UnixStream) -> String {
    let mut r = String::new();
    _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    _ = (&mut s).take(64).read_to_string(&mut r);
    r
}
