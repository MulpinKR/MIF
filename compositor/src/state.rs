use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::OsString,
    sync::Arc,
};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType, layer_map_for_output},
    input::{Seat, SeatState},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    utils::{Logical, Point},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        seat::WaylandFocus,
        selection::data_device::DataDeviceState,
        shell::{
            wlr_layer::{Layer, WlrLayerShellState},
            xdg::{XdgShellState, decoration::XdgDecorationState},
        },
        shm::ShmState,
        socket::ListeningSocketSource,
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    None,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Снимок окон для переключателя Alt+Tab (Win8-стиль).
/// Порядок — сверху вниз по стеку, как в Windows.
pub struct AltTabState {
    pub windows: Vec<Window>,
    pub index: usize,
    pub shot: Option<String>,
}

pub struct Smallvil {
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,

    pub space: Space<Window>,
    pub loop_signal: LoopSignal,

    // Smithay State
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub decoration_state: XdgDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Smallvil>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,

    pub seat: Seat<Self>,

    // IPC с оболочкой
    pub ipc_clients: Vec<(u64, std::os::unix::net::UnixStream)>,
    pub ipc_next_id: u64,
    pub ipc_last_windows: String,
    // Глобальные id окон для IPC: protocol_id у wl_surface локальное для клиента,
    // поэтому два разных клиента могут дать одинаковый id (например, 24).
    pub window_ids: RefCell<HashMap<WlSurface, u64>>,
    pub next_window_id: Cell<u64>,

    // Win-клавиша (срабатывает по отпусканию, если между нажатием и отпусканием не было других клавиш)
    pub super_pending: bool,
    pub last_corner: Corner,

    // Alt+Tab: снимок окон и выбранный индекс, пока зажат Alt
    pub alttab: Option<AltTabState>,
    pub alttab_capture_pending: bool,
    pub alttab_commit_pending: bool,
    pub alttab_shot_counter: u64,
    pub alttab_last_shot: Option<String>,

    // Server-side decorations: currently hovered caption button.
    pub hovered_decor: Option<(Window, crate::decorations::DecorButton)>,
    /// Окна, свёрнутые кнопкой Minimize (не отображаются в space).
    pub minimized: Vec<Window>,
    /// Позиция клиентской поверхности до разворачивания (для Restore).
    pub pre_maximize: HashMap<Window, Point<i32, Logical>>,
    /// Позиция клиентской поверхности до сворачивания (для Restore).
    pub pre_minimize: HashMap<Window, Point<i32, Logical>>,
}

impl Smallvil {
    pub fn new(event_loop: &mut EventLoop<Self>, display: Display<Self>) -> Self {
        let start_time = std::time::Instant::now();

        let dh = display.handle();

        // Here we initialize implementations of some wayland protocols
        // Some of them require us to implement traits on the Smallvil state,
        // you can find those implementations in the `crate::handlers` module

        // Initialize protocols needed for displaying windows
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let decoration_state = XdgDecorationState::new::<Self>(&dh);
        let layer_shell_state = WlrLayerShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let popups = PopupManager::default();

        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

        // Data device is responsible for clipboard and drag-and-drop
        let data_device_state = DataDeviceState::new::<Self>(&dh);

        // A seat is a group of keyboards, pointer and touch devices.
        // A seat typically has a pointer and maintains a keyboard focus and a pointer focus.
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "winit");

        // Notify clients that we have a keyboard, for the sake of the example we assume that keyboard is always present.
        // You may want to track keyboard hot-plug in real compositor.
        seat.add_keyboard(Default::default(), 200, 25).unwrap();

        // Notify clients that we have a pointer (mouse)
        // Here we assume that there is always pointer plugged in
        seat.add_pointer();

        // A space represents a two-dimensional plane. Windows and Outputs can be mapped onto it.
        //
        // Windows get a position and stacking order through mapping.
        // Outputs become views of a part of the Space and can be rendered via Space::render_output.
        let space = Space::default();

        // Setup a wayland socket that will be used to accept clients
        let socket_name = Self::init_wayland_listener(display, event_loop);

        // Get the loop signal, used to stop the event loop
        let loop_signal = event_loop.get_signal();

