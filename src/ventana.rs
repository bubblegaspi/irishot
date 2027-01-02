//! La única ventana: cubre un monitor, se funde al abrirse y al cerrarse, y le pasa a su pieza el ratón, el teclado y
//! cada cuadro.

use crate::gl::{Gl, Lienzo};
use crate::orden::{self, Turno};
use crate::pantalla::Monitor;
use egui::{Pos2, RawInput, Rect, pos2, vec2};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState, SimpleGlobal};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager;
use smithay_client_toolkit::seat::pointer::{BTN_LEFT, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use std::thread::JoinHandle;
use std::time::Instant;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat};
use wayland_client::{Connection, QueueHandle};
use wayland_protocols::wp::alpha_modifier::v1::client::{
    wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1, wp_alpha_modifier_v1::WpAlphaModifierV1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

/// Lo que tarda en aparecer, y en irse (el cierre es la entrada al revés y algo más rápido).
const ENTRA: f32 = 0.2;
const SALE: f32 = 0.15;
/// La hoja de las letras mide de ancho lo que la textura más grande, y crece a filas enteras: con los 32768 de NVIDIA,
/// de 8 en 8 MB.
const LADO_DE_TEXTURA: usize = 4096;

/// Lo que le llega a una pieza.
pub enum Suceso {
    Mueve(Pos2),
    /// El ratón se ha ido de la ventana.
    Sale,
    Aprieta(Pos2),
    Suelta(Pos2),
    Derecho,
    /// Pasos de la rueda; hacia arriba, positivos.
    Rueda(i32),
    Tecla(Tecla),
    /// Lo que dice otro `irishot` por el socket.
    Dicho(String),
}

pub struct Tecla {
    pub cual: Keysym,
    /// Lo que escribe.
    pub texto: String,
    pub control: bool,
    pub mayus: bool,
}

pub struct Cuadro {
    pub todo: Rect,
    /// Píxeles de la ventana por cada medida.
    pub escala: f32,
    pub ahora: f64,
    /// Cuánto se ha abierto, de 0 a 1; al cerrarse vuelve a 0.
    pub visible: f32,
}

/// Lo que va dentro de la ventana.
pub trait Pieza {
    fn suceso(&mut self, s: Suceso);
    /// Ha acabado y hay que cerrar la ventana.
    fn cierra(&self) -> bool;
    /// `true`: algo se sigue moviendo.
    fn pintar(&mut self, ctx: &egui::Context, c: &Cuadro) -> bool;
    fn cursor(&self) -> Shape;
    /// Si hay que pintar algo aparte, de qué tamaño (en píxeles).
    fn aparte(&self) -> Option<[u32; 2]> {
        None
    }
    fn pintar_aparte(&mut self, _ctx: &egui::Context) {}
    /// El lado mayor de la imagen que carga, que tiene que caber en una textura.
    fn lado(&self) -> usize;
    /// Los píxeles RGBA de lo pintado aparte, o por qué no ha salido.
    fn pintado(&mut self, _r: Result<Vec<u8>, String>) {}
}

/// De un valor a otro, saliendo deprisa.
#[derive(Clone, Copy)]
pub struct Paso {
    de: f32,
    a: f32,
    desde: f64,
    dura: f32,
}

impl Paso {
    pub fn fijo(a: f32) -> Self {
        Self { de: a, a, desde: 0.0, dura: 0.0 }
    }
    pub fn ir(&mut self, a: f32, ahora: f64, dura: f32) {
        if self.a != a {
            *self = Self { de: self.en(ahora), a, desde: ahora, dura };
        }
    }
    pub fn sigue(&self, ahora: f64) -> bool {
        ahora < self.desde + self.dura as f64
    }
    pub fn en(&self, ahora: f64) -> f32 {
        if !self.sigue(ahora) {
            return self.a;
        }
        let t = ((ahora - self.desde) as f32 / self.dura).clamp(0.0, 1.0);
        self.de + (self.a - self.de) * (1.0 - (1.0 - t).powi(3))
    }
}

struct App<P: Pieza + 'static> {
    inicio: Instant,
    qh: QueueHandle<Self>,
    bucle: LoopHandle<'static, Self>,
    registro: RegistryState,
    asientos: SeatState,
    salidas: OutputState,
    compositor: CompositorState,
    viewporter: SimpleGlobal<wp_viewporter::WpViewporter, 1>,
    cursores: Option<CursorShapeManager>,
    teclado: Option<wl_keyboard::WlKeyboard>,
    puntero: Option<wl_pointer::WlPointer>,
    forma: Option<WpCursorShapeDeviceV1>,
    serie: u32,
    cursor: Option<Shape>,
    control: bool,
    mayus: bool,

    gl: Gl,
    egui: egui::Context,
    capa: LayerSurface,
    vista: wp_viewport::WpViewport,
    /// La opacidad de la ventana entera: así se funde también el desenfoque de detrás.
    opacidades: Option<WpAlphaModifierSurfaceV1>,
    lienzo: Option<Lienzo>,
    logica: (u32, u32),
    /// Los píxeles de verdad de la ventana por cada medida.
    escala: f32,
    pieza: P,

    raton_en: Option<Pos2>,
    rueda: f32,

    /// Lo que se ve la ventana. Se empieza a contar en el primer cuadro.
    opacidad: Paso,
    saliendo: Option<(f64, f32)>,
    /// Ha llegado el primer cuadro.
    pintada: bool,
    esperando_cuadro: bool,
    sucia: bool,
    fin: bool,
}

