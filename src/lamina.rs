//! Las marcas del editor: cómo son y cómo se pintan sobre la imagen, igual en la pantalla que al guardarla.

use egui::{
    Align2, Color32, ColorImage, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clase {
    Flecha,
    Caja,
    Texto,
    Difuminar,
    Lapiz,
}

/// Todo en píxeles de la imagen, para que al guardarla salga a su tamaño.
#[derive(Clone)]
pub struct Marca {
    pub clase: Clase,
    pub a: Pos2,
    pub b: Pos2,
    pub tinta: Color32,
    pub grosor: f32,
    pub texto: String,
    /// Por dónde ha pasado el lápiz.
    pub trazo: Vec<Pos2>,
}

impl Marca {
    /// Lo que mide la letra de un texto.
    pub fn letra(&self) -> f32 {
        self.grosor * 4.0 + 4.0
    }
}

/// Un borde fino que se vea sobre cualquier fondo.
fn filo(tinta: Color32) -> Color32 {
    let [r, g, b, _] = tinta.to_array().map(|c| c as f32 / 255.0);
    let luz = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
    if luz < 0.3 { Color32::from_white_alpha(128) } else { Color32::from_black_alpha(102) }
}

/// El contorno de la flecha: la cola, los dos hombros, las dos aletas y la punta.
fn flecha(a: Pos2, b: Pos2, s: f32) -> [Pos2; 7] {
    let largo = a.distance(b).max(1.0);
    let cabeza = (largo * 0.6).min(s * 4.2);
    let d = (b - a) / largo;
    let en = |x: f32, y: f32| a + vec2(x * d.x - y * d.y, x * d.y + y * d.x);
    let hombro = largo - cabeza * 0.86;
    [
        en(0.0, -s * 0.22),
        en(hombro, -s * 0.62),
        en(largo - cabeza, -cabeza * 0.5),
        en(largo, 0.0),
        en(largo - cabeza, cabeza * 0.5),
        en(hombro, s * 0.62),
        en(0.0, s * 0.22),
    ]
}

/// El ratón va a saltos de un píxel: cada punto se arrima a sus dos vecinos para quitar el temblor. Los extremos no se
/// mueven.
fn alisar(trazo: &[Pos2]) -> impl Iterator<Item = Pos2> + '_ {
    trazo.iter().enumerate().map(|(i, &q)| match (i.checked_sub(1).and_then(|j| trazo.get(j)), trazo.get(i + 1)) {
        (Some(a), Some(b)) => ((a.to_vec2() + q.to_vec2() * 2.0 + b.to_vec2()) / 4.0).to_pos2(),
        _ => q,
    })
}

/// Dónde cae cada píxel de la imagen: `origen + píxel * k`.
#[derive(Clone, Copy)]
pub struct Sitio {
    pub origen: Pos2,
    pub k: f32,
}

impl Sitio {
    pub fn de(&self, p: Pos2) -> Pos2 {
        self.origen + p.to_vec2() * self.k
    }
}

/// `x, y, ancho, alto` del trozo y en cuántas muestras se queda.
type Clave = [usize; 6];

/// Las muestras de lo difuminado, que no cambian mientras no se mueva.
#[derive(Default)]
pub struct Borrones {
    hechos: HashMap<Clave, (TextureHandle, bool)>,
}

impl Borrones {
    /// Los que no se han pintado desde la última vez se sueltan.
    pub fn limpiar(&mut self) {
        self.hechos.retain(|_, (_, visto)| std::mem::take(visto));
    }

    fn pintar(&mut self, p: &Painter, imagen: &ColorImage, m: &Marca, sitio: Sitio) {
        let [iw, ih] = imagen.resolution();
        let r = Rect::from_two_pos(m.a, m.b);
        let x = (r.min.x.floor().max(0.0) as usize).min(iw);
        let y = (r.min.y.floor().max(0.0) as usize).min(ih);
        let ancho = (r.max.x.ceil().max(0.0) as usize).min(iw).saturating_sub(x);
        let alto = (r.max.y.ceil().max(0.0) as usize).min(ih).saturating_sub(y);
        if ancho < 2 || alto < 2 {
            return;
        }
        // Pocas muestras grandes: lo que había no se puede volver a leer.
        let celda = 10.0 + m.grosor * 1.6;
        let en = |n: usize| ((n as f32 / celda).round() as usize).max(1);
        let clave = [x, y, ancho, alto, en(ancho), en(alto)];
        let (foto, visto) = self.hechos.entry(clave).or_insert_with(|| {
            let t = p.ctx().load_texture("borron", muestrear(imagen, clave), TextureOptions::LINEAR);
            (t, false)
        });
        *visto = true;
        let donde = Rect::from_min_size(pos2(x as f32, y as f32), vec2(ancho as f32, alto as f32));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(foto.id(), Rect::from_min_max(sitio.de(donde.min), sitio.de(donde.max)), uv, Color32::WHITE);
    }
}

