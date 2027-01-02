//! El monitor donde se está y su imagen congelada.

use egui::{Color32, ColorImage};
use serde_json::Value;
use std::process::{Command, Stdio};

#[derive(Debug, PartialEq)]
pub struct Monitor {
    pub nombre: String,
    /// Dónde está en el escritorio, en medidas lógicas.
    pub x: i32,
    pub y: i32,
}

pub fn enfocado() -> Result<Monitor, String> {
    let o = Command::new("hyprctl").args(["monitors", "-j"]).output().map_err(|e| format!("hyprctl: {e}"))?;
    de_hyprctl(&o.stdout).ok_or_else(|| "Hyprland no dice en qué monitor estás".into())
}

fn de_hyprctl(json: &[u8]) -> Option<Monitor> {
    let v: Value = serde_json::from_slice(json).ok()?;
    let l = v.as_array()?;
    let m = l.iter().find(|m| m["focused"] == true).or_else(|| l.first())?;
    Some(Monitor { nombre: m["name"].as_str()?.into(), x: m["x"].as_i64()? as i32, y: m["y"].as_i64()? as i32 })
}

/// La imagen del monitor, en píxeles de verdad. Sin comprimir y sin pasar por el disco, que es lo más rápido.
pub fn congelar(monitor: &str) -> Result<ColorImage, String> {
    let mut o = Command::new("grim");
    o.args(["-t", "ppm", "-o", monitor, "-"]).stdin(Stdio::null());
    let o = crate::gl::sin_heredar(&mut o).output().map_err(|e| format!("Falta grim: {e}"))?;
    de_ppm(&o.stdout).ok_or_else(|| "grim no ha dado la imagen".into())
}

/// El PPM binario que escribe grim: `P6`, ancho, alto, 255 y tres bytes por píxel.
fn de_ppm(b: &[u8]) -> Option<ColorImage> {
    let mut i = 0;
    let mut palabra = || {
        while b.get(i)?.is_ascii_whitespace() {
            i += 1;
        }
        let desde = i;
        while !b.get(i)?.is_ascii_whitespace() {
            i += 1;
        }
        std::str::from_utf8(&b[desde..i]).ok()
    };
    if palabra()? != "P6" {
        return None;
    }
    let (ancho, alto): (usize, usize) = (palabra()?.parse().ok()?, palabra()?.parse().ok()?);
    if palabra()? != "255" {
        return None;
    }
    let datos = b.get(i + 1..)?;
    let bytes = ancho.checked_mul(alto)?.checked_mul(3)?;
    if bytes == 0 || datos.len() < bytes {
        return None;
    }
    let pixeles = datos[..bytes].chunks_exact(3).map(|p| Color32::from_rgb(p[0], p[1], p[2])).collect();
    Some(ColorImage::new([ancho, alto], pixeles))
}

/// Un trozo, en píxeles de la imagen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trozo {
    pub x: usize,
    pub y: usize,
    pub ancho: usize,
    pub alto: usize,
}

/// Lo que se ha marcado, en medidas de la ventana, pasado a píxeles de la imagen y sin salirse de ella.
pub fn trozo(marcado: egui::Rect, escala: f32, imagen: [usize; 2]) -> Trozo {
    let en = |v: f32, tope: usize| ((v * escala).round().max(0.0) as usize).min(tope);
    let x = en(marcado.min.x, imagen[0] - 1);
    let y = en(marcado.min.y, imagen[1] - 1);
    let ancho = en(marcado.width(), imagen[0] - x).max(1);
    let alto = en(marcado.height(), imagen[1] - y).max(1);
    Trozo { x, y, ancho, alto }
}

/// Los bytes RGB de ese trozo.
pub fn recortar(imagen: &ColorImage, t: Trozo) -> image::RgbImage {
    let ancho = imagen.resolution()[0];
    let mut r = image::RgbImage::new(t.ancho as u32, t.alto as u32);
    // Por filas enteras: píxel a píxel cuesta varias veces más.
    let filas = imagen.pixels().chunks_exact(ancho).skip(t.y);
    for (destino, fila) in r.chunks_exact_mut(t.ancho * 3).zip(filas) {
        for (d, p) in destino.chunks_exact_mut(3).zip(&fila[t.x..t.x + t.ancho]) {
            d.copy_from_slice(&p.to_array()[..3]);
        }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use egui::{Rect, pos2, vec2};

    #[test]
    fn lee_el_ppm_de_grim() {
        let i = de_ppm(b"P6\n2 1\n255\n\x01\x02\x03\x0a\x0b\x0c").unwrap();
        assert_eq!(i.resolution(), [2, 1]);
        assert_eq!(i.pixels()[1], Color32::from_rgb(10, 11, 12));
        assert!(de_ppm(b"P6\n2 2\n255\n\x01\x02\x03").is_none());
        assert!(de_ppm(b"").is_none() && de_ppm(b"P5\n1 1\n255\n\x00").is_none());
    }

    #[test]
    fn recorta_en_pixeles_de_verdad() {
        let r = |x, y, a, b| Rect::from_min_size(pos2(x, y), vec2(a, b));
        assert_eq!(trozo(r(10.0, 20.0, 30.0, 40.0), 1.5, [3000, 2000]), Trozo { x: 15, y: 30, ancho: 45, alto: 60 });
        assert_eq!(trozo(r(90.0, 90.0, 50.0, 50.0), 1.0, [100, 100]), Trozo { x: 90, y: 90, ancho: 10, alto: 10 });
        assert_eq!(trozo(r(200.0, -5.0, 1.0, 1.0), 1.0, [100, 100]), Trozo { x: 99, y: 0, ancho: 1, alto: 1 });
    }

    #[test]
    fn elige_el_monitor_enfocado() {
        let j = br#"[{"name":"DP-1","x":1920,"y":0,"focused":false},{"name":"DP-3","x":0,"y":0,"focused":true}]"#;
        assert_eq!(de_hyprctl(j), Some(Monitor { nombre: "DP-3".into(), x: 0, y: 0 }));
    }

    #[test]
    fn recorta_un_trozo_de_dentro() {
        let pixeles = (0..4 * 3).map(|n| Color32::from_rgb(n, 100 + n, 200 + n)).collect();
        let r = recortar(&ColorImage::new([4, 3], pixeles), Trozo { x: 1, y: 1, ancho: 2, alto: 2 });
        assert_eq!(r.dimensions(), (2, 2));
        let bytes: Vec<u8> = [5, 6, 9, 10].into_iter().flat_map(|n| [n, 100 + n, 200 + n]).collect();
        assert_eq!(r.into_raw(), bytes);
    }
}
