use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
    },
    input::{
        keyboard::{FilterResult, keysyms},
        pointer::{AxisFrame, ButtonEvent, Focus, GrabStartData as PointerGrabStartData, MotionEvent},
    },
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Rectangle, SERIAL_COUNTER},
};

use serde_json::json;

use crate::decorations::{DecorButton, DecorHit};
use crate::grabs::{MoveSurfaceGrab, ResizeSurfaceGrab};
use crate::state::{Corner, Smallvil};

#[derive(Clone, Copy)]
enum KeyAction {
    /// клавиша поглощена композитором, действия нет
    Swallow,
    ToggleStart,
    AltTabNext,
    AltTabPrev,
    AltTabCancel,
    CloseFocused,
}

impl Smallvil {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event, .. } => {
                let serial = SERIAL_COUNTER.next_serial();
                let time = Event::time(&event);

                let key_state = event.state();

                let action = self.seat.get_keyboard().unwrap().input::<KeyAction, _>(
                    self,
                    event.key_code(),
                    key_state,
                    serial,
                    time,
                    |state, mods, handle| {
                        let sym = handle.modified_sym().raw();
                        let pressed = key_state == KeyState::Pressed;
                        let is_alt = handle
                            .raw_syms()
                            .iter()
                            .any(|s| s.raw() == keysyms::KEY_Alt_L || s.raw() == keysyms::KEY_Alt_R);

                        // Win-клавиша: нажатие и отпускание без других клавиш = Start screen.
                        // Сама клавиша клиентам не передаётся.
                        if sym == keysyms::KEY_Super_L || sym == keysyms::KEY_Super_R {
                            if pressed {
                                state.super_pending = true;
                                return FilterResult::Intercept(KeyAction::Swallow);
                            }
                            let fire = std::mem::take(&mut state.super_pending);
                            return FilterResult::Intercept(if fire {
                                KeyAction::ToggleStart
                            } else {
                                KeyAction::Swallow
                            });
                        }

                        if !pressed {
                            // Alt отпущен, пока открыт переключатель: отдаём release
                            // клиенту (иначе у него «залипнет» Alt), а commit сделаем
                            // после возврата из input().
                            if is_alt && state.alttab.is_some() {
                                state.alttab_commit_pending = true;
                            }
                            return FilterResult::Forward;
                        }

                        state.super_pending = false;

                        if state.alttab.is_some() {
                            if sym == keysyms::KEY_Escape {
                                return FilterResult::Intercept(KeyAction::AltTabCancel);
                            }
                            if sym == keysyms::KEY_Tab || sym == keysyms::KEY_ISO_Left_Tab {
                                return FilterResult::Intercept(
                                    if mods.shift || sym == keysyms::KEY_ISO_Left_Tab {
                                        KeyAction::AltTabPrev
                                    } else {
                                        KeyAction::AltTabNext
                                    },
                                );
                            }
                            return FilterResult::Forward;
                        }

                        if mods.ctrl && sym == keysyms::KEY_Escape {
                            return FilterResult::Intercept(KeyAction::ToggleStart);
                        }
                        if mods.alt && (sym == keysyms::KEY_Tab || sym == keysyms::KEY_ISO_Left_Tab) {
                            return FilterResult::Intercept(if mods.shift {
                                KeyAction::AltTabPrev
                            } else {
                                KeyAction::AltTabNext
                            });
                        }
                        if mods.alt && sym == keysyms::KEY_F4 {
                            return FilterResult::Intercept(KeyAction::CloseFocused);
                        }
                        FilterResult::Forward
                    },
                );

                match action {
                    Some(KeyAction::ToggleStart) => self.ipc_broadcast(&json!({"event": "start"})),
                    Some(KeyAction::AltTabNext) => {
                        if self.alttab.is_some() {
                            self.alttab_step(1);
                        } else {
                            self.alttab_open(false);
                        }
                    }
                    Some(KeyAction::AltTabPrev) => {
                        if self.alttab.is_some() {
                            self.alttab_step(-1);
                        } else {
                            self.alttab_open(true);
                        }
                    }
                    Some(KeyAction::AltTabCancel) => self.alttab_cancel(),
                    Some(KeyAction::CloseFocused) => self.close_focused(),
                    _ => {}
                }