/// Abre la ventana con la pieza que prepare `arrancar`, en su monitor, y la devuelve cuando se ha cerrado.
/// `arrancar` corre en otro hilo mientras se prepara lo demás, y siempre antes de poner nada encima.
pub fn correr<P: Pieza + 'static>(
    turno: Turno,
    espacio: &'static str,
    arrancar: impl FnOnce() -> JoinHandle<Result<(Monitor, P), String>>,
) -> Result<(Monitor, P), String> {
    let texto = |e: &dyn std::fmt::Display| e.to_string();
    let conexion = Connection::connect_to_env().map_err(|_| "no hay una sesión de Wayland")?;
    crate::gl::elegir_controlador();
    // La foto antes que OpenGL, que tarda más que ella: así las dos cosas van a la vez.
    let preparando = arrancar();
    let gl = Gl::nuevo(&conexion)?;

    let (globales, mut cola) = registry_queue_init(&conexion).map_err(|e| texto(&e))?;
    let qh: QueueHandle<App<P>> = cola.handle();
    let mut bucle: EventLoop<App<P>> = EventLoop::try_new().map_err(|e| texto(&e))?;
    let compositor = CompositorState::bind(&globales, &qh).map_err(|e| texto(&e))?;
    let capas =
        LayerShell::bind(&globales, &qh).map_err(|_| "este compositor no deja poner nada encima (wlr-layer-shell)")?;
    let viewporter: SimpleGlobal<wp_viewporter::WpViewporter, 1> =
        SimpleGlobal::bind(&globales, &qh).map_err(|e| texto(&e))?;
    let opacidades: Option<WpAlphaModifierV1> = globales.bind(&qh, 1..=1, ()).ok();
    let salidas = OutputState::new(&globales, &qh);

    let (monitor, pieza) = preparando.join().map_err(|_| "no se pudo preparar")??;

    let superficie = compositor.create_surface(&qh);
    let vista = viewporter.get().map_err(|e| texto(&e))?.get_viewport(&superficie, &qh, ());
    let opacidades = opacidades.map(|o| o.get_surface(&superficie, &qh, ()));
    let egui = egui::Context::default();
    crate::pintar::letras(&egui);
    egui.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.max_passes = std::num::NonZeroUsize::MIN;
    });

    let asientos = SeatState::new(&globales, &qh);
    let registro = RegistryState::new(&globales);
    let cursores = CursorShapeManager::bind(&globales, &qh).ok();
    // Un estado a medias solo para que lleguen los nombres de los monitores: la superficie se crea ya en el suyo.
    let mut primero = Primero { registro, salidas };
    let mut cola_primera = conexion.new_event_queue::<Primero>();
    let salida = primero.buscar(&mut cola_primera, &monitor.nombre);
    let escala = salida.as_ref().map_or(1.0, |s| escala_de(&primero.salidas, s));
    let capa = capas.create_layer_surface(&qh, superficie, Layer::Overlay, Some(espacio), salida.as_ref());
    capa.set_anchor(Anchor::all());
    capa.set_exclusive_zone(-1);
    capa.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    capa.commit();

    let mut app = App {
        inicio: Instant::now(),
        bucle: bucle.handle(),
        registro: primero.registro,
        asientos,
        salidas: primero.salidas,
        compositor,
        viewporter,
        cursores,
        teclado: None,
        puntero: None,
        forma: None,
        serie: 0,
        cursor: None,
        control: false,
        mayus: false,
        gl,
        egui,
        capa,
        vista,
        opacidades,
        lienzo: None,
        logica: (0, 0),
        escala,
        pieza,
        raton_en: None,
        rueda: 0.0,
        opacidad: Paso::fijo(0.0),
        saliendo: None,
        pintada: false,
        esperando_cuadro: false,
        sucia: false,
        fin: false,
        qh,
    };

    let h = bucle.handle();
    cola.roundtrip(&mut app).map_err(|e| texto(&e))?;
    WaylandSource::new(conexion.clone(), cola).insert(h.clone()).map_err(|e| texto(&e.error))?;
    let escucha = turno.escucha.try_clone().map_err(|e| texto(&e))?;
    h.insert_source(Generic::new(escucha, Interest::READ, Mode::Level), |_, escucha, app: &mut App<P>| {
        while let Ok((s, _)) = escucha.accept() {
            let que = orden::oir(s);
            app.pasar(Suceso::Dicho(que));
        }
        Ok(PostAction::Continue)
    })
    .map_err(|e| texto(&e.error))?;

    loop {
        app.seguir();
        if app.fin {
            break;
        }
        bucle.dispatch(None, &mut app).map_err(|e| format!("se perdió la conexión con el compositor: {e}"))?;
        crate::gl::atender_cola(&conexion);
    }

    // Primero se quita de la pantalla y se suelta el turno: lo que venga puede tardar, y mientras se puede abrir otra.
    if let Some(l) = app.lienzo.take() {
        app.gl.soltar(l);
    }
    if let Some(o) = app.opacidades.take() {
        o.destroy();
    }
    app.vista.destroy();
    let gl = app.gl;
    drop(app.capa);
    _ = conexion.roundtrip();
    gl.acabar();
    drop(turno);
    Ok((monitor, app.pieza))
}

