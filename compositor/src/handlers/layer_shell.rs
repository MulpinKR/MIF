//! wlr-layer-shell: панели, Start screen, Charms bar и прочие поверхности оболочки (Quickshell).

use smithay::{
    desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::{
        Resource,
        protocol::{wl_output::WlOutput, wl_surface::WlSurface},
    },
    utils::SERIAL_COUNTER,
    wayland::{
        compositor::with_states,
        shell::wlr_layer::{
            KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler,
            WlrLayerShellState,
        },
    },
};

use crate::Smallvil;

impl WlrLayerShellHandler for Smallvil {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        wl_output: Option<WlOutput>,
        _layer: Layer,
        namespace: String,
    ) {
        let output = wl_output
            .as_ref()
            .and_then(Output::from_resource)
            .or_else(|| self.space.outputs().next().cloned());
        let Some(output) = output else {
            // Нет ни одного output — закрываем поверхность.
            surface.send_close();
            return;
        };
        let mut map = layer_map_for_output(&output);
        map.map_layer(&LayerSurface::new(surface, namespace)).unwrap();
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        if let Some((mut map, layer)) = self.space.outputs().find_map(|o| {
            let map = layer_map_for_output(o);
            let layer = map
                .layers()
                .find(|&layer| layer.layer_surface() == &surface)
                .cloned();
            layer.map(|layer| (map, layer))
        }) {
            map.unmap_layer(&layer);
        }

        // Если уходит поверхность с фокусом (например Start screen) — вернуть фокус верхнему окну.
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard
            .current_focus()
            .is_none_or(|f| !f.is_alive() || &f == surface.wl_surface())
        {
            let top = self
                .space
                .elements()
                .last()
                .and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
            keyboard.set_focus(self, top, SERIAL_COUNTER.next_serial());
        }
    }
}

/// Вызывается из `CompositorHandler::commit`: пересчитывает раскладку слоёв
/// и отправляет первый configure до того, как клиент получит право рисовать.
pub fn handle_commit(state: &mut Smallvil, surface: &WlSurface) {
    let Some(output) = state
        .space
        .outputs()
        .find(|o| {
            layer_map_for_output(o)
                .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                .is_some()
        })
        .cloned()
    else {
        return;
    };

    let initial_configure_sent = with_states(surface, |states| {
        states
            .data_map
            .get::<LayerSurfaceData>()
            .unwrap()
            .lock()
            .unwrap()
            .initial_configure_sent
    });

    let mut map = layer_map_for_output(&output);
    map.arrange();
    if !initial_configure_sent {
        if let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL) {
            layer.layer_surface().send_configure();
        }
    }

    // Overlay-поверхность, которая просит клавиатуру (Start screen), сразу получает фокус.
    let wants_focus = map
        .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
        .is_some_and(|l| {
            l.layer() == Layer::Overlay && l.cached_state().keyboard_interactivity != KeyboardInteractivity::None
        });
    drop(map);
    if wants_focus {
        let keyboard = state.seat.get_keyboard().unwrap();
        if keyboard.current_focus().as_ref() != Some(surface) {
            keyboard.set_focus(state, Some(surface.clone()), SERIAL_COUNTER.next_serial());
        }
    }
}
