//! Cómo se ve: la imagen congelada, el recuadro que se marca, la lupa del color y la píldora de los modos.

use crate::menu::Modo;
use crate::tema::Tema;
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
    f.font_data.insert("iconos".into(), FontData::from_static(include_bytes!("../assets/Iconos.ttf")).into());
    f.families.insert(FontFamily::Name("iconos".into()), vec!["iconos".into()]);
    f.families.insert(FontFamily::Proportional, vec!["normal".into()]);
    f.families.insert(FontFamily::Monospace, vec!["normal".into()]);
    ctx.set_fonts(f);
}

fn fuente(nombre: &str, mide: f32) -> FontId {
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
    /// Dónde está el resalte de la píldora: su borde izquierdo (desde el de la píldora) y su ancho. `None`: aún no.
    pub resalte: Option<(f32, f32)>,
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

const ALTO_PILDORA: f32 = 44.0;
const MARGEN_ABAJO: f32 = 56.0;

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

/// Lo de fuera de lo marcado se apaga un poco, y debajo va cuánto mide.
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

    let medidas = format!("{}×{}", (m.width() * e.escala).round(), (m.height() * e.escala).round());
    let g = p.layout_no_wrap(medidas, fuente("normal", 11.0), e.tema.texto);
    let tam = vec2(g.size().x + 16.0, 22.0);
    let x = (m.center().x - tam.x / 2.0).clamp(4.0, (todo.max.x - tam.x - 4.0).max(4.0));
    let cabe_debajo = m.max.y + tam.y + 8.0 < todo.max.y;
    let y = if cabe_debajo { m.max.y + 8.0 } else { (m.min.y - tam.y - 8.0).max(4.0) };
    ficha(p, Rect::from_min_size(pos2(x, y), tam), e.tema.panel.gamma_multiply(0.9), Some(e.tema.linea()));
    p.galley(pos2(x + 8.0, y + (tam.y - g.size().y) / 2.0), g, e.tema.texto);
}

fn ficha(p: &Painter, r: Rect, relleno: Color32, borde: Option<Color32>) {
    p.rect_filled(r, r.height() / 2.0, relleno);
    if let Some(b) = borde {
        p.rect_stroke(r, r.height() / 2.0, Stroke::new(1.0, b), StrokeKind::Inside);
    }
}

const LUPA: f32 = 132.0;
const AUMENTO: f32 = 10.0;

/// La imagen diez veces más grande alrededor del ratón, sin suavizar, con el color del píxel del centro.
fn lupa(p: &Painter, todo: Rect, e: &Escena) {
    let r = e.raton;
    let x = if r.x + 24.0 + LUPA > todo.max.x { r.x - 24.0 - LUPA } else { r.x + 24.0 };
    let y = if r.y + 24.0 + LUPA + 30.0 > todo.max.y { r.y - 24.0 - LUPA } else { r.y + 24.0 };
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
    let g = p.layout_no_wrap(hex, fuente("normal", 11.0), e.tema.texto);
    let tam = vec2(g.size().x + 20.0, 24.0);
    let caja = Rect::from_min_size(pos2(centro.x - tam.x / 2.0, y + LUPA + 6.0), tam);
    ficha(p, caja, e.tema.panel.gamma_multiply(0.92), Some(e.tema.linea()));
    p.galley(pos2(caja.min.x + 10.0, caja.center().y - g.size().y / 2.0), g, e.tema.texto);
}

/// Cuánto ocupa cada modo en la píldora: `[x desde su borde, ancho]`.
pub fn huecos(p: &Painter) -> Vec<(f32, f32)> {
    let mut x = 6.0;
    Modo::TODOS
        .iter()
        .map(|m| {
            let icono = p.layout_no_wrap(m.icono().into(), fuente("iconos", 20.0), Color32::WHITE);
            let rotulo = p.layout_no_wrap(m.rotulo().into(), fuente("fuerte", 13.0), Color32::WHITE);
            let ancho = icono.size().x + 8.0 + rotulo.size().x + 28.0;
            let hueco = (x, ancho);
            x += ancho;
            hueco
        })
        .collect()
}

fn pildora(p: &Painter, todo: Rect, e: &Escena) -> Sitios {
    let huecos = huecos(p);
    let ancho = huecos.last().map_or(0.0, |(x, a)| x + a) + 6.0;
    // La pista va debajo, y entre las dos quedan a 56 del borde.
    let arriba = todo.max.y - MARGEN_ABAJO - 24.0 - 10.0 - ALTO_PILDORA;
    let caja = Rect::from_min_size(pos2((todo.center().x - ancho / 2.0).round(), arriba), vec2(ancho, ALTO_PILDORA));
    let modos: Vec<Rect> = huecos
        .iter()
        .map(|(x, a)| Rect::from_min_size(caja.min + vec2(*x, 6.0), vec2(*a, ALTO_PILDORA - 12.0)))
        .collect();
    if e.abajo <= 0.0 {
        return Sitios::default();
    }
    let mut p = p.clone();
    p.multiply_opacity(e.abajo);
    ficha(&p, caja, e.tema.panel.gamma_multiply(0.92), Some(e.tema.linea()));
    let (x, a) = e.resalte.unwrap_or(huecos[e.modo.indice()]);
    ficha(&p, Rect::from_min_size(caja.min + vec2(x, 6.0), vec2(a, ALTO_PILDORA - 12.0)), e.tema.acento, None);
    for (m, r) in Modo::TODOS.iter().zip(&modos) {
        let color = if *m == e.modo { e.tema.en_acento } else { e.tema.texto };
        let en = pos2(r.min.x + 14.0, r.center().y);
        let i = p.text(en, Align2::LEFT_CENTER, m.icono(), fuente("iconos", 20.0), color);
        p.text(pos2(i.max.x + 8.0, en.y), Align2::LEFT_CENTER, m.rotulo(), fuente("fuerte", 13.0), color);
    }
    let g = p.layout_no_wrap(e.modo.pista(e.grabando).into(), fuente("normal", 11.0), e.tema.tenue);
    let tam = vec2(g.size().x + 20.0, 24.0);
    let pista = Rect::from_min_size(pos2(todo.center().x - tam.x / 2.0, caja.max.y + 10.0), tam);
    ficha(&p, pista, e.tema.panel.gamma_multiply(0.75), None);
    p.galley(pos2(pista.min.x + 10.0, pista.center().y - g.size().y / 2.0), g, e.tema.tenue);
    Sitios { pildora: caja, modos }
}