/// Los píxeles de verdad por cada uno del escritorio, también con escala fraccionaria o girado.
fn escala_de(salidas: &OutputState, salida: &wl_output::WlOutput) -> f32 {
    let Some(info) = salidas.info(salida) else { return 1.0 };
    let modo = info.modes.iter().find(|m| m.current).map(|m| m.dimensions);
    if let (Some((a, b)), Some((x, y))) = (modo, info.logical_size)
        && a > 0
        && x > 0
        && y > 0
    {
        // Girado o no, el lado largo es el largo.
        return a.max(b) as f32 / x.max(y) as f32;
    }
    info.scale_factor.max(1) as f32
}

/// Lo justo para saber cómo se llama cada monitor antes de crear la ventana en el suyo.
struct Primero {
    registro: RegistryState,
    salidas: OutputState,
}

impl Primero {
    fn buscar(&mut self, cola: &mut wayland_client::EventQueue<Primero>, nombre: &str) -> Option<wl_output::WlOutput> {
        _ = cola.roundtrip(self);
        self.salidas.outputs().find(|o| self.salidas.info(o).and_then(|i| i.name).as_deref() == Some(nombre))
    }
}

impl<P: Pieza + 'static> App<P> {
    fn ahora(&self) -> f64 {
        self.inicio.elapsed().as_secs_f64()
    }

    fn pasar(&mut self, s: Suceso) {
        if self.saliendo.is_some() {
            return;
        }
        self.pieza.suceso(s);
        self.sucia = true;
    }

    /// Se va fundiendo.
    fn cerrar(&mut self) {
        let ahora = self.ahora();
        self.saliendo = Some((ahora, self.opacidad.en(ahora)));
        self.sucia = true;
        // Mientras se va, ya se puede usar lo de debajo.
        self.capa.set_keyboard_interactivity(KeyboardInteractivity::None);
        if let Ok(nada) = Region::new(&self.compositor) {
            self.capa.set_input_region(Some(nada.wl_region()));
        }
    }

    fn seguir(&mut self) {
        if let Some((desde, _)) = self.saliendo
            && self.ahora() >= desde + SALE as f64
            && self.pieza.aparte().is_none()
        {
            self.fin = true;
        }
        if self.pieza.aparte().is_some() && self.lienzo.is_some() {
            self.aparte();
        }
        if self.saliendo.is_none() && self.pieza.cierra() {
            self.cerrar();
        }
        if self.sucia && !self.esperando_cuadro && self.lienzo.is_some() && !self.fin {
            self.dibujar();
        }
    }

    fn entrada(&self, medida: [f32; 2], escala: f32) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(medida[0], medida[1]))),
            time: Some(self.ahora()),
            max_texture_side: Some(self.pieza.lado().max(LADO_DE_TEXTURA).min(self.gl.lado_mayor())),
            focused: true,
            viewports: std::iter::once((
                egui::ViewportId::ROOT,
                egui::ViewportInfo { native_pixels_per_point: Some(escala), ..Default::default() },
            ))
            .collect(),
            ..Default::default()
        }
    }

    /// Lo que la pieza quiere pintado a su tamaño, fuera de la pantalla.
    fn aparte(&mut self) {
        let Some(medida) = self.pieza.aparte() else { return };
        let cruda = self.entrada([medida[0] as f32, medida[1] as f32], 1.0);
        let pieza = &mut self.pieza;
        let mut c = self.egui.run_ui(cruda, |ui| pieza.pintar_aparte(ui.ctx()));
        let formas = self.egui.tessellate(std::mem::take(&mut c.shapes), c.pixels_per_point);
        let r = self.gl.pintar_aparte(medida, &formas, &mut c.textures_delta);
        self.pieza.pintado(r);
        self.sucia = true;
    }

    fn dibujar(&mut self) {
        let ahora = self.ahora();
        let escala = self.escala;
        let todo = Rect::from_min_size(pos2(0.0, 0.0), vec2(self.logica.0 as f32, self.logica.1 as f32));
        self.sucia = false;
        // La entrada se cuenta desde que se ve el primer cuadro, no desde que se arrancó.
        if !std::mem::replace(&mut self.pintada, true) {
            self.opacidad.ir(1.0, ahora, ENTRA);
        }
        let visible = match self.saliendo {
            Some((desde, de)) => {
                let t = ((ahora - desde) as f32 / SALE).clamp(0.0, 1.0);
                de * (1.0 - t * t)
            }
            None => self.opacidad.en(ahora),
        };
        let cruda = self.entrada([todo.width(), todo.height()], escala);
        let cuadro = Cuadro { todo, escala, ahora, visible };
        let en_la_ventana = self.opacidades.is_some();
        let Some(l) = &self.lienzo else { return };
        if let Err(e) = self.gl.usar(l) {
            eprintln!("irishot: {e}");
            self.fin = true;
            return;
        }
        let real = [l.ancho, l.alto];
        let pieza = &mut self.pieza;
        let mut movida = false;
        let mut c = self.egui.run_ui(cruda, |ui| {
            // Sin ese protocolo, se pinta transparente.
            if !en_la_ventana {
                ui.ctx().layer_painter(egui::LayerId::background()).set_opacity(cuadro.visible);
            }
            movida = pieza.pintar(ui.ctx(), &cuadro);
        });
        if let Some(o) = &self.opacidades {
            o.set_multiplier((visible as f64 * u32::MAX as f64) as u32);
        }
        let formas = self.egui.tessellate(std::mem::take(&mut c.shapes), c.pixels_per_point);
        self.gl.pintar(real, c.pixels_per_point, &formas, &mut c.textures_delta);
        let sigue = self.saliendo.is_some() || self.opacidad.sigue(ahora) || movida;
        let s = self.capa.wl_surface();
        s.frame(&self.qh, FrameCallbackData(s.clone()));
        if let Err(e) = self.gl.mostrar(l) {
            eprintln!("irishot: {e}");
            self.fin = true;
        }
        (self.esperando_cuadro, self.sucia) = (true, sigue);
        self.poner_cursor();
    }

    fn poner_cursor(&mut self) {
        let forma = self.pieza.cursor();
        if self.cursor != Some(forma)
            && let Some(d) = &self.forma
        {
            d.set_shape(self.serie, forma);
            self.cursor = Some(forma);
        }
    }

    fn tecla(&mut self, e: &KeyEvent) {
        let t = Tecla {
            cual: e.keysym,
            texto: e.utf8.clone().unwrap_or_default(),
            control: self.control,
            mayus: self.mayus,
        };
        self.pasar(Suceso::Tecla(t));
    }
}

