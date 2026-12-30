//! Los colores del escritorio (`~/.cache/osd-theme/colors.json`). Si no están, blanco y negro.

use egui::Color32;
use serde_json::Value;

#[derive(Clone, Copy)]
pub struct Tema {
    /// El fondo de la barra, con el que se apaga lo de detrás del editor.
    pub barra: Color32,
    pub error: Color32,
    pub panel: Color32,
    pub texto: Color32,
    pub tenue: Color32,
    pub acento: Color32,
    pub en_acento: Color32,
    pub claro: bool,
}

impl Tema {
    pub fn leer() -> Self {
        let casa = std::env::var("HOME").unwrap_or_default();
        let texto = std::fs::read_to_string(format!("{casa}/.cache/osd-theme/colors.json")).unwrap_or_default();
        Self::de(&serde_json::from_str(&texto).unwrap_or_default())
    }

    fn de(v: &Value) -> Self {
        let c = |k: &str, si_no: Color32| v[k].as_str().and_then(|s| Color32::from_hex(s).ok()).unwrap_or(si_no);
        Self {
            barra: c("bar", Color32::BLACK),
            error: c("error", Color32::from_rgb(0xff, 0x6b, 0x6b)),
            panel: c("panel", Color32::from_gray(20)),
            texto: c("fg", Color32::WHITE),
            tenue: c("dim", Color32::from_gray(140)),
            acento: c("accent", Color32::WHITE),
            en_acento: c("onAccent", Color32::BLACK),
            claro: v["mode"] == "light",
        }
    }

    /// Lo que separa y bordea.
    pub fn linea(&self) -> Color32 {
        self.texto.gamma_multiply(if self.claro { 0.16 } else { 0.15 })
    }
}
