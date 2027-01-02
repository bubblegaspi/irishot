//! El menú de capturas: la imagen congelada, lo que se marca en ella y el modo elegido.

use crate::menu::{self, Modo, Pulsado};
use crate::pantalla::{self, Trozo};
use crate::pintar::{self, Escena, Sitios};
use crate::tema::Tema;
use crate::ventana::{Cuadro, Paso, Pieza, Suceso};
use egui::{ColorImage, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use std::sync::Arc;

/// Lo que tarda el resalte en ir de un modo a otro, y la píldora en quitarse al arrastrar.
const RESALTE: f32 = 0.3;
const PILDORA: f32 = 0.18;
/// Un arrastre más corto es un clic.
const MINIMO: f32 = 4.0;

/// Lo que se ha elegido hacer, y el trozo marcado (`None`: la pantalla entera).
#[derive(Clone, Copy)]
pub struct Elegido(pub Modo, pub Option<Rect>);

pub struct Captura {
    pub imagen: Arc<ColorImage>,
    foto: Option<TextureHandle>,
    tema: Tema,
    modo: Modo,
    /// Sin un modo pedido, el que se elija se recuerda para la próxima.
    recuerda: bool,
    grabando: bool,
    /// Lo que mide la ventana.
    pub todo: Rect,

    raton: Option<Pos2>,
    /// Dónde se apretó para marcar.
    desde: Option<Pos2>,
    sitios: Sitios,
    resalte: Option<(Paso, Paso)>,
    abajo: Paso,
    pub elegido: Option<Elegido>,
    cerrar: bool,
}

impl Captura {
    pub fn nueva(imagen: ColorImage, pedido: Option<Modo>, grabando: bool) -> Self {
        Self {
            imagen: Arc::new(imagen),
            foto: None,
            tema: Tema::leer(),
            modo: pedido.unwrap_or_else(menu::recordado),
            recuerda: pedido.is_none(),
            grabando,
            todo: Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)),
            raton: None,
            desde: None,
            sitios: Sitios::default(),
            resalte: None,
            abajo: Paso::fijo(1.0),
            elegido: None,
            cerrar: false,
        }
    }

    pub fn escala(&self) -> f32 {
        self.imagen.resolution()[0] as f32 / self.todo.width().max(1.0)
    }

    fn poner(&mut self, m: Modo) {
        if m == self.modo {
            return;
        }
        self.modo = m;
        if self.recuerda {
            menu::recordar(m);
        }
    }

    fn elegir(&mut self, marcado: Option<Rect>) {
        self.elegido = Some(Elegido(self.modo, marcado));
        self.cerrar = true;
    }

    /// Lo marcado, sin salirse de la pantalla.
    fn marcado(&self) -> Option<Rect> {
        let (a, b) = (self.desde?, self.raton?);
        let r = Rect::from_two_pos(a, b).intersect(self.todo);
        (r.width() >= 1.0 && r.height() >= 1.0).then_some(r)
    }

    fn en_el_punto(&self, p: Pos2) -> Rect {
        Rect::from_min_size(p, vec2(1.0, 1.0))
    }

    fn apretar(&mut self, p: Pos2) {
        if self.sitios.pildora.contains(p) {
            if let Some(i) = self.sitios.modos.iter().position(|r| r.contains(p)) {
                self.poner(Modo::TODOS[i]);
            }
        } else {
            self.desde = Some(p);
        }
    }

    fn soltar(&mut self, p: Pos2) {
        let Some(de) = self.desde else { return };
        self.raton = Some(p);
        if self.modo == Modo::Color {
            return self.elegir(Some(self.en_el_punto(p)));
        }
        match self.marcado() {
            Some(r) if (p - de).x.abs() >= MINIMO && (p - de).y.abs() >= MINIMO => self.elegir(Some(r)),
            _ => self.desde = None,
        }
    }
}

impl Pieza for Captura {
    fn lado(&self) -> usize {
        self.imagen.width().max(self.imagen.height())
    }

    fn suceso(&mut self, s: Suceso) {
        match s {
            Suceso::Mueve(p) => self.raton = Some(p),
            Suceso::Sale if self.desde.is_none() => self.raton = None,
            Suceso::Sale => {}
            Suceso::Aprieta(p) => {
                self.raton = Some(p);
                self.apretar(p);
            }
            Suceso::Suelta(p) => self.soltar(p),
            Suceso::Derecho => self.cerrar = true,
            Suceso::Rueda(pasos) if self.desde.is_none() => self.poner(self.modo.mas(-pasos)),
            Suceso::Rueda(_) => {}
            Suceso::Tecla(t) => match menu::tecla(t.cual, self.modo, t.mayus) {
                Pulsado::Cerrar => self.cerrar = true,
                Pulsado::Poner(m) => self.poner(m),
                Pulsado::Aceptar => {
                    let marcado = (self.modo == Modo::Color)
                        .then(|| self.en_el_punto(self.raton.unwrap_or_else(|| self.todo.center())));
                    self.desde = None;
                    self.elegir(marcado);
                }
                Pulsado::Nada => {}
            },
            // Lo que dice otro `irishot`.
            Suceso::Dicho(que) => match Modo::leer(&que) {
                Some(m) => self.poner(m),
                None => self.cerrar = true,
            },
        }
    }

    fn cierra(&self) -> bool {
        self.cerrar
    }

    fn pintar(&mut self, ctx: &egui::Context, c: &Cuadro) -> bool {
        self.todo = c.todo;
        let (ahora, todo, escala) = (c.ahora, c.todo, self.escala());
        self.abajo.ir(if self.marcado().is_some() && self.modo != Modo::Color { 0.0 } else { 1.0 }, ahora, PILDORA);
        let raton = self.raton.unwrap_or_else(|| todo.center());
        let color = {
            let t: Trozo = pantalla::trozo(self.en_el_punto(raton), escala, self.imagen.resolution());
            self.imagen.pixels()[t.y * self.imagen.resolution()[0] + t.x]
        };
        let marcado = if self.modo == Modo::Color { None } else { self.marcado() };
        let imagen = self.imagen.clone();
        let foto =
            self.foto.get_or_insert_with(|| ctx.load_texture("pantalla", imagen.clone(), TextureOptions::NEAREST));
        let p = ctx.layer_painter(egui::LayerId::background());
        let (x, a) = pintar::huecos(&p)[self.modo.indice()];
        let (rx, ra) = self.resalte.get_or_insert((Paso::fijo(x), Paso::fijo(a)));
        rx.ir(x, ahora, RESALTE);
        ra.ir(a, ahora, RESALTE);
        let escena = Escena {
            tema: self.tema,
            modo: self.modo,
            grabando: self.grabando,
            foto: foto.id(),
            escala,
            imagen: imagen.resolution(),
            marcado,
            raton,
            color,
            resalte: Some((rx.en(ahora), ra.en(ahora))),
            abajo: self.abajo.en(ahora),
        };
        let movido = rx.sigue(ahora) || ra.sigue(ahora);
        self.sitios = pintar::pintar(&p, todo, &escena);
        movido || self.abajo.sigue(ahora)
    }

    fn cursor(&self) -> Shape {
        let en_la_pildora = self.raton.is_some_and(|p| self.sitios.pildora.contains(p));
        if en_la_pildora { Shape::Pointer } else { Shape::Crosshair }
    }
}