                // Alt уже отдан клиенту — завершаем переключение после этого.
                if std::mem::take(&mut self.alttab_commit_pending) {
                    self.alttab_commit();
                }
            }
            InputEvent::PointerMotion { .. } => {}
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let output = self.space.outputs().next().unwrap();

                let output_geo = self.space.output_geometry(output).unwrap();

                let pos = event.position_transformed(output_geo.size) + output_geo.loc.to_f64();

                let serial = SERIAL_COUNTER.next_serial();

                let pointer = self.seat.get_pointer().unwrap();

                // Hot corners: правые углы открывают Charms bar
                let corner = self.corner_at(pos);
                if corner != self.last_corner {
                    self.last_corner = corner;
                    if matches!(corner, Corner::TopRight | Corner::BottomRight) {
                        self.ipc_broadcast(&json!({"event": "charms"}));
                    }
                }

                // Decoration hover: highlight caption buttons, hide client focus there.
                let decor = crate::decorations::hit_test(&self.space, pos);
                self.hovered_decor = match decor {
                    Some(DecorHit::Button(ref win, btn)) => Some((win.clone(), btn)),
                    _ => None,
                };
                let under = if decor.is_some() { None } else { self.surface_under(pos) };

                pointer.motion(
                    self,
                    under,
                    &MotionEvent {
                        location: pos,
                        serial,
                        time: event.time(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerButton { event, .. } => {
                let pointer = self.seat.get_pointer().unwrap();
                let keyboard = self.seat.get_keyboard().unwrap();

                let serial = SERIAL_COUNTER.next_serial();

                let button = event.button_code();

                let button_state = event.state();

                if ButtonState::Pressed == button_state && !pointer.is_grabbed() {
                    // Hot corners: левый нижний = Start, левый верхний = переключение окон
                    match self.corner_at(pointer.current_location()) {
                        Corner::BottomLeft => {
                            self.ipc_broadcast(&json!({"event": "start"}));
                            return;
                        }
                        Corner::TopLeft => {
                            self.alttab_open(false);
                            return;
                        }
                        _ => {}
                    }

                    let pos = pointer.current_location();
                    match crate::decorations::hit_test(&self.space, pos) {
                        // Кнопки заголовка: закрыть / развернуть / свернуть.
                        Some(DecorHit::Button(win, DecorButton::Close)) => {
                            if let Some(t) = win.toplevel() {
                                t.send_close();
                            }
                        }
                        Some(DecorHit::Button(win, DecorButton::Maximize)) => {
                            self.toggle_maximize(&win);
                        }
                        Some(DecorHit::Button(win, DecorButton::Minimize)) => {
                            self.minimize_window(&win);
                        }
                        // Заголовок: фокус + перемещение окна.
                        Some(DecorHit::Titlebar(win)) => {
                            self.focus_window(win.clone());
                            self.hovered_decor = None;
                            if let (Some(loc), Some(t)) =
                                (self.space.element_location(&win), win.toplevel())
                            {
                                let start_data = PointerGrabStartData {
                                    focus: Some((t.wl_surface().clone(), loc.to_f64())),
                                    button,
                                    location: pos,
                                };
                                let grab = MoveSurfaceGrab {
                                    start_data,
                                    window: win,
                                    initial_window_location: loc,
                                };
                                pointer.set_grab(self, grab, serial, Focus::Clear);
                            }
                        }
                        // Граница: фокус + ресайз за указанную сторону/угол.
                        Some(DecorHit::Border(win, edge)) => {
                            self.focus_window(win.clone());
                            self.hovered_decor = None;
                            if let (Some(loc), Some(t)) =
                                (self.space.element_location(&win), win.toplevel())
                            {
                                let start_data = PointerGrabStartData {
                                    focus: Some((t.wl_surface().clone(), loc.to_f64())),
                                    button,
                                    location: pos,
                                };
                                t.with_pending_state(|state| {
                                    state.states.set(xdg_toplevel::State::Resizing);
                                });
                                t.send_pending_configure();
                                let initial_rect = Rectangle::new(loc, win.geometry().size);
                                let grab = ResizeSurfaceGrab::start(
                                    start_data,
                                    win,
                                    edge,
                                    initial_rect,
                                );
                                pointer.set_grab(self, grab, serial, Focus::Clear);
                            }
                        }
                        None => {
                            if let Some(layer_surface) = self.focusable_layer_under(pos) {
                                keyboard.set_focus(self, Some(layer_surface), serial);
                            } else if let Some((window, _loc)) = self
                                .space
                                .element_under(pos)
                                .map(|(w, l)| (w.clone(), l))
                            {
                                self.space.raise_element(&window, true);
                                keyboard.set_focus(
                                    self,
                                    Some(window.toplevel().unwrap().wl_surface().clone()),
                                    serial,
                                );
                                self.space.elements().for_each(|window| {
                                    window.toplevel().unwrap().send_pending_configure();
                                });
                            } else {
                                self.space.elements().for_each(|window| {
                                    window.set_activated(false);
                                    window.toplevel().unwrap().send_pending_configure();
                                });
                                keyboard.set_focus(self, Option::<WlSurface>::None, serial);
                            }
                        }
                    }
                };

                pointer.button(
                    self,
                    &ButtonEvent {
                        button,
                        state: button_state,
                        serial,
                        time: event.time(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event, .. } => {
                let source = event.source();

                let horizontal_amount = event
                    .amount(Axis::Horizontal)
                    .unwrap_or_else(|| event.amount_v120(Axis::Horizontal).unwrap_or(0.0) * 15.0 / 120.);
                let vertical_amount = event
                    .amount(Axis::Vertical)
                    .unwrap_or_else(|| event.amount_v120(Axis::Vertical).unwrap_or(0.0) * 15.0 / 120.);
                let horizontal_amount_discrete = event.amount_v120(Axis::Horizontal);
                let vertical_amount_discrete = event.amount_v120(Axis::Vertical);

                let mut frame = AxisFrame::new(event.time()).source(source);
                if horizontal_amount != 0.0 {
                    frame = frame.value(Axis::Horizontal, horizontal_amount);
                    if let Some(discrete) = horizontal_amount_discrete {
                        frame = frame.v120(Axis::Horizontal, discrete as i32);
                    }
                }
                if vertical_amount != 0.0 {
                    frame = frame.value(Axis::Vertical, vertical_amount);
                    if let Some(discrete) = vertical_amount_discrete {
                        frame = frame.v120(Axis::Vertical, discrete as i32);
                    }
                }

                if source == AxisSource::Finger {
                    if event.amount(Axis::Horizontal) == Some(0.0) {
                        frame = frame.stop(Axis::Horizontal);
                    }
                    if event.amount(Axis::Vertical) == Some(0.0) {
                        frame = frame.stop(Axis::Vertical);
                    }
                }

                let pointer = self.seat.get_pointer().unwrap();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }
}