impl<P: Pieza + 'static> LayerShellHandler for App<P> {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.fin = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        capa: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let logica = (c.new_size.0.max(1), c.new_size.1.max(1));
        self.logica = logica;
        self.vista.set_destination(logica.0 as i32, logica.1 as i32);
        // Con los píxeles de verdad del monitor, también con escala fraccionaria.
        if self.lienzo.is_none() {
            let px = |n: u32| (n as f32 * self.escala).round().max(1.0) as u32;
            match self.gl.lienzo(capa.wl_surface(), px(logica.0), px(logica.1)) {
                Ok(l) => self.lienzo = Some(l),
                Err(e) => {
                    eprintln!("irishot: {e}");
                    self.fin = true;
                }
            }
        }
        self.sucia = true;
    }
}

impl<P: Pieza + 'static> CompositorHandler for App<P> {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {
        self.esperando_cuadro = false;
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}
}

impl<P: Pieza + 'static> OutputHandler for App<P> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.salidas
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl OutputHandler for Primero {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.salidas
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl<P: Pieza + 'static> SeatHandler for App<P> {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.asientos
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, asiento: wl_seat::WlSeat, c: Capability) {
        match c {
            Capability::Keyboard if self.teclado.is_none() => {
                let repetir = Box::new(|app: &mut App<P>, _: &wl_keyboard::WlKeyboard, e: KeyEvent| app.tecla(&e));
                match self.asientos.get_keyboard_with_repeat(qh, &asiento, None, self.bucle.clone(), repetir) {
                    Ok(t) => self.teclado = Some(t),
                    Err(e) => eprintln!("irishot: teclado: {e}"),
                }
            }
            Capability::Pointer if self.puntero.is_none() => {
                if let Ok(p) = self.asientos.get_pointer(qh, &asiento) {
                    self.forma = self.cursores.as_ref().map(|c| c.get_shape_device(&p, qh));
                    self.puntero = Some(p);
                }
            }
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, c: Capability) {
        match c {
            Capability::Keyboard => {
                if let Some(t) = self.teclado.take() {
                    t.release();
                }
            }
            Capability::Pointer => {
                if let Some(f) = self.forma.take() {
                    f.destroy();
                }
                if let Some(p) = self.puntero.take() {
                    p.release();
                }
                self.pasar(Suceso::Sale);
            }
            _ => {}
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

type Teclado = wl_keyboard::WlKeyboard;

impl<P: Pieza + 'static> KeyboardHandler for App<P> {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Teclado,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Teclado, _: &WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Teclado, _: u32, e: KeyEvent) {
        self.tecla(&e);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Teclado, _: u32, e: KeyEvent) {
        self.tecla(&e);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Teclado, _: u32, _: KeyEvent) {}
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Teclado,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        (self.control, self.mayus) = (m.ctrl, m.shift);
    }
}

