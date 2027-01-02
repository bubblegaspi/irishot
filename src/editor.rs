//! El editor de una captura: flechas, cajas, texto, difuminado y lápiz sobre ella, y después copiarla o guardarla como otra. La
//! original se queda como estaba.

use crate::acciones;
use crate::lamina::{self, Borrones, Clase, Marca, Sitio};
use crate::pintar;
use crate::tema::Tema;
use crate::ventana::{Cuadro, Paso, Pieza, Suceso, Tecla};
use egui::{
    Align2, Color32, ColorImage, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, pos2, vec2,
};
use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use smithay_client_toolkit::seat::keyboard::Keysym as K;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

const HERRAMIENTAS: [(Clase, &str, &str); 5] = [
    (Clase::Flecha, "\u{e006}", "Flecha"),
    (Clase::Caja, "\u{e007}", "Caja"),
    (Clase::Texto, "\u{e008}", "Texto"),
    (Clase::Difuminar, "\u{e009}", "Difuminar"),
    (Clase::Lapiz, "\u{e00a}", "Lápiz"),
];
const TINTAS: [Color32; 6] = [
    Color32::from_rgb(0xff, 0x3b, 0x30),
    Color32::from_rgb(0xff, 0xcc, 0x00),
    Color32::from_rgb(0x34, 0xc7, 0x59),
    Color32::from_rgb(0x0a, 0x84, 0xff),
    Color32::from_rgb(0xff, 0xff, 0xff),
    Color32::from_rgb(0x11, 0x11, 0x11),
];
const GROSORES: [f32; 3] = [4.0, 7.0, 12.0];
/// Lo que dura el «otra vez para descartar».
const DUDA: f64 = 3.0;
/// Una flecha, una caja o un difuminado más cortos no cuentan; con el lápiz vale hasta un punto.
const MINIMO: f32 = 6.0;
/// Lo que tiene que moverse el lápiz, en píxeles de la imagen, para apuntar otro punto.
const PASO: f32 = 1.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Salida {
    Copiar,
    Guardar,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Boton {
    Herramienta(usize),
    Tinta(usize),
    Grosor(usize),
    Deshacer,
    Rehacer,
    Guardar,
    Copiar,
}

impl Boton {
    /// Lo que mide de ancho en la barra; el alto es el mismo para todos.
    fn ancho(self) -> f32 {
        match self {
            Self::Tinta(_) => 28.0,
            Self::Grosor(_) => 30.0,
            _ => 40.0,
        }
    }

    /// El icono y el nombre de los que los tienen, y cuál es su globo.
    fn icono(self) -> Option<(usize, &'static str, &'static str)> {
        let n = HERRAMIENTAS.len();
        match self {
            Self::Herramienta(i) => Some((i, HERRAMIENTAS[i].1, HERRAMIENTAS[i].2)),
            Self::Deshacer => Some((n, "\u{e00b}", "Deshacer")),
            Self::Rehacer => Some((n + 1, "\u{e00c}", "Rehacer")),
            Self::Guardar => Some((n + 2, "\u{e00d}", "Guardar")),
            Self::Copiar => Some((n + 3, "\u{e00e}", "Copiar")),
            Self::Tinta(_) | Self::Grosor(_) => None,
        }
    }
}

/// Los botones con icono: las herramientas y cuatro más.
const GLOBOS: usize = HERRAMIENTAS.len() + 4;
/// Lo que tarda en verse el nombre de un botón, y en irse.
const GLOBO: f32 = 0.18;

/// El texto que se está escribiendo, y por dónde va el cursor (en letras).
struct Escrito {
    marca: Marca,
    cursor: usize,
}

impl Escrito {
    fn byte(&self) -> usize {
        self.marca.texto.char_indices().nth(self.cursor).map_or(self.marca.texto.len(), |(i, _)| i)
    }

    fn escribir(&mut self, s: &str) {
        let limpio: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let en = self.byte();
        self.marca.texto.insert_str(en, &limpio);
        self.cursor += limpio.chars().count();
    }

    /// Las teclas de moverse y borrar. `false` si no es ninguna.
    fn mover(&mut self, k: K) -> bool {
        let n = self.marca.texto.chars().count();
        match k {
            K::Left => self.cursor = self.cursor.saturating_sub(1),
            K::Right => self.cursor = (self.cursor + 1).min(n),
            K::Home => self.cursor = 0,
            K::End => self.cursor = n,
            K::BackSpace if self.cursor > 0 => {
                self.cursor -= 1;
                let en = self.byte();
                self.marca.texto.remove(en);
            }
            K::Delete if self.cursor < n => {
                let en = self.byte();
                self.marca.texto.remove(en);
            }
            K::BackSpace | K::Delete => {}
            _ => return false,
        }
        true
    }
}

pub struct Editor {
    imagen: Arc<ColorImage>,
    foto: Option<TextureHandle>,
    borrones: Borrones,
    tema: Tema,
    herramienta: usize,
    tinta: usize,
    grosor: usize,
    marcas: Vec<Marca>,
    deshechas: Vec<Marca>,
    borrador: Option<Marca>,
    escrito: Option<Escrito>,
    /// Se ha pulsado Esc una vez habiendo marcas.
    duda: Option<f64>,
    pedida: Option<Salida>,
    hecha: Option<(Salida, image::RgbImage)>,
    fallo: Option<String>,
    cerrar: bool,

    raton: Option<Pos2>,
    /// Dónde ha quedado la imagen y cada botón en el último cuadro.
    sitio: Sitio,
    marco: Rect,
    botones: Vec<(Rect, Boton)>,
    /// Cuánto se ve el nombre de cada botón.
    globos: [Paso; GLOBOS],
    ahora: f64,
}

impl Editor {
    pub fn abrir(ruta: &Path) -> Result<Self, String> {
        let i = image::open(ruta).map_err(|e| format!("No se pudo abrir {}: {e}", ruta.display()))?.to_rgba8();
        let (ancho, alto) = i.dimensions();
        if ancho.max(alto) > 16384 {
            return Err("La imagen es demasiado grande".into());
        }
        Ok(Self::nuevo(ColorImage::from_rgba_unmultiplied([ancho as usize, alto as usize], i.as_raw())))
    }

    fn nuevo(imagen: ColorImage) -> Self {
        Self {
            imagen: Arc::new(imagen),
            foto: None,
            borrones: Borrones::default(),
            tema: Tema::leer(),
            herramienta: 0,
            tinta: 0,
            grosor: 1,
            marcas: Vec::new(),
            deshechas: Vec::new(),
            borrador: None,
            escrito: None,
            duda: None,
            pedida: None,
            hecha: None,
            fallo: None,
            cerrar: false,
            raton: None,
            sitio: Sitio { origen: Pos2::ZERO, k: 1.0 },
            marco: Rect::NOTHING,
            botones: Vec::new(),
            globos: [Paso::fijo(0.0); GLOBOS],
            ahora: 0.0,
        }
    }

    /// Lo que queda por hacer con la ventana ya cerrada.
    pub fn acabar(self) -> Result<(), String> {
        match self.hecha {
            Some((Salida::Copiar, i)) => acciones::copiada(&i),
            Some((Salida::Guardar, i)) => acciones::guardar(&i),
            None => Ok(()),
        }
    }

    fn anadir(&mut self, m: Marca) {
        self.marcas.push(m);
        self.deshechas.clear();
        self.duda = None;
    }

    fn deshacer(&mut self) {
        if let Some(m) = self.marcas.pop() {
            self.deshechas.push(m);
        }
    }

    fn rehacer(&mut self) {
        if let Some(m) = self.deshechas.pop() {
            self.marcas.push(m);
        }
    }

    /// El texto a medias pasa a ser una marca, si dice algo.
    fn cerrar_texto(&mut self) {
        if let Some(mut e) = self.escrito.take() {
            e.marca.texto = e.marca.texto.trim().to_owned();
            if !e.marca.texto.is_empty() {
                self.anadir(e.marca);
            }
        }
    }

    fn salir(&mut self) {
        let hay_duda = self.duda.is_some_and(|d| self.ahora - d < DUDA);
        if self.marcas.is_empty() || hay_duda {
            self.cerrar = true;
        } else {
            self.duda = Some(self.ahora);
        }
    }

    fn pedir(&mut self, s: Salida) {
        self.cerrar_texto();
        self.fallo = None;
        self.pedida = Some(s);
    }

    fn pulsar(&mut self, b: Boton) {
        match b {
            Boton::Herramienta(i) => {
                self.cerrar_texto();
                self.herramienta = i;
            }
            Boton::Tinta(i) => self.tinta = i,
            Boton::Grosor(i) => self.grosor = i,
            Boton::Deshacer => self.deshacer(),
            Boton::Rehacer => self.rehacer(),
            Boton::Guardar => self.pedir(Salida::Guardar),
            Boton::Copiar => self.pedir(Salida::Copiar),
        }
        self.poner_tinta();
    }

    /// El color y el grosor que se elijan valen para lo que se está escribiendo.
    fn poner_tinta(&mut self) {
        let (tinta, grosor) = (TINTAS[self.tinta], GROSORES[self.grosor]);
        if let Some(e) = &mut self.escrito {
            (e.marca.tinta, e.marca.grosor) = (tinta, grosor);
        }
    }

    /// El punto de la imagen que hay bajo ese de la ventana, sin salirse de ella.
    fn en_la_imagen(&self, p: Pos2) -> Pos2 {
        let [ancho, alto] = self.imagen.resolution();
        let q = (p - self.sitio.origen) / self.sitio.k;
        pos2(q.x.clamp(0.0, ancho as f32), q.y.clamp(0.0, alto as f32))
    }

    fn apretar(&mut self, p: Pos2) {
        if let Some(b) = self.botones.iter().find(|(r, _)| r.contains(p)).map(|b| b.1) {
            return self.pulsar(b);
        }
        if !self.marco.contains(p) {
            return self.cerrar_texto();
        }
        let clase = HERRAMIENTAS[self.herramienta].0;
        if self.escrito.is_some() {
            self.cerrar_texto();
            if clase == Clase::Texto {
                return;
            }
        }
        let en = self.en_la_imagen(p);
        let mut marca = Marca {
            clase,
            a: en,
            b: en,
            tinta: TINTAS[self.tinta],
            grosor: GROSORES[self.grosor],
            texto: String::new(),
            trazo: if clase == Clase::Lapiz { vec![en] } else { Vec::new() },
        };
        if clase == Clase::Texto {
            marca.a.y -= marca.letra() * 0.6;
            self.escrito = Some(Escrito { marca, cursor: 0 });
        } else {
            self.borrador = Some(marca);
        }
    }

    fn soltar(&mut self) {
        if let Some(m) = self.borrador.take()
            && (m.clase == Clase::Lapiz || m.a.distance(m.b) >= MINIMO)
        {
            self.anadir(m);
        }
    }

    fn tecla(&mut self, t: Tecla) {
        if let Some(e) = &mut self.escrito {
            match t.cual {
                K::Escape => self.escrito = None,
                K::Return | K::KP_Enter => self.cerrar_texto(),
                K::v | K::V if t.control => {
                    if let Ok(o) = Command::new("wl-paste").args(["-n", "-t", "text"]).output() {
                        e.escribir(&String::from_utf8_lossy(&o.stdout));
                    }
                }
                k if e.mover(k) => {}
                _ if !t.control && t.texto.chars().any(|c| !c.is_control()) => e.escribir(&t.texto),
                _ => {}
            }
            return;
        }
        match t.cual {
            K::Escape => self.salir(),
            K::z | K::Z if t.control && t.mayus => self.rehacer(),
            K::z | K::Z if t.control => self.deshacer(),
            K::y | K::Y if t.control => self.rehacer(),
            K::s | K::S if t.control => self.pedir(Salida::Guardar),
            K::c | K::C if t.control => self.pedir(Salida::Copiar),
            K::Return | K::KP_Enter => self.pedir(Salida::Copiar),
            K::_1 | K::KP_1 => self.herramienta = 0,
            K::_2 | K::KP_2 => self.herramienta = 1,
            K::_3 | K::KP_3 => self.herramienta = 2,
            K::_4 | K::KP_4 => self.herramienta = 3,
            K::_5 | K::KP_5 => self.herramienta = 4,
            K::plus | K::KP_Add => self.grosor = (self.grosor + 1).min(GROSORES.len() - 1),
            K::minus | K::KP_Subtract => self.grosor = self.grosor.saturating_sub(1),
            _ => {}
        }
    }

    /// El texto a medias, con su caja y el cursor.
    fn escribiendo(&self, p: &Painter) {
        let Some(e) = &self.escrito else { return };
        let k = self.sitio.k;
        let fuente = lamina::letra((e.marca.letra() * k).max(1.0));
        let antes = e.marca.texto[..e.byte()].to_owned();
        let ancho = |s: String| p.layout_no_wrap(s, fuente.clone(), e.marca.tinta).size();
        let todo = ancho(e.marca.texto.clone());
        let en = self.sitio.de(e.marca.a);
        let caja = Rect::from_min_size(en, vec2(todo.x.max(8.0), todo.y)).expand(6.0);
        p.rect_filled(caja, 6.0, Color32::from_black_alpha(64));
        p.rect_stroke(caja, 6.0, Stroke::new(1.0, e.marca.tinta.gamma_multiply(0.7)), StrokeKind::Inside);
        p.text(en, Align2::LEFT_TOP, &e.marca.texto, fuente.clone(), e.marca.tinta);
        let x = en.x + ancho(antes).x + 1.0;
        p.line_segment([pos2(x, en.y), pos2(x, en.y + todo.y)], Stroke::new(1.5, e.marca.tinta));
    }

    /// Las herramientas, abajo, y la pista. `true`: algún nombre se está fundiendo.
    fn barra(&mut self, p: &Painter, todo: Rect) -> bool {
        let t = self.tema;
        // `None`: la raya que separa.
        let mut cosas: Vec<Option<Boton>> = (0..HERRAMIENTAS.len()).map(|i| Some(Boton::Herramienta(i))).collect();
        cosas.push(None);
        cosas.extend((0..TINTAS.len()).map(|i| Some(Boton::Tinta(i))));
        cosas.push(None);
        cosas.extend((0..GROSORES.len()).map(|i| Some(Boton::Grosor(i))));
        cosas.push(None);
        cosas.extend([Some(Boton::Deshacer), Some(Boton::Rehacer), None]);
        cosas.extend([Some(Boton::Guardar), Some(Boton::Copiar)]);

        let mide = |c: &Option<Boton>| c.map_or(1.0, Boton::ancho);
        let ancho: f32 = cosas.iter().map(mide).sum::<f32>() + 4.0 * (cosas.len() - 1) as f32 + 16.0;
        let arriba = todo.max.y - 72.0 - 56.0;
        let caja = Rect::from_min_size(pos2((todo.center().x - ancho / 2.0).round(), arriba), vec2(ancho, 56.0));
        pintar::vidrio(p, caja, 28.0, &t);

        self.botones.clear();
        let mut x = caja.min.x + 8.0;
        let medio = caja.center().y;
        for cosa in cosas {
            let ancho = mide(&cosa);
            let r = Rect::from_min_size(pos2(x, medio - 20.0), vec2(ancho, 40.0));
            x += ancho + 4.0;
            let Some(boton) = cosa else {
                p.rect_filled(Rect::from_center_size(r.center(), vec2(1.0, 24.0)), 0.0, t.linea());
                continue;
            };
            self.botones.push((r, boton));
            let encima = self.raton.is_some_and(|q| r.contains(q));
            let puesto = match boton {
                Boton::Herramienta(i) => i == self.herramienta,
                Boton::Grosor(i) => i == self.grosor,
                Boton::Copiar => true,
                _ => false,
            };
            let apagado = match boton {
                Boton::Deshacer => self.marcas.is_empty(),
                Boton::Rehacer => self.deshechas.is_empty(),
                _ => false,
            };
            let fondo = if puesto { Some(t.acento) } else { (encima && !apagado).then(|| t.texto.gamma_multiply(0.2)) };
            let color = if puesto { t.en_acento } else { t.texto };
            if let Boton::Tinta(i) = boton {
                let borroso = HERRAMIENTAS[self.herramienta].0 == Clase::Difuminar;
                let tono = |c: Color32| if borroso { c.gamma_multiply(0.35) } else { c };
                p.circle_filled(r.center(), 9.0, tono(TINTAS[i]));
                if i == self.tinta {
                    p.circle_stroke(r.center(), 10.0, Stroke::new(2.0, tono(t.panel)));
                    p.circle_stroke(r.center(), 12.0, Stroke::new(2.0, tono(t.texto)));
                } else {
                    p.circle_stroke(r.center(), 9.5, Stroke::new(1.0, tono(t.linea())));
                }
                continue;
            }
            if let Some(f) = fondo {
                p.rect_filled(r, 20.0, f);
            }
            if let Boton::Grosor(i) = boton {
                p.circle_filled(r.center(), (4.0 + GROSORES[i]) / 2.0, color);
            } else if let Some((_, glifo, _)) = boton.icono() {
                let color = if apagado { color.gamma_multiply(0.35) } else { color };
                p.text(r.center(), Align2::CENTER_CENTER, glifo, pintar::fuente("iconos", 20.0), color);
            }
        }
        let movido = self.globos(p);

        let dudando = self.duda.is_some_and(|d| self.ahora - d < DUDA);
        let aviso = if t.claro { Color32::from_rgb(0x8f, 0x5a, 0x00) } else { t.error.lerp_to_gamma(t.texto, 0.45) };
        let (pista, color) = match &self.fallo {
            Some(f) => (f.clone(), aviso),
            None if dudando => ("Esc otra vez para descartar los cambios".into(), aviso),
            None => (
                "1 a 5  herramienta   ·   rueda  grosor   ·   Ctrl+Z  deshacer   ·   Enter  copiar   ·   Ctrl+S  guardar   ·   Esc  salir"
                    .into(),
                t.texto.lerp_to_gamma(t.barra, 0.23),
            ),
        };
        let en = pos2(todo.center().x, caja.max.y + 19.0);
        p.text(en, Align2::CENTER_CENTER, pista, pintar::fuente("normal", 11.0), color);
        movido
    }

    /// El nombre del botón que está bajo el ratón, encima de él; aparece y se va fundiéndose, sin moverse.
    fn globos(&mut self, p: &Painter) -> bool {
        let t = self.tema;
        let mut movido = false;
        for (r, boton) in &self.botones {
            let Some((i, _, nombre)) = boton.icono() else { continue };
            let encima = self.raton.is_some_and(|q| r.contains(q));
            let paso = &mut self.globos[i];
            paso.ir(if encima { 1.0 } else { 0.0 }, self.ahora, GLOBO);
            movido |= paso.sigue(self.ahora);
            let se_ve = paso.en(self.ahora);
            if se_ve <= 0.0 {
                continue;
            }
            let mut p = p.clone();
            p.multiply_opacity(se_ve);
            let g = p.layout_no_wrap(nombre.into(), pintar::fuente("fuerte", 12.0), t.texto);
            let tam = g.size() + vec2(20.0, 10.0);
            let caja = Rect::from_min_size(pos2(r.center().x - tam.x / 2.0, r.min.y - 14.0 - tam.y), tam);
            p.rect_filled(caja, 9.0, t.panel);
            p.rect_stroke(caja, 9.0, Stroke::new(1.0, t.linea()), StrokeKind::Inside);
            p.galley(caja.min + vec2(10.0, 5.0), g, t.texto);
        }
        movido
    }
}

impl Pieza for Editor {
    fn lado(&self) -> usize {
        self.imagen.width().max(self.imagen.height())
    }

    fn suceso(&mut self, s: Suceso) {
        match s {
            Suceso::Mueve(p) => {
                self.raton = Some(p);
                let en = self.en_la_imagen(p);
                if let Some(m) = &mut self.borrador {
                    m.b = en;
                    if m.trazo.last().is_some_and(|u| u.distance(en) >= PASO) {
                        m.trazo.push(en);
                    }
                }
            }
            Suceso::Sale => self.raton = None,
            Suceso::Aprieta(p) => {
                self.raton = Some(p);
                self.apretar(p);
            }
            Suceso::Suelta(_) => self.soltar(),
            Suceso::Rueda(pasos) => {
                self.grosor = (self.grosor as i32 + pasos.signum()).clamp(0, GROSORES.len() as i32 - 1) as usize;
                self.poner_tinta();
            }
            Suceso::Tecla(t) => self.tecla(t),
            Suceso::Derecho | Suceso::Dicho(_) => {}
        }
    }

    fn cierra(&self) -> bool {
        self.cerrar || self.hecha.is_some()
    }

    fn pintar(&mut self, ctx: &egui::Context, c: &Cuadro) -> bool {
        self.ahora = c.ahora;
        let (todo, t) = (c.todo, self.tema);
        let imagen = self.imagen.clone();
        let foto =
            self.foto.get_or_insert_with(|| ctx.load_texture("captura", imagen.clone(), TextureOptions::LINEAR)).id();
        let p = ctx.layer_painter(egui::LayerId::background());
        p.rect_filled(todo, 0.0, t.barra.gamma_multiply(if t.claro { 0.72 } else { 0.6 }));
        let [ancho, alto] = imagen.resolution().map(|n| n as f32);
        // Todo lo grande que quepa, sin ampliarla nunca; al abrirse crece un poco.
        let k = (1.0 / c.escala).min((todo.width() - 120.0) / ancho).min((todo.height() - 210.0) / alto).max(0.01)
            * (0.96 + 0.04 * c.visible);
        let medida = vec2(ancho, alto) * k;
        let origen = todo.center() - vec2(0.0, 44.0) - medida / 2.0;
        self.sitio = Sitio { origen: pos2(origen.x.round(), origen.y.round()), k };
        self.marco = Rect::from_min_size(self.sitio.origen, medida);
        let marcas = self.marcas.iter().chain(&self.borrador);
        lamina::lamina(&p, &imagen, foto, marcas, &mut self.borrones, self.sitio);
        self.borrones.limpiar();
        p.rect_stroke(self.marco, 0.0, Stroke::new(1.0, t.texto.gamma_multiply(0.16)), StrokeKind::Outside);
        self.escribiendo(&p);
        let fundiendo = self.barra(&p, todo);
        // Mientras se duda, hay que volver a pintar para quitar la pregunta a su hora.
        fundiendo || self.duda.is_some_and(|d| c.ahora - d < DUDA)
    }

    fn cursor(&self) -> Shape {
        match self.raton {
            Some(p) if self.botones.iter().any(|(r, _)| r.contains(p)) => Shape::Pointer,
            Some(p) if self.marco.contains(p) && HERRAMIENTAS[self.herramienta].0 == Clase::Texto => Shape::Text,
            Some(p) if self.marco.contains(p) => Shape::Crosshair,
            _ => Shape::Default,
        }
    }

    fn aparte(&self) -> Option<[u32; 2]> {
        self.pedida.map(|_| self.imagen.resolution().map(|n| n as u32))
    }

    fn pintar_aparte(&mut self, ctx: &egui::Context) {
        let Some(foto) = self.foto.as_ref().map(TextureHandle::id) else { return };
        let p = ctx.layer_painter(egui::LayerId::background());
        let sitio = Sitio { origen: Pos2::ZERO, k: 1.0 };
        lamina::lamina(&p, &self.imagen, foto, self.marcas.iter(), &mut self.borrones, sitio);
    }

    fn pintado(&mut self, r: Result<Vec<u8>, String>) {
        let Some(salida) = self.pedida.take() else { return };
        let [ancho, alto] = self.imagen.resolution().map(|n| n as u32);
        let imagen = r.and_then(|b| {
            image::RgbaImage::from_raw(ancho, alto, b).ok_or_else(|| "No ha salido la imagen".to_owned())
        });
        match imagen {
            Ok(i) => self.hecha = Some((salida, image::DynamicImage::ImageRgba8(i).to_rgb8())),
            Err(e) => self.fallo = Some(e),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn editor() -> Editor {
        Editor::nuevo(ColorImage::filled([100, 100], Color32::BLACK))
    }

    fn marca(e: &mut Editor, a: Pos2, b: Pos2) {
        e.marco = Rect::from_min_max(Pos2::ZERO, pos2(100.0, 100.0));
        e.suceso(Suceso::Aprieta(a));
        e.suceso(Suceso::Mueve(b));
        e.suceso(Suceso::Suelta(b));
    }

    fn pulsar(e: &mut Editor, cual: K, texto: &str, control: bool) {
        e.suceso(Suceso::Tecla(Tecla { cual, texto: texto.into(), control, mayus: false }));
    }

    #[test]
    fn marca_deshace_y_rehace() {
        let mut e = editor();
        marca(&mut e, pos2(10.0, 10.0), pos2(200.0, 50.0));
        assert_eq!(e.marcas[0].b, pos2(100.0, 50.0));
        marca(&mut e, pos2(10.0, 10.0), pos2(12.0, 10.0));
        assert_eq!(e.marcas.len(), 1, "un clic no deja marca");
        pulsar(&mut e, K::z, "", true);
        assert!(e.marcas.is_empty() && e.deshechas.len() == 1);
        pulsar(&mut e, K::y, "", true);
        assert_eq!(e.marcas.len(), 1);
    }

    #[test]
    fn el_lapiz_sigue_al_raton_y_vale_un_punto() {
        let mut e = editor();
        pulsar(&mut e, K::_5, "5", false);
        marca(&mut e, pos2(10.0, 10.0), pos2(40.0, 30.0));
        marca(&mut e, pos2(50.0, 50.0), pos2(50.0, 50.0));
        assert_eq!(e.marcas[0].trazo, [pos2(10.0, 10.0), pos2(40.0, 30.0)]);
        assert_eq!(e.marcas[1].trazo, [pos2(50.0, 50.0)]);
    }

    #[test]
    fn con_marcas_hay_que_pedir_dos_veces_salir() {
        let mut e = editor();
        marca(&mut e, pos2(1.0, 1.0), pos2(50.0, 50.0));
        pulsar(&mut e, K::Escape, "", false);
        assert!(!e.cerrar);
        e.ahora = DUDA + 1.0;
        pulsar(&mut e, K::Escape, "", false);
        assert!(!e.cerrar, "se ha pasado el plazo");
        pulsar(&mut e, K::Escape, "", false);
        assert!(e.cerrar);
    }

    #[test]
    fn se_escribe_con_tildes_y_se_corrige() {
        let mut e = editor();
        pulsar(&mut e, K::_3, "3", false);
        marca(&mut e, pos2(10.0, 50.0), pos2(10.0, 50.0));
        for (k, s) in [(K::a, "a"), (K::aacute, "á"), (K::_2, "2")] {
            pulsar(&mut e, k, s, false);
        }
        pulsar(&mut e, K::Left, "", false);
        pulsar(&mut e, K::BackSpace, "\u{8}", false);
        pulsar(&mut e, K::o, "ó", false);
        pulsar(&mut e, K::Return, "\r", false);
        assert_eq!(e.marcas[0].texto, "aó2");
        assert_eq!(e.herramienta, 2, "los números escritos no cambian de herramienta");
        assert!(e.pedida.is_none(), "el Enter que cierra el texto no copia");
    }
}
