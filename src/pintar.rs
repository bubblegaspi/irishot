//! Cómo se ve: la imagen congelada, el recuadro que se marca, la lupa del color y la píldora de los modos.

use crate::menu::Modo;
use crate::tema::Tema;
use egui::epaint::Shadow;
use egui::epaint::text::VariationCoords;
use egui::{
    Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, TextureId, Vec2, pos2, vec2,
};

pub fn letras(ctx: &egui::Context) {
    let mut f = FontDefinitions::empty();
    static INTER: &[u8] = include_bytes!("../assets/Inter.ttf");
    for (nombre, peso) in [("normal", 400.0), ("fuerte", 600.0), ("grueso", 700.0)] {
        let mut fuente = FontData::from_static(INTER);
        fuente.tweak.coords = VariationCoords::new([(b"wght", peso)]);
        f.font_data.insert(nombre.into(), fuente.into());
        f.families.insert(FontFamily::Name(nombre.into()), vec![nombre.into()]);
    }
    let mut iconos = FontData::from_static(include_bytes!("../assets/Iconos.ttf"));
    // Ajustados a la rejilla de píxeles se deforman.
    iconos.tweak.hinting = Some(false);
    f.font_data.insert("iconos".into(), iconos.into());
    f.families.insert(FontFamily::Name("iconos".into()), vec!["iconos".into()]);
    f.families.insert(FontFamily::Proportional, vec!["normal".into()]);
    f.families.insert(FontFamily::Monospace, vec!["normal".into()]);
    ctx.set_fonts(f);
}

pub fn fuente(nombre: &str, mide: f32) -> FontId {
    FontId::new(mide, FontFamily::Name(nombre.into()))
}

/// Lo que se ve en este cuadro.
pub struct Escena {
    pub tema: Tema,
    pub modo: Modo,
    pub grabando: bool,
    pub foto: TextureId,
    /// Píxeles de la imagen por cada medida de la ventana.
    pub escala: f32,
    pub imagen: [usize; 2],
    /// Lo marcado.
    pub marcado: Option<Rect>,
    /// Donde está el ratón, o el centro si no está en la ventana.
    pub raton: Pos2,
    /// El color de ese píxel.
    pub color: Color32,
    /// Dónde está el resalte de la píldora: su borde izquierdo, desde el de la píldora. `None`: aún no.
    pub resalte: Option<f32>,
    /// Cuánto se ven la píldora y la pista: se quitan mientras se arrastra.
    pub abajo: f32,
}

/// Dónde ha quedado cada cosa que se puede pulsar.
pub struct Sitios {
    pub pildora: Rect,
    /// Una por modo, en el orden de `Modo::TODOS`.
    pub modos: Vec<Rect>,
}

impl Default for Sitios {
    fn default() -> Self {
        Self { pildora: Rect::NOTHING, modos: Vec::new() }
    }
}

/// La pantalla entera y el trozo de la imagen que le toca.
const ENTERA: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

/// Cada modo es una ficha, con el icono encima del rótulo.
const FICHA: Vec2 = vec2(84.0, 66.0);
const BORDE: f32 = 8.0;
const ENTRE_FICHAS: f32 = 4.0;
const ALTO_PILDORA: f32 = FICHA.y + 2.0 * BORDE;
/// De la píldora al borde de abajo; la pista va en ese hueco.
const MARGEN_ABAJO: f32 = 92.0;

/// El fondo de lo que flota: el panel algo transparente, con su filo y su sombra.
pub fn vidrio(p: &Painter, r: Rect, radio: f32, tema: &Tema) {
    let sombra = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(71) };
    p.add(sombra.as_shape(r, radio));
    p.rect_filled(r, radio, tema.panel.gamma_multiply(0.78));
    p.rect_stroke(r, radio, Stroke::new(1.0, tema.linea()), StrokeKind::Inside);
}

pub fn pintar(p: &Painter, todo: Rect, e: &Escena) -> Sitios {
    p.image(e.foto, todo, ENTERA, Color32::WHITE);
    // La pantalla, un poco más clara, para que se note que está parada.
    p.rect_filled(todo, 0.0, Color32::from_white_alpha(28));
    if let Some(m) = e.marcado {
        marco(p, todo, m, e);
    }
    if e.modo == Modo::Color {
        lupa(p, todo, e);
    }
    pildora(p, todo, e)
}