        Self {
            start_time,
            display_handle: dh,

            space,
            loop_signal,
            socket_name,

            compositor_state,
            xdg_shell_state,
            decoration_state,
            layer_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            popups,
            seat,
            ipc_clients: Vec::new(),
            ipc_next_id: 1,
            ipc_last_windows: String::new(),
            window_ids: RefCell::new(HashMap::new()),
            next_window_id: Cell::new(1),
            super_pending: false,
            last_corner: Corner::None,
            alttab: None,
            alttab_capture_pending: false,
            alttab_commit_pending: false,
            alttab_shot_counter: 1,
            alttab_last_shot: None,
            hovered_decor: None,
            minimized: Vec::new(),
            pre_maximize: HashMap::new(),
            pre_minimize: HashMap::new(),
        }
    }

    /// Whether the given window currently owns keyboard focus.
    pub fn is_focused_window(&self, window: &Window) -> bool {
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        match focus {
            Some(surface) => window.wl_surface().is_some_and(|s| s.as_ref() == &surface),
            None => false,
        }
    }

    /// Разворачивает окно на доступную область output или возвращает к прежнему размеру.
    pub fn toggle_maximize(&mut self, window: &Window) {
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

        // Активная кнопка может оказаться уже в другом месте после смены геометрии.
        self.hovered_decor = None;
        let Some(toplevel) = window.toplevel() else { return };
        let was_maximized = toplevel.with_pending_state(|state| {
            let was = state.states.contains(xdg_toplevel::State::Maximized);
            if was {
                state.states.unset(xdg_toplevel::State::Maximized);
                state.size = None;
            } else {
                state.states.set(xdg_toplevel::State::Maximized);
                let output = self.space.outputs().next();
                let zone = output
                    .map(|o| smithay::desktop::layer_map_for_output(o).non_exclusive_zone())
                    .unwrap_or_else(|| smithay::utils::Rectangle::from_size((1024, 768).into()));
                let w = (zone.size.w - 2 * crate::decorations::BORDER).max(1);
                let h = (zone.size.h - crate::decorations::TOP_BORDER
                    - crate::decorations::BOTTOM_BORDER).max(1);
                state.size = Some((w, h).into());
            }
            was
        });
        toplevel.send_pending_configure();

        let output = self.space.outputs().next();
        let zone = output
            .map(|o| smithay::desktop::layer_map_for_output(o).non_exclusive_zone())
            .unwrap_or_else(|| smithay::utils::Rectangle::from_size((1024, 768).into()));

        if was_maximized {
            if let Some(pos) = self.pre_maximize.remove(window) {
                self.space.map_element(window.clone(), pos, true);
            }
        } else {
            if let Some(pos) = self.space.element_location(window) {
                self.pre_maximize.insert(window.clone(), pos);
            }
            let frame_pos = zone.loc;
            let client_pos = crate::decorations::frame_to_client(frame_pos);
            self.space.map_element(window.clone(), client_pos, true);
        }
        self.focus_window(window.clone());
    }

    /// Сворачивает окно: убирает из space, но сохраняет для восстановления через Alt+Tab.
    pub fn minimize_window(&mut self, window: &Window) {
        let focused = self.is_focused_window(window);
        if let Some(pos) = self.space.element_location(window) {
            self.pre_minimize.insert(window.clone(), pos);
        }
        self.space.unmap_elem(window);
        if !self.minimized.iter().any(|w| w == window) {
            self.minimized.push(window.clone());
        }
        self.hovered_decor = None;
        if focused {
            if let Some(kb) = self.seat.get_keyboard() {
                kb.set_focus(self, Option::<WlSurface>::None, smithay::utils::SERIAL_COUNTER.next_serial());
            }
        }
        // Сразу отправляем обычный снимок: оболочка помечает задачу как свёрнутую.
        let snapshot = self.windows_json();
        self.ipc_broadcast_raw(&snapshot);
    }

    /// Восстанавливает свёрнутое окно и возвращает ему фокус.
    pub fn restore_window(&mut self, window: &Window) {
        self.hovered_decor = None;
        if let Some(i) = self.minimized.iter().position(|w| w == window) {
            self.minimized.remove(i);
        }
        let saved_pos = self.pre_minimize.remove(window);
        let client_pos = saved_pos.unwrap_or_else(|| {
            let output = self.space.outputs().next();
            let zone = output
                .map(|o| smithay::desktop::layer_map_for_output(o).non_exclusive_zone())
                .unwrap_or_else(|| smithay::utils::Rectangle::from_size((1024, 768).into()));
            let n = self.space.elements().count() as i32 % 8;
            let frame_pos = smithay::utils::Point::<i32, smithay::utils::Logical>::from((
                zone.loc.x + 40 + n * 32,
                zone.loc.y + 40 + n * 32,
            ));
            crate::decorations::frame_to_client(frame_pos)
        });
        self.space.map_element(window.clone(), client_pos, true);
        self.focus_window(window.clone());
    }

    fn init_wayland_listener(display: Display<Smallvil>, event_loop: &mut EventLoop<Self>) -> OsString {
        // Creates a new listening socket, automatically choosing the next available `wayland` socket name.
        let listening_socket = ListeningSocketSource::new_auto().unwrap();

        // Get the name of the listening socket.
        // Clients will connect to this socket.
        let socket_name = listening_socket.socket_name().to_os_string();

        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(listening_socket, move |client_stream, _, state| {
                // Inside the callback, you should insert the client into the display.
                //
                // You may also associate some data with the client when inserting the client.
                state
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                    .unwrap();
            })
            .expect("Failed to init the wayland event source.");

        // You also need to add the display itself to the event loop, so that client events will be processed by wayland-server.
        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // Safety: we don't drop the display
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    Ok(PostAction::Continue)
                },
            )
            .unwrap();

        socket_name
    }

    /// Поверхность под курсором. Порядок: Overlay, Top, окна, Bottom, Background.
    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let output = self.space.outputs().find(|o| {
            self.space
                .output_geometry(o)
                .is_some_and(|g| g.to_f64().contains(pos))
        })?;
        let output_geo = self.space.output_geometry(output)?;
        let local = pos - output_geo.loc.to_f64();
        let map = layer_map_for_output(output);

        let layer_hit = |layers: &[Layer]| {
            layers.iter().find_map(|&l| {
                let layer = map.layer_under(l, local)?;
                let layer_loc = map.layer_geometry(layer)?.loc;
                layer
                    .surface_under(local - layer_loc.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + layer_loc + output_geo.loc).to_f64()))
            })
        };

        if let Some(hit) = layer_hit(&[Layer::Overlay, Layer::Top]) {
            return Some(hit);
        }
        if let Some(hit) = self.space.element_under(pos).and_then(|(window, location)| {
            window
                .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + location).to_f64()))
        }) {
            return Some(hit);
        }
        layer_hit(&[Layer::Bottom, Layer::Background])
    }

    /// Горячий угол под курсором (первый output, зона 6 px).
    pub fn corner_at(&self, pos: Point<f64, Logical>) -> Corner {
        const EDGE: f64 = 6.0;
        let Some(geo) = self.space.outputs().next().and_then(|o| self.space.output_geometry(o)) else {
            return Corner::None;
        };
        let (x, y) = (pos.x - geo.loc.x as f64, pos.y - geo.loc.y as f64);
        let (w, h) = (geo.size.w as f64, geo.size.h as f64);
        let left = x < EDGE;
        let right = x > w - EDGE;
        let top = y < EDGE;
        let bottom = y > h - EDGE;
        match (left, right, top, bottom) {
            (true, _, true, _) => Corner::TopLeft,
            (_, true, true, _) => Corner::TopRight,
            (true, _, _, true) => Corner::BottomLeft,
            (_, true, _, true) => Corner::BottomRight,
            _ => Corner::None,
        }
    }

    /// Layer-поверхность под курсором, которая хочет клавиатурный фокус (Top/Overlay/Bottom).
    pub fn focusable_layer_under(&self, pos: Point<f64, Logical>) -> Option<WlSurface> {
        let output = self.space.outputs().find(|o| {
            self.space
                .output_geometry(o)
                .is_some_and(|g| g.to_f64().contains(pos))
        })?;
        let output_geo = self.space.output_geometry(output)?;
        let local = pos - output_geo.loc.to_f64();
        let map = layer_map_for_output(output);
        [Layer::Overlay, Layer::Top]
            .into_iter()
            .find_map(|l| map.layer_under(l, local))
            .filter(|l| l.can_receive_keyboard_focus())
            .map(|l| l.wl_surface().clone())
    }
}

/// Data associated with a wayland client that connects to Smallvil.
/// One instance of this type per client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}
