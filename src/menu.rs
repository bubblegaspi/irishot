//! Los modos y qué se hace con las teclas. Sin nada de ventanas, para poder probarlo.

use crate::orden::carpeta;
use smithay_client_toolkit::seat::keyboard::Keysym as K;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    Captura,
    Video,
    Texto,
    Qr,
    Lens,
    Color,
}

impl Modo {
    pub const TODOS: [Self; 6] = [Self::Captura, Self::Video, Self::Texto, Self::Qr, Self::Lens, Self::Color];

    /// Como se dice en las órdenes.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Captura => "shot",
            Self::Video => "video",
            Self::Texto => "text",
            Self::Qr => "qr",
            Self::Lens => "lens",
            Self::Color => "color",
        }
    }

    pub fn leer(s: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|m| m.nombre() == s)
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Captura => "Captura",
            Self::Video => "Vídeo",
            Self::Texto => "Texto",
            Self::Qr => "QR",
            Self::Lens => "Lens",
            Self::Color => "Color",
        }
    }

    pub fn icono(self) -> &'static str {
        match self {
            Self::Captura => "\u{f0100}",
            Self::Video => "\u{f0567}",
            Self::Texto => "\u{f113d}",
            Self::Qr => "\u{f0432}",
            Self::Lens => "\u{f09f6}",
            Self::Color => "\u{f020a}",
        }
    }

    pub fn indice(self) -> usize {
        Self::TODOS.iter().position(|m| *m == self).unwrap_or(0)
    }

    /// El de al lado, dando la vuelta.
    pub fn mas(self, pasos: i32) -> Self {
        let n = Self::TODOS.len() as i32;
        Self::TODOS[(self.indice() as i32 + pasos).rem_euclid(n) as usize]
    }

    pub fn pista(self, grabando: bool) -> &'static str {
        match self {
            Self::Color => "Clic para copiar el color · Esc: cancelar",
            Self::Video if grabando => "Ya hay una grabación: Enter o arrastrar la detiene · Esc: cancelar",
            _ => "Arrastra para seleccionar · Enter: pantalla completa · Esc: cancelar",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pulsado {
    Cerrar,
    Poner(Modo),
    /// La pantalla entera, o en el modo color, lo que hay bajo el ratón.
    Aceptar,
    Nada,
}

pub fn tecla(k: K, modo: Modo, mayus: bool) -> Pulsado {
    let numeros = [K::_1, K::_2, K::_3, K::_4, K::_5, K::_6];
    let teclado_numerico = [K::KP_1, K::KP_2, K::KP_3, K::KP_4, K::KP_5, K::KP_6];
    match k {
        K::Escape => Pulsado::Cerrar,
        K::Return | K::KP_Enter => Pulsado::Aceptar,
        K::Tab if mayus => Pulsado::Poner(modo.mas(-1)),
        K::Right | K::Tab => Pulsado::Poner(modo.mas(1)),
        K::Left | K::ISO_Left_Tab => Pulsado::Poner(modo.mas(-1)),
        _ => numeros
            .iter()
            .position(|n| *n == k)
            .or_else(|| teclado_numerico.iter().position(|n| *n == k))
            .map_or(Pulsado::Nada, |i| Pulsado::Poner(Modo::TODOS[i])),
    }
}

fn recuerdo() -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    let casa = || std::env::var_os("HOME").map_or_else(carpeta, PathBuf::from);
    cache.unwrap_or_else(|| casa().join(".cache")).join("irishot-modo")
}

/// El que se usó la última vez.
pub fn recordado() -> Modo {
    std::fs::read_to_string(recuerdo()).ok().and_then(|s| Modo::leer(s.trim())).unwrap_or(Modo::Captura)
}

pub fn recordar(m: Modo) {
    let donde = recuerdo();
    if let Some(c) = donde.parent() {
        _ = std::fs::create_dir_all(c);
    }
    _ = std::fs::write(donde, m.nombre());
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_teclas_recorren_los_modos() {
        use Pulsado::*;
        assert_eq!(tecla(K::Right, Modo::Color, false), Poner(Modo::Captura));
        assert_eq!(tecla(K::Left, Modo::Captura, false), Poner(Modo::Color));
        assert_eq!(tecla(K::Tab, Modo::Video, true), Poner(Modo::Captura));
        assert_eq!(tecla(K::_4, Modo::Captura, false), Poner(Modo::Qr));
        assert_eq!(tecla(K::KP_Enter, Modo::Captura, false), Aceptar);
        assert_eq!(tecla(K::Escape, Modo::Captura, false), Cerrar);
        assert_eq!(tecla(K::_7, Modo::Captura, false), Nada);
    }

    #[test]
    fn los_nombres_van_y_vuelven() {
        for m in Modo::TODOS {
            assert_eq!(Modo::leer(m.nombre()), Some(m));
        }
        assert_eq!(Modo::leer("translate"), None);
    }
}