/// Lo de fuera de lo marcado se apaga un poco, y encima va cuánto mide.
fn marco(p: &Painter, todo: Rect, m: Rect, e: &Escena) {
    let apagado = Color32::from_black_alpha(89);
    for r in [
        Rect::from_min_max(todo.min, pos2(todo.max.x, m.min.y)),
        Rect::from_min_max(pos2(todo.min.x, m.max.y), todo.max),
        Rect::from_min_max(pos2(todo.min.x, m.min.y), pos2(m.min.x, m.max.y)),
        Rect::from_min_max(pos2(m.max.x, m.min.y), pos2(todo.max.x, m.max.y)),
    ] {
        p.rect_filled(r, 0.0, apagado);
    }
    p.rect_stroke(m, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);

    let medidas = format!("{} × {}", (m.width() * e.escala).round(), (m.height() * e.escala).round());
    let g = p.layout_no_wrap(medidas, fuente("fuerte", 12.0), e.tema.en_acento);
    let tam = vec2(g.size().x + 20.0, 26.0);
    // Sobre el borde de arriba, a ras de la izquierda; si no cabe, dentro.
    let cabe_encima = m.min.y - tam.y - 6.0 >= todo.min.y;
    let (x, y) = if cabe_encima { (m.min.x, m.min.y - tam.y - 6.0) } else { (m.min.x + 6.0, m.min.y + 6.0) };
    let x = x.clamp(4.0, (todo.max.x - tam.x - 4.0).max(4.0));
    let caja = Rect::from_min_size(pos2(x, y), tam);
    p.rect_filled(caja, 9.0, e.tema.acento);
    p.galley(pos2(x + 10.0, caja.center().y - g.size().y / 2.0), g, e.tema.en_acento);
}

const LUPA: f32 = 132.0;
const AUMENTO: f32 = 10.0;