impl<P: Pieza + 'static> PointerHandler for App<P> {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        eventos: &[PointerEvent],
    ) {
        for ev in eventos {
            if let PointerEventKind::Enter { serial } = ev.kind {
                (self.serie, self.cursor) = (serial, None);
            }
            if &ev.surface != self.capa.wl_surface() {
                continue;
            }
            let donde = pos2(ev.position.0 as f32, ev.position.1 as f32);
            if self.raton_en.replace(donde) != Some(donde) {
                self.pasar(Suceso::Mueve(donde));
            }
            match ev.kind {
                PointerEventKind::Leave { .. } => {
                    self.raton_en = None;
                    self.pasar(Suceso::Sale);
                }
                PointerEventKind::Press { button: BTN_LEFT, .. } => self.pasar(Suceso::Aprieta(donde)),
                PointerEventKind::Release { button: BTN_LEFT, .. } => self.pasar(Suceso::Suelta(donde)),
                PointerEventKind::Press { button: BTN_RIGHT, .. } => self.pasar(Suceso::Derecho),
                PointerEventKind::Axis { vertical, horizontal, .. } => {
                    // Los paneles táctiles no dan pasos: unos 15 px son uno.
                    for a in [vertical, horizontal] {
                        self.rueda -= match (a.value120, a.discrete) {
                            (0, 0) => a.absolute as f32 / 15.0,
                            (0, n) => n as f32,
                            (n, _) => n as f32 / 120.0,
                        };
                    }
                    let pasos = self.rueda.trunc();
                    self.rueda -= pasos;
                    if pasos != 0.0 {
                        self.pasar(Suceso::Rueda(pasos as i32));
                    }
                }
                _ => {}
            }
        }
    }
}

