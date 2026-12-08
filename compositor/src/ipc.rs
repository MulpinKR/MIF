//! IPC композитор <-> оболочка (Quickshell) через Unix-сокет `$XDG_RUNTIME_DIR/metro-de.sock`.
//!
//! Формат: JSON, по одному объекту в строке.
//! Композитор -> оболочка:
//!   {"event":"windows","windows":[{"id":N,"title":"..","app_id":"..","focused":bool,
//!                                   "minimized":bool,"x":0,"y":0,"w":0,"h":0}]}
//!   {"event":"start"}    — Win-клавиша / Ctrl+Esc / клик в левый нижний угол
//!   {"event":"charms"}   — курсор в правом верхнем/нижнем углу
//!   {"event":"alttab","windows":[..],"index":N,"shot":"/tmp/..bmp",
//!    "output":{"w":W,"h":H,"scale":S}}  — переключатель окон (окна сверху вниз по стеку)
//!   {"event":"alttab_end"}             — скрыть переключатель
//! Оболочка -> композитор:
//!   {"cmd":"focus","id":N}    {"cmd":"close","id":N}
//!   (focus также восстанавливает свёрнутое окно)
//!   {"cmd":"alttab_open"} {"cmd":"alttab_next"} {"cmd":"alttab_prev"}
//!   {"cmd":"alttab_cancel"} {"cmd":"alttab_pick","id":N}