/// La imagen diez veces más grande alrededor del ratón, sin suavizar, con el color del píxel del centro.
fn lupa(p: &Painter, todo: Rect, e: &Escena) {
    let r = e.raton;
    let x = if r.x + 24.0 + LUPA > todo.max.x { r.x - 24.0 - LUPA } else { r.x + 24.0 };
    // Con la ficha del color debajo, a 8.
    let alto = LUPA + 38.0;
    let y = if r.y + 24.0 + alto > todo.max.y { r.y - 24.0 - alto } else { r.y + 24.0 };
    let centro = pos2(x + LUPA / 2.0, y + LUPA / 2.0);
    let radio = LUPA / 2.0 - 3.0;
    // El centro de la lupa es el centro del píxel que se va a copiar.
    let pixel = vec2((r.x * e.escala).floor() + 0.5, (r.y * e.escala).floor() + 0.5);
    let tam = vec2(e.imagen[0] as f32, e.imagen[1] as f32);
    let de = |d: Vec2| {
        let en = pixel + d * e.escala / AUMENTO;
        pos2((en.x / tam.x).clamp(0.0, 1.0), (en.y / tam.y).clamp(0.0, 1.0))
    };
    const LADOS: u32 = 96;
    let mut circulo = Mesh::with_texture(e.foto);
    let mut punto =
        |d: Vec2| circulo.vertices.push(egui::epaint::Vertex { pos: centro + d, uv: de(d), color: Color32::WHITE });
    punto(Vec2::ZERO);
    for i in 0..LADOS {
        let a = i as f32 / LADOS as f32 * std::f32::consts::TAU;
        punto(radio * vec2(a.cos(), a.sin()));
    }
    for i in 0..LADOS {
        circulo.add_triangle(0, 1 + i, 1 + (i + 1) % LADOS);
    }
    p.add(Shape::mesh(circulo));
    p.circle_stroke(centro, radio + 1.0, Stroke::new(3.0, e.tema.panel.gamma_multiply(0.92)));
    let lado = AUMENTO / e.escala + 2.0;
    let mira = Rect::from_center_size(centro, Vec2::splat(lado));
    p.rect_stroke(mira, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
    p.rect_stroke(mira.shrink(1.0), 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);

    let hex = format!("#{:02X}{:02X}{:02X}", e.color.r(), e.color.g(), e.color.b());
    let g = p.layout_no_wrap(hex, fuente("fuerte", 13.0), e.tema.texto);
    // La muestra, de 20, y el código al lado.
    let tam = vec2(g.size().x + 48.0, 30.0);
    let caja = Rect::from_min_size(pos2(centro.x - tam.x / 2.0, y + LUPA + 8.0), tam);
    p.rect_filled(caja, 15.0, e.tema.panel.gamma_multiply(0.9));
    p.circle_filled(pos2(caja.min.x + 16.0, caja.center().y), 10.0, e.color);
    p.galley(pos2(caja.min.x + 34.0, caja.center().y - g.size().y / 2.0), g, e.tema.texto);
}

/// Dónde va la ficha de un modo en la píldora: `(x desde su borde, ancho)`. En una pantalla estrecha se encogen.
pub fn hueco(pantalla: f32, i: usize) -> (f32, f32) {
    let n = Modo::TODOS.len() as f32;
    let libre = pantalla - 2.0 * BORDE - 2.0 * BORDE - (n - 1.0) * ENTRE_FICHAS;
    let ancho = (libre / n).floor().clamp(1.0, FICHA.x);
    (BORDE + i as f32 * (ancho + ENTRE_FICHAS), ancho)
}

fn pildora(p: &Painter, todo: Rect, e: &Escena) -> Sitios {
    let fichas: Vec<(f32, f32)> = (0..Modo::TODOS.len()).map(|i| hueco(todo.width(), i)).collect();
    let ancho = fichas.last().map_or(0.0, |(x, a)| x + a) + BORDE;
    let arriba = todo.max.y - MARGEN_ABAJO - ALTO_PILDORA;
    let caja = Rect::from_min_size(pos2((todo.center().x - ancho / 2.0).round(), arriba), vec2(ancho, ALTO_PILDORA));
    let modos: Vec<Rect> =
        fichas.iter().map(|(x, a)| Rect::from_min_size(caja.min + vec2(*x, BORDE), vec2(*a, FICHA.y))).collect();
    if e.abajo <= 0.0 {
        return Sitios::default();
    }
    let mut p = p.clone();
    p.multiply_opacity(e.abajo);
    vidrio(&p, caja, 26.0, &e.tema);
    let (x, a) = fichas[e.modo.indice()];
    let resalte = Rect::from_min_size(caja.min + vec2(e.resalte.unwrap_or(x), BORDE), vec2(a, FICHA.y));
    p.rect_filled(resalte, 18.0, e.tema.acento);
    for (m, r) in Modo::TODOS.iter().zip(&modos) {
        let color = if *m == e.modo { e.tema.en_acento } else { e.tema.texto };
        let en = |y: f32| pos2(r.center().x, r.min.y + y);
        p.text(en(22.0), Align2::CENTER_CENTER, m.icono(), fuente("iconos", 26.0), color);
        p.text(en(49.5), Align2::CENTER_CENTER, m.rotulo(), fuente("fuerte", 12.0), color);
    }
    let g = p.layout_no_wrap(e.modo.pista(e.grabando).into(), fuente("normal", 11.0), e.tema.tenue);
    let tam = vec2(g.size().x + 28.0, 28.0);
    let pista = Rect::from_min_size(pos2(todo.center().x - tam.x / 2.0, caja.max.y + 10.0), tam);
    vidrio(&p, pista, 14.0, &e.tema);
    p.galley(pos2(pista.min.x + 14.0, pista.center().y - g.size().y / 2.0), g, e.tema.tenue);
    Sitios { pildora: caja, modos }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_pildora_cabe_en_una_pantalla_estrecha() {
        assert_eq!(hueco(1920.0, 5), (448.0, 84.0));
        let (x, ancho) = hueco(400.0, 5);
        assert!(x + ancho + BORDE <= 400.0 - 2.0 * BORDE);
    }
}