impl<P: Pieza + 'static> ProvidesRegistryState for App<P> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registro
    }
    registry_handlers![OutputState, SeatState];
}

impl ProvidesRegistryState for Primero {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registro
    }
    registry_handlers![OutputState];
}

impl<P: Pieza + 'static> AsMut<SimpleGlobal<wp_viewporter::WpViewporter, 1>> for App<P> {
    fn as_mut(&mut self) -> &mut SimpleGlobal<wp_viewporter::WpViewporter, 1> {
        &mut self.viewporter
    }
}

wayland_client::delegate_noop!(@<P: Pieza> App<P>: ignore wp_viewport::WpViewport);
wayland_client::delegate_noop!(@<P: Pieza> App<P>: ignore wp_viewporter::WpViewporter);
wayland_client::delegate_noop!(@<P: Pieza> App<P>: ignore WpAlphaModifierV1);
wayland_client::delegate_noop!(@<P: Pieza> App<P>: ignore WpAlphaModifierSurfaceV1);
smithay_client_toolkit::delegate_registry!(@<P: Pieza + 'static> App<P>);
smithay_client_toolkit::delegate_dispatch2!(@<P: Pieza + 'static> App<P>);
smithay_client_toolkit::delegate_registry!(Primero);
smithay_client_toolkit::delegate_dispatch2!(Primero);