/// La media de cada celda del trozo.
fn muestrear(imagen: &ColorImage, [x, y, ancho, alto, columnas, filas]: Clave) -> ColorImage {
    let paso = imagen.resolution()[0];
    let mut pixeles = Vec::with_capacity(columnas * filas);
    for f in 0..filas {
        let (de_y, a_y) = (y + f * alto / filas, y + ((f + 1) * alto / filas).max(f * alto / filas + 1));
        for c in 0..columnas {
            let (de_x, a_x) =
                (x + c * ancho / columnas, x + ((c + 1) * ancho / columnas).max(c * ancho / columnas + 1));
            let mut suma = [0u64; 3];
            for j in de_y..a_y {
                for p in &imagen.pixels()[j * paso + de_x..j * paso + a_x] {
                    suma = [suma[0] + p.r() as u64, suma[1] + p.g() as u64, suma[2] + p.b() as u64];
                }
            }
            let n = ((a_y - de_y) * (a_x - de_x)) as u64;
            let [r, g, b] = suma.map(|s| (s / n) as u8);
            pixeles.push(Color32::from_rgb(r, g, b));
        }
    }
    ColorImage::new([columnas, filas], pixeles)
}

pub fn letra(mide: f32) -> FontId {
    FontId::new(mide, FontFamily::Name("grueso".into()))
}

fn pintar(p: &Painter, m: &Marca, sitio: Sitio) {
    let k = sitio.k;
    match m.clase {
        Clase::Difuminar => {}
        Clase::Lapiz => {
            // Tramos rectos con un redondel en cada unión: así no salen picos en las curvas cerradas.
            let radio = m.grosor * k / 2.0;
            let mut antes: Option<Pos2> = None;
            for q in alisar(&m.trazo).map(|q| sitio.de(q)) {
                if let Some(a) = antes {
                    p.line_segment([a, q], Stroke::new(radio * 2.0, m.tinta));
                }
                p.circle_filled(q, radio, m.tinta);
                antes = Some(q);
            }
        }
        Clase::Flecha => {
            let v = flecha(m.a, m.b, m.grosor).map(|q| sitio.de(q));
            let mut relleno = Mesh::default();
            for q in v {
                relleno.colored_vertex(q, m.tinta);
            }
            // El asta, y la punta en tres trozos porque sus aletas quedan por detrás de los hombros.
            for [a, b, c] in [[0, 1, 5], [0, 5, 6], [1, 2, 3], [1, 3, 5], [3, 4, 5]] {
                relleno.add_triangle(a, b, c);
            }
            p.add(Shape::mesh(relleno));
            p.add(Shape::closed_line(v.to_vec(), Stroke::new(1.5 * k, filo(m.tinta))));
        }
        Clase::Caja => {
            let r = Rect::from_two_pos(sitio.de(m.a), sitio.de(m.b));
            let (s, redondo) = (m.grosor * k, (m.grosor + 2.0) * k);
            p.rect_stroke(r.expand(k), redondo, Stroke::new(s + 2.0 * k, filo(m.tinta)), StrokeKind::Inside);
            p.rect_stroke(r, redondo - k, Stroke::new(s, m.tinta), StrokeKind::Inside);
        }
        Clase::Texto => {
            let en = sitio.de(m.a);
            let fuente = letra((m.letra() * k).max(1.0));
            let borde = filo(m.tinta);
            let lejos = k.max(0.7);
            for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                p.text(en + d * lejos, Align2::LEFT_TOP, &m.texto, fuente.clone(), borde);
            }
            p.text(en, Align2::LEFT_TOP, &m.texto, fuente, m.tinta);
        }
    }
}

/// La imagen entera con sus marcas. Lo difuminado va debajo de todo lo demás, se hiciera cuando se hiciera.
pub fn lamina<'a>(
    p: &Painter,
    imagen: &ColorImage,
    foto: egui::TextureId,
    marcas: impl Iterator<Item = &'a Marca> + Clone,
    borrones: &mut Borrones,
    sitio: Sitio,
) {
    let [ancho, alto] = imagen.resolution();
    let todo = Rect::from_min_size(sitio.origen, Vec2::new(ancho as f32, alto as f32) * sitio.k);
    p.image(foto, todo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let dentro = p.with_clip_rect(todo);
    for m in marcas.clone().filter(|m| m.clase == Clase::Difuminar) {
        borrones.pintar(&dentro, imagen, m, sitio);
    }
    for m in marcas {
        pintar(&dentro, m, sitio);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_flecha_va_de_un_punto_al_otro() {
        let v = flecha(pos2(10.0, 10.0), pos2(110.0, 10.0), 7.0);
        assert_eq!(v[3], pos2(110.0, 10.0));
        assert!((v[0].y - (10.0 - 1.54)).abs() < 1e-3 && v[2].x < v[1].x);
    }

    #[test]
    fn el_trazo_se_alisa_sin_mover_los_extremos() {
        let t = [pos2(0.0, 0.0), pos2(4.0, 4.0), pos2(8.0, 0.0)];
        assert_eq!(alisar(&t).collect::<Vec<_>>(), [t[0], pos2(4.0, 2.0), t[2]]);
    }

    #[test]
    fn difuminar_hace_la_media() {
        let mut p = vec![Color32::BLACK; 8];
        p[1] = Color32::WHITE;
        p[4] = Color32::WHITE;
        p[5] = Color32::WHITE;
        let i = ColorImage::new([4, 2], p);
        let m = muestrear(&i, [0, 0, 4, 2, 2, 1]);
        assert_eq!(m.pixels(), [Color32::from_gray(191), Color32::BLACK]);
    }
}