use std::{
    io::{ErrorKind, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use serde_json::{Value, json};
use smithay::{
    desktop::{Window, WindowSurfaceType, layer_map_for_output},
    reexports::{
        calloop::{
            EventLoop, Interest, LoopHandle, Mode, PostAction,
            generic::Generic,
            timer::{TimeoutAction, Timer},
        },
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::SERIAL_COUNTER,
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::Smallvil;

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    dir.join("metro-de.sock")
}

pub fn init(event_loop: &mut EventLoop<'static, Smallvil>) -> std::io::Result<()> {
    let path = socket_path();
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    tracing::info!("metro IPC socket: {}", path.display());

    let handle = event_loop.handle();
    let loop_handle = handle.clone();
    handle
        .insert_source(Generic::new(listener, Interest::READ, Mode::Level), move |_, listener, state| {
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if let Err(e) = add_client(state, &loop_handle, stream) {
                            tracing::warn!("ipc client error: {e}");
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
            Ok(PostAction::Continue)
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    // Раз в 200 мс сверяем список окон и рассылаем его, если он изменился
    // (проще, чем ловить каждое событие: новое окно, смена заголовка, смена фокуса).
    handle
        .insert_source(Timer::from_duration(Duration::from_millis(200)), |_, _, state| {
            state.ipc_tick();
            TimeoutAction::ToDuration(Duration::from_millis(200))
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    Ok(())
}

fn add_client(
    state: &mut Smallvil,
    handle: &LoopHandle<'static, Smallvil>,
    stream: UnixStream,
) -> std::io::Result<()> {
    stream.set_nonblocking(true)?;
    let reader = stream.try_clone()?;
    let id = state.ipc_next_id;
    state.ipc_next_id += 1;
    state.ipc_clients.push((id, stream));

    // сразу отдаём текущее состояние
    let snapshot = state.windows_json();
    state.ipc_send_to(id, &snapshot);

    let mut buf: Vec<u8> = Vec::new();
    handle
        .insert_source(Generic::new(reader, Interest::READ, Mode::Level), move |_, stream, state| {
            let mut tmp = [0u8; 1024];
            loop {
                match (&**stream).read(&mut tmp) {
                    Ok(0) => {
                        state.ipc_clients.retain(|(cid, _)| *cid != id);
                        return Ok(PostAction::Remove);
                    }
                    Ok(n) => buf.extend_from_slice(&tmp[..n]),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {
                        state.ipc_clients.retain(|(cid, _)| *cid != id);
                        return Ok(PostAction::Remove);
                    }
                }
            }
            while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                    state.ipc_command(v);
                }
            }
            Ok(PostAction::Continue)
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

impl Smallvil {
    /// Стабильный глобальный id окна для IPC (protocol_id ссылается только внутри клиента).
    fn window_id(&self, surface: &WlSurface) -> u64 {
        let mut ids = self.window_ids.borrow_mut();
        if let Some(id) = ids.get(surface) {
            return *id;
        }
        let id = self.next_window_id.get();
        self.next_window_id.set(id + 1);
        ids.insert(surface.clone(), id);
        id
    }

    /// Одно окно в JSON: id, заголовок, app_id, фокус и геометрия (для миниатюр Alt+Tab).
    fn window_json(&self, win: &Window, focus: Option<&WlSurface>) -> Option<Value> {
        let surface = win.toplevel()?.wl_surface();
        let (title, app_id) = with_states(surface, |states| {
            let d = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            (d.title.clone().unwrap_or_default(), d.app_id.clone().unwrap_or_default())
        });
        let geo = self.space.element_geometry(win);
        let (x, y, w, h) = geo
            .map(|g| (g.loc.x, g.loc.y, g.size.w, g.size.h))
            .unwrap_or((0, 0, 0, 0));
        Some(json!({
            "id": self.window_id(surface),
            "title": title,
            "app_id": app_id,
            "focused": focus == Some(surface),
            "minimized": self.minimized.iter().any(|w| w == win),
            "x": x,
            "y": y,
            "w": w,
            "h": h,
        }))
    }

    pub fn windows_json(&self) -> String {
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        let mut windows: Vec<Value> = self
            .space
            .elements()
            .chain(self.minimized.iter())
            .filter_map(|w| self.window_json(w, focus.as_ref()))
            .collect();
        // стабильный порядок (по времени создания), а не по стеку окон
        windows.sort_by_key(|v| v["id"].as_u64());
        json!({"event": "windows", "windows": windows}).to_string()
    }

    /// Событие для оверлея Alt+Tab. Порядок окон — сверху вниз по стеку.
    pub fn alttab_json(&self) -> Option<String> {
        let at = self.alttab.as_ref()?;
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        let windows: Vec<Value> = at
            .windows
            .iter()
            .filter_map(|w| self.window_json(w, focus.as_ref()))
            .collect();
        let output = self.space.outputs().next()?;
        let mode = output.current_mode()?;
        let scale = output.current_scale().fractional_scale();
        Some(
            json!({
                "event": "alttab",
                "windows": windows,
                "index": at.index,
                "shot": at.shot,
                "output": { "w": mode.size.w, "h": mode.size.h, "scale": scale },
            })
            .to_string(),
        )
    }

    pub fn broadcast_alttab(&mut self) {
        if let Some(line) = self.alttab_json() {
            self.ipc_broadcast_raw(&line);
        }
    }

    /// Alt+Tab (или Shift+Alt+Tab): открыть переключатель либо перейти к следующему окну.
    pub fn alttab_open(&mut self, reverse: bool) {
        if self.alttab.is_some() {
            self.alttab_step(if reverse { -1 } else { 1 });
            return;
        }
        let mut windows: Vec<Window> = self.space.elements().rev().cloned().collect();
        // Свёрнутые окна тоже участвуют в Alt+Tab (как в Windows).
        for w in &self.minimized {
            if !windows.iter().any(|x| x == w) {
                windows.push(w.clone());
            }
        }
        if windows.is_empty() {
            return;
        }
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        let current = windows
            .iter()
            .position(|w| w.toplevel().is_some_and(|t| Some(t.wl_surface()) == focus.as_ref()));
        let len = windows.len();
        let index = match current {
            Some(i) if len > 1 => (i + if reverse { len - 1 } else { 1 }) % len,
            Some(i) => i,
            None if len > 1 => {
                if reverse {
                    len - 1
                } else {
                    1
                }
            }
            None => 0,
        };
        self.alttab = Some(crate::state::AltTabState {
            windows,
            index,
            shot: None,
        });
        // Сразу показываем оверлей (пока без миниатюр); снимок делается в Redraw,
        // где доступен рендерер, и будет разослан вторым событием.
        self.broadcast_alttab();
        self.alttab_capture_pending = true;
    }

    pub fn alttab_step(&mut self, delta: isize) {
        let Some(len) = self.alttab.as_ref().map(|at| at.windows.len()) else {
            return;
        };
        if len == 0 {
            self.alttab = None;
            return;
        }
        if let Some(at) = self.alttab.as_mut() {
            at.index = (at.index as isize + delta).rem_euclid(len as isize) as usize;
        }
        self.broadcast_alttab();
    }

    pub fn alttab_set_shot(&mut self, shot: Option<String>) {
        if let Some(at) = self.alttab.as_mut() {
            at.shot = shot.clone();
        }
        // Старый BMP больше не нужен — не копим мегабайты в /tmp.
        if let Some(old) = self.alttab_last_shot.replace(shot.clone().unwrap_or_default()) {
            if !old.is_empty() && shot.as_deref() != Some(old.as_str()) {
                let _ = std::fs::remove_file(old);
            }
        }
        self.broadcast_alttab();
    }

    pub fn alttab_commit(&mut self) {
        let Some(at) = self.alttab.take() else {
            return;
        };
        if let Some(w) = at.windows.get(at.index).cloned() {
            self.focus_window(w);
        }
        self.ipc_broadcast(&json!({"event": "alttab_end"}));
    }

    pub fn alttab_cancel(&mut self) {
        if self.alttab.take().is_some() {
            self.ipc_broadcast(&json!({"event": "alttab_end"}));
        }
    }

    pub fn alttab_pick(&mut self, id: u64) {
        let win = self
            .alttab
            .as_ref()
            .and_then(|at| {
                at.windows
                    .iter()
                    .find(|w| {
                        w.toplevel()
                            .is_some_and(|t| self.window_id(t.wl_surface()) == id)
                    })
                    .cloned()
            })
            .or_else(|| self.window_by_id(id));
        if let Some(w) = win {
            self.alttab = None;
            self.focus_window(w);
            self.ipc_broadcast(&json!({"event": "alttab_end"}));
        }
    }

    fn ipc_send_to(&mut self, id: u64, line: &str) {
        if let Some((_, s)) = self.ipc_clients.iter_mut().find(|(cid, _)| *cid == id) {
            let _ = s.write_all(line.as_bytes()).and_then(|_| s.write_all(b"\n"));
        }
    }

    pub fn ipc_broadcast_raw(&mut self, line: &str) {
        self.ipc_clients.retain_mut(|(_, s)| {
            s.write_all(line.as_bytes()).and_then(|_| s.write_all(b"\n")).is_ok()
        });
    }

    pub fn ipc_broadcast(&mut self, v: &Value) {
        self.ipc_broadcast_raw(&v.to_string());
    }

    fn ipc_tick(&mut self) {
        // Если Start screen / Charms скрылись, фокус мог остаться на их layer-поверхности.
        // Возвращаем его верхнему окну, иначе терминал «не печатает».
        self.ensure_keyboard_focus();
        if self.ipc_clients.is_empty() {
            return;
        }
        let snapshot = self.windows_json();
        if snapshot != self.ipc_last_windows {
            self.ipc_last_windows = snapshot.clone();
            self.ipc_broadcast_raw(&snapshot);
        }
    }

    fn window_by_id(&self, id: u64) -> Option<Window> {
        self.space
            .elements()
            .chain(self.minimized.iter())
            .find(|w| w.toplevel().is_some_and(|t| self.window_id(t.wl_surface()) == id))
            .cloned()
    }

    fn ipc_command(&mut self, v: Value) {
        let id = v["id"].as_u64();
        match v["cmd"].as_str() {
            Some("focus") => {
                if let Some(w) = id.and_then(|id| self.window_by_id(id)) {
                    self.focus_window(w);
                }
            }
            Some("close") => {
                if let Some(w) = id.and_then(|id| self.window_by_id(id)) {
                    w.toplevel().unwrap().send_close();
                }
            }
            Some("alttab_open") => self.alttab_open(false),
            Some("alttab_next") => {
                if self.alttab.is_some() {
                    self.alttab_step(1);
                } else {
                    self.alttab_open(false);
                }
            }
            Some("alttab_prev") => {
                if self.alttab.is_some() {
                    self.alttab_step(-1);
                } else {
                    self.alttab_open(true);
                }
            }
            Some("alttab_cancel") => self.alttab_cancel(),
            Some("alttab_pick") => {
                if let Some(id) = id {
                    self.alttab_pick(id);
                }
            }
            _ => {}
        }
    }

    /// Не оставлять клавиатурный фокус на скрывшейся layer-поверхности.
    pub fn ensure_keyboard_focus(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let Some(focus) = keyboard.current_focus() else {
            return;
        };
        if self
            .space
            .elements()
            .any(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &focus))
        {
            return;
        }
        let mapped_layer = self.space.outputs().any(|output| {
            let map = layer_map_for_output(output);
            map.layer_for_surface(&focus, WindowSurfaceType::TOPLEVEL)
                .is_some_and(|l| l.can_receive_keyboard_focus() && map.layer_geometry(l).is_some())
        });
        if mapped_layer {
            return;
        }
        let top = self
            .space
            .elements()
            .last()
            .and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
        keyboard.set_focus(self, top, SERIAL_COUNTER.next_serial());
    }

    /// Поднять окно наверх и отдать ему клавиатурный фокус.
    pub fn focus_window(&mut self, window: Window) {
        if self.minimized.iter().any(|w| w == &window) {
            self.restore_window(&window);
            return;
        }
        self.space.raise_element(&window, true);
        let surface = window.toplevel().unwrap().wl_surface().clone();
        let keyboard = self.seat.get_keyboard().unwrap();
        keyboard.set_focus(self, Some(surface), SERIAL_COUNTER.next_serial());
        self.space.elements().for_each(|w| {
            w.toplevel().unwrap().send_pending_configure();
        });
    }

    /// Alt+Tab / верхний левый угол: самое нижнее окно становится верхним.
    pub fn cycle_windows(&mut self) {
        let bottom = self.space.elements().next().cloned();
        if let Some(w) = bottom {
            self.focus_window(w);
        }
    }

    pub fn close_focused(&mut self) {
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        if let Some(w) = self
            .space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| Some(t.wl_surface()) == focus.as_ref()))
        {
            w.toplevel().unwrap().send_close();
        }
    }
}
