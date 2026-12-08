//! Server-side decorations in Windows 8.1 style.
//!
//! Draws a thin border around each toplevel (accent when focused, gray otherwise),
//! a caption strip with Minimize / Maximize / Close buttons, and handles hit testing.
//! The frame is rendered as custom render elements above the client surfaces;
//! decorations of lower windows are clipped against frames of higher windows so
//! they never shine through a foreground window. The client surface is inset by
//! the decoration margins when mapped into the space.

use std::sync::atomic::{AtomicUsize, Ordering};

use smithay::{
    backend::renderer::{
        Color32F,
        element::{
            Id, Kind,
            solid::SolidColorRenderElement,
        },
    },
    desktop::{Space, Window},
    utils::{Logical, Point, Rectangle, Scale, Size},
    wayland::seat::WaylandFocus,
};

use crate::{Smallvil, grabs::ResizeEdge};

/// Width of the left/right border in logical pixels.
pub const BORDER: i32 = 5;
/// Caption strip height in logical pixels.
pub const TOP_BORDER: i32 = 30;
/// The reference frame has a slightly thicker bottom edge.
pub const BOTTOM_BORDER: i32 = 8;
/// Width of each caption button hit area.
pub const BUTTON_W: i32 = 46;
/// Vertical offset of the button module from the frame top edge. It was lifted
/// 10 px, then lowered back by 10 px, so the button now starts at the frame top.
pub const BUTTON_LIFT: i32 = 0;
/// Shortened button height: the module is 20 px tall and leaves the lower third
/// of the caption strip as a plain gradient.
pub const BUTTON_H: i32 = 20;

// Focused frame follows the Win8.1 accent gradient sampled from the reference:
// light blue at the left/top, deeper blue in the middle, light blue at right.
const ACCENT_LEFT: Color32F = Color32F::new(0.0, 0.616, 0.988, 1.0); // #009dfc
const ACCENT_MID: Color32F = Color32F::new(0.0, 0.471, 0.812, 1.0); // #0078cf
const ACCENT_RIGHT: Color32F = Color32F::new(0.0, 0.647, 0.992, 1.0); // #00a5fd
const ACCENT_BOTTOM_LEFT: Color32F = Color32F::new(0.0, 0.596, 0.957, 1.0); // #0098f4
const ACCENT_BOTTOM_RIGHT: Color32F = Color32F::new(0.0, 0.725, 1.0, 1.0); // #00b9ff
const BORDER_GRAY: Color32F = Color32F::new(0.63, 0.63, 0.63, 1.0); // #a0a0a0

// Caption buttons are separate modules sitting ON the frame, not flat glyphs
// painted into it: a dark outline, a fill and a 1 px top/left highlight plus
// bottom/right shadow.
const MODULE_OUTLINE_FOCUSED: Color32F = Color32F::new(0.0, 0.24, 0.44, 1.0);
const MODULE_FILL_FOCUSED: Color32F = Color32F::new(0.0, 0.42, 0.72, 1.0);
const MODULE_HI_FOCUSED: Color32F = Color32F::new(0.0, 0.62, 0.90, 1.0);
const MODULE_SH_FOCUSED: Color32F = Color32F::new(0.0, 0.28, 0.50, 1.0);
const MODULE_OUTLINE_IDLE: Color32F = Color32F::new(0.58, 0.58, 0.58, 1.0);
const MODULE_FILL_IDLE: Color32F = Color32F::new(0.82, 0.82, 0.82, 1.0);
const MODULE_HI_IDLE: Color32F = Color32F::new(0.95, 0.95, 0.95, 1.0);
const MODULE_SH_IDLE: Color32F = Color32F::new(0.68, 0.68, 0.68, 1.0);
const MODULE_HOVER_FOCUSED: Color32F = Color32F::new(0.0, 0.53, 0.83, 1.0);
const MODULE_HOVER_IDLE: Color32F = Color32F::new(0.90, 0.90, 0.90, 1.0);
const CLOSE_HOVER: Color32F = Color32F::new(0.86, 0.20, 0.18, 1.0); // #dc332e
const CLOSE_HOVER_OUTLINE: Color32F = Color32F::new(0.52, 0.10, 0.09, 1.0);
const CLOSE_HOVER_HI: Color32F = Color32F::new(0.95, 0.36, 0.32, 1.0);
const CLOSE_HOVER_SH: Color32F = Color32F::new(0.70, 0.12, 0.10, 1.0);
const GLYPH_ON_MODULE: Color32F = Color32F::new(1.0, 1.0, 1.0, 1.0);
const GLYPH_IDLE: Color32F = Color32F::new(0.18, 0.18, 0.18, 1.0);
const GLYPH_ON_CLOSE: Color32F = Color32F::new(1.0, 1.0, 1.0, 1.0);

/// Solid-color elements have no surface commits, but the damage tracker still
/// needs to notice focus/hover color changes. Bump this once per render so
/// every decoration rectangle is treated as newly committed.
static DECOR_COMMIT: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorButton {
    Minimize,
    Maximize,
    Close,
}

/// Result of hit-testing a point against all decorations.
#[derive(Debug, Clone)]
pub enum DecorHit {
    Button(Window, DecorButton),
    Titlebar(Window),
    /// Window border, with the resize edges implied by the hit position.
    Border(Window, ResizeEdge),
}

/// Convert a frame position (top-left of the decorated window) to the position
/// where the client surface must be mapped inside the space.
pub fn frame_to_client(pos: Point<i32, Logical>) -> Point<i32, Logical> {
    pos + Point::from((BORDER, TOP_BORDER))
}

/// Convert a client-surface position back to the frame position.
pub fn client_to_frame(pos: Point<i32, Logical>) -> Point<i32, Logical> {
    pos - Point::from((BORDER, TOP_BORDER))
}

/// Geometry of the decorated frame (including border/caption strip), given the
/// client geometry and the frame position in space.
pub fn frame_geometry(client_geo: Rectangle<i32, Logical>, frame_pos: Point<i32, Logical>) -> Rectangle<i32, Logical> {
    Rectangle::new(
        frame_pos,
        Size::new(
            client_geo.size.w + 2 * BORDER,
            client_geo.size.h + TOP_BORDER + BOTTOM_BORDER,
        ),
    )
}

/// Rectangle of a caption button in frame-relative coordinates. The shortened
/// button sits at the top of the caption strip.
fn button_rect(index: usize, client_w: i32) -> Rectangle<i32, Logical> {
    let x = BORDER + client_w - (3 - index as i32) * BUTTON_W;
    Rectangle::new(Point::from((x, -BUTTON_LIFT)), Size::new(BUTTON_W, BUTTON_H))
}

/// Which button (if any) is under this frame-relative point.
pub fn button_at(point: Point<f64, Logical>, client_w: i32) -> Option<DecorButton> {
    for i in 0..3 {
        let r = button_rect(i, client_w);
        if r.contains(point.to_i32_round()) {
            return Some([DecorButton::Minimize, DecorButton::Maximize, DecorButton::Close][i]);
        }
    }
    None
}

/// Hit-test a global space point against the decorations of all windows.
/// Windows are checked top-to-bottom so the topmost frame wins.
pub fn hit_test<S: SpaceElementIter>(space: &S, point: Point<f64, Logical>) -> Option<DecorHit> {
    let p = point.to_i32_round();
    for (win, loc) in space.iter_top_down() {
        let geo = win.geometry();
        let frame_pos = client_to_frame(loc);
        let frame = frame_geometry(geo, frame_pos);
        let rel = p - frame_pos;
        let lifted = Rectangle::new(
            frame_pos + Point::from((BORDER, -BUTTON_LIFT)),
            Size::new(geo.size.w, BUTTON_H),
        );
        let in_lifted = lifted.contains(p);
        if !frame.contains(p) && !in_lifted {
            continue;
        }

        // Buttons may sit partly above the frame; that protruding part is
        // still part of the decoration hit area. The rest of the caption strip
        // moves the window.
        if in_lifted {
            if let Some(btn) = button_at(rel.to_f64(), geo.size.w) {
                return Some(DecorHit::Button(win.clone(), btn));
            }
            if rel.y >= 0 && rel.y < TOP_BORDER {
                return Some(DecorHit::Titlebar(win.clone()));
            }
        }

        if !frame.contains(p) {
            continue;
        }

        // Everything else on the frame is a resize border. Corners naturally
        // combine two edges so dragging them resizes in both directions.
        let mut edge = ResizeEdge::empty();
        if rel.x < BORDER {
            edge |= ResizeEdge::LEFT;
        } else if rel.x >= frame.size.w - BORDER {
            edge |= ResizeEdge::RIGHT;
        }
        if rel.y < TOP_BORDER {
            edge |= ResizeEdge::TOP;
        } else if rel.y >= frame.size.h - BOTTOM_BORDER {
            edge |= ResizeEdge::BOTTOM;
        }
        if !edge.is_empty() {
            return Some(DecorHit::Border(win.clone(), edge));
        }
        // Inside the client surface: not a decoration hit.
    }
    None
}

/// Helper trait to iterate windows top-down with their space locations.
pub trait SpaceElementIter {
    fn iter_top_down(&self) -> Vec<(Window, Point<i32, Logical>)>;
}

impl SpaceElementIter for Space<Window> {
    fn iter_top_down(&self) -> Vec<(Window, Point<i32, Logical>)> {
        self.elements()
            .rev()
            .filter_map(|w| self.element_location(w).map(|loc| (w.clone(), loc)))
            .collect()
    }
}

/// Build all decoration render elements for the given output scale.
pub fn render_elements(
    state: &Smallvil,
    scale: Scale<f64>,
) -> Vec<SolidColorRenderElement> {
    let mut out = Vec::new();
    let commit = DECOR_COMMIT.fetch_add(1, Ordering::Relaxed);

    // Frames of windows already visited are above the current window. Their
    // areas are removed from the current decoration rectangles so a background
    // frame never shows through a foreground window.
    let mut covered: Vec<Rectangle<i32, Logical>> = Vec::new();

    for (win, loc) in state.space.elements().rev().filter_map(|w| {
        state.space.element_location(w).map(|loc| (w.clone(), loc))
    }) {
        let client_geo = win.geometry();
        let frame_pos = client_to_frame(loc);
        let frame = frame_geometry(client_geo, frame_pos);
        let focused = state.is_focused_window(&win);

        // Stable id based on the client surface, namespaced per rectangle, so
        // damage tracking keeps working across frames and window moves.
        let base = win
            .wl_surface()
            .map(|s| Id::from_wayland_resource(s.as_ref()))
            .unwrap_or_else(Id::new);
        let mut counter = 0usize;
        let mut next = || {
            let id = base.namespaced(counter);
            counter += 1;
            id
        };

        // Elements are drawn front-to-back in vector order, so the first
        // elements pushed end up on top: glyph > highlight/shadow > fill >
        // outline > frame. Buttons are separate modules mounted on the frame.
        let glyph_color = if focused { GLYPH_ON_MODULE } else { GLYPH_IDLE };
        for i in 0..3 {
            let btn = [DecorButton::Minimize, DecorButton::Maximize, DecorButton::Close][i];
            let hit = Rectangle::new(
                button_rect(i, client_geo.size.w).loc + frame_pos,
                Size::new(BUTTON_W, BUTTON_H),
            );
            let hovered = state.hovered_decor.as_ref().is_some_and(|h| {
                h.0 == win && h.1 == btn
            });
            let close_hover = hovered && btn == DecorButton::Close;

            // The module keeps a 1 px gap on the sides and bottom, but its top
            // edge is flush with the lifted hit area: exactly 10 px above the
            // frame, so no visible pixels are lost to an inner inset.
            let module = Rectangle::new(
                hit.loc + Point::from((1, 0)),
                Size::new(hit.size.w - 2, hit.size.h - 1),
            );
            let inner = Rectangle::new(
                module.loc + Point::from((1, 1)),
                Size::new(module.size.w - 2, module.size.h - 2),
            );

            let (outline, fill, hi, sh) = if close_hover {
                (CLOSE_HOVER_OUTLINE, CLOSE_HOVER, CLOSE_HOVER_HI, CLOSE_HOVER_SH)
            } else if hovered {
                if focused {
                    (MODULE_OUTLINE_FOCUSED, MODULE_HOVER_FOCUSED, MODULE_HI_FOCUSED, MODULE_SH_FOCUSED)
                } else {
                    (MODULE_OUTLINE_IDLE, MODULE_HOVER_IDLE, MODULE_HI_IDLE, MODULE_SH_IDLE)
                }
            } else if focused {
                (MODULE_OUTLINE_FOCUSED, MODULE_FILL_FOCUSED, MODULE_HI_FOCUSED, MODULE_SH_FOCUSED)
            } else {
                (MODULE_OUTLINE_IDLE, MODULE_FILL_IDLE, MODULE_HI_IDLE, MODULE_SH_IDLE)
            };

            let color = if close_hover { GLYPH_ON_CLOSE } else { glyph_color };
            draw_glyph(&mut out, btn, hit, color, &mut next, scale, commit, &covered);

            // 1 px bevel inside the module fill.
            push_rect(&mut out, Rectangle::new(inner.loc, Size::new(inner.size.w, 1)), hi, &mut next, scale, commit, &covered);
            push_rect(&mut out, Rectangle::new(inner.loc, Size::new(1, inner.size.h)), hi, &mut next, scale, commit, &covered);
            push_rect(&mut out, Rectangle::new(inner.loc + Point::from((0, inner.size.h - 1)), Size::new(inner.size.w, 1)), sh, &mut next, scale, commit, &covered);
            push_rect(&mut out, Rectangle::new(inner.loc + Point::from((inner.size.w - 1, 0)), Size::new(1, inner.size.h)), sh, &mut next, scale, commit, &covered);
            push_rect(&mut out, inner, fill, &mut next, scale, commit, &covered);
            push_rect(&mut out, module, outline, &mut next, scale, commit, &covered);
        }

        // Frame strips are below the button modules. The focused frame is a
        // horizontal/vertical accent gradient like the reference; the
        // unfocused frame is a flat gray line.
        if focused {
            let top = Rectangle::new(frame_pos, Size::new(frame.size.w, TOP_BORDER));
            push_gradient_h(&mut out, top, ACCENT_LEFT, ACCENT_MID, ACCENT_RIGHT, &mut next, scale, commit, &covered);

            let side_h = frame.size.h - TOP_BORDER - BOTTOM_BORDER;
            if side_h > 0 {
                let left = Rectangle::new(
                    frame_pos + Point::from((0, TOP_BORDER)),
                    Size::new(BORDER, side_h),
                );
                push_gradient_v(&mut out, left, ACCENT_LEFT, ACCENT_MID, ACCENT_BOTTOM_LEFT, &mut next, scale, commit, &covered);
                let right = Rectangle::new(
                    frame_pos + Point::from((frame.size.w - BORDER, TOP_BORDER)),
                    Size::new(BORDER, side_h),
                );
                push_gradient_v(&mut out, right, ACCENT_RIGHT, ACCENT_RIGHT, ACCENT_BOTTOM_RIGHT, &mut next, scale, commit, &covered);
            }

            let bottom = Rectangle::new(
                frame_pos + Point::from((0, frame.size.h - BOTTOM_BORDER)),
                Size::new(frame.size.w, BOTTOM_BORDER),
            );
            push_gradient_h(&mut out, bottom, ACCENT_BOTTOM_LEFT, ACCENT_BOTTOM_LEFT, ACCENT_BOTTOM_RIGHT, &mut next, scale, commit, &covered);
        } else {
            push_rect(
                &mut out,
                Rectangle::new(frame_pos, Size::new(frame.size.w, TOP_BORDER)),
                BORDER_GRAY, &mut next, scale, commit, &covered,
            );
            push_rect(
                &mut out,
                Rectangle::new(frame_pos + Point::from((0, TOP_BORDER)), Size::new(BORDER, frame.size.h - TOP_BORDER - BOTTOM_BORDER)),
                BORDER_GRAY, &mut next, scale, commit, &covered,
            );
            push_rect(
                &mut out,
                Rectangle::new(frame_pos + Point::from((frame.size.w - BORDER, TOP_BORDER)), Size::new(BORDER, frame.size.h - TOP_BORDER - BOTTOM_BORDER)),
                BORDER_GRAY, &mut next, scale, commit, &covered,
            );
            push_rect(
                &mut out,
                Rectangle::new(frame_pos + Point::from((0, frame.size.h - BOTTOM_BORDER)), Size::new(frame.size.w, BOTTOM_BORDER)),
                BORDER_GRAY, &mut next, scale, commit, &covered,
            );
        }

        covered.push(frame);
    }

    out
}

const GRADIENT_STEPS: i32 = 20;

fn mix(a: Color32F, b: Color32F, t: f32) -> Color32F {
    let ca = a.components();
    let cb = b.components();
    Color32F::new(
        ca[0] + (cb[0] - ca[0]) * t,
        ca[1] + (cb[1] - ca[1]) * t,
        ca[2] + (cb[2] - ca[2]) * t,
        ca[3] + (cb[3] - ca[3]) * t,
    )
}

fn gradient3(a: Color32F, b: Color32F, c: Color32F, t: f32) -> Color32F {
    if t <= 0.5 {
        mix(a, b, t * 2.0)
    } else {
        mix(b, c, (t - 0.5) * 2.0)
    }
}

fn push_gradient_h(
    out: &mut Vec<SolidColorRenderElement>,
    rect: Rectangle<i32, Logical>,
    a: Color32F,
    b: Color32F,
    c: Color32F,
    next: &mut impl FnMut() -> Id,
    scale: Scale<f64>,
    commit: usize,
    covered: &[Rectangle<i32, Logical>],
) {
    if rect.size.w <= 0 || rect.size.h <= 0 {
        return;
    }
    let step = (rect.size.w + GRADIENT_STEPS - 1) / GRADIENT_STEPS;
    let end = rect.loc.x + rect.size.w;
    let mut x = rect.loc.x;
    while x < end {
        let w = step.min(end - x);
        let t = (x - rect.loc.x + w / 2) as f32 / rect.size.w as f32;
        push_rect(
            out,
            Rectangle::new(Point::from((x, rect.loc.y)), Size::new(w, rect.size.h)),
            gradient3(a, b, c, t),
            next,
            scale,
            commit,
            covered,
        );
        x += w;
    }
}

fn push_gradient_v(
    out: &mut Vec<SolidColorRenderElement>,
    rect: Rectangle<i32, Logical>,
    a: Color32F,
    b: Color32F,
    c: Color32F,
    next: &mut impl FnMut() -> Id,
    scale: Scale<f64>,
    commit: usize,
    covered: &[Rectangle<i32, Logical>],
) {
    if rect.size.w <= 0 || rect.size.h <= 0 {
        return;
    }
    let step = (rect.size.h + GRADIENT_STEPS - 1) / GRADIENT_STEPS;
    let end = rect.loc.y + rect.size.h;
    let mut y = rect.loc.y;
    while y < end {
        let h = step.min(end - y);
        let t = (y - rect.loc.y + h / 2) as f32 / rect.size.h as f32;
        push_rect(
            out,
            Rectangle::new(Point::from((rect.loc.x, y)), Size::new(rect.size.w, h)),
            gradient3(a, b, c, t),
            next,
            scale,
            commit,
            covered,
        );
        y += h;
    }
}

/// Push one decoration rectangle, minus every area covered by a window above.
fn push_rect(
    out: &mut Vec<SolidColorRenderElement>,
    rect: Rectangle<i32, Logical>,
    color: Color32F,
    next: &mut impl FnMut() -> Id,
    scale: Scale<f64>,
    commit: usize,
    covered: &[Rectangle<i32, Logical>],
) {
    for piece in clip_rect(rect, covered) {
        let physical = piece.to_physical_precise_round(scale);
        out.push(SolidColorRenderElement::new(
            next(),
            physical,
            commit,
            color,
            Kind::Unspecified,
        ));
    }
}

/// Remove all `cut` rectangles from `rect`, returning up to four bands.
fn clip_rect(
    rect: Rectangle<i32, Logical>,
    covered: &[Rectangle<i32, Logical>],
) -> Vec<Rectangle<i32, Logical>> {
    let mut pieces = vec![rect];
    for cut in covered {
        let mut next_pieces = Vec::new();
        for piece in pieces {
            next_pieces.extend(subtract_rect(piece, *cut));
        }
        pieces = next_pieces;
        if pieces.is_empty() {
            break;
        }
    }
    pieces
}

fn subtract_rect(
    rect: Rectangle<i32, Logical>,
    cut: Rectangle<i32, Logical>,
) -> Vec<Rectangle<i32, Logical>> {
    let Some(overlap) = rect.intersection(cut) else {
        return vec![rect];
    };
    let rx = rect.loc.x;
    let ry = rect.loc.y;
    let rr = rx + rect.size.w;
    let rb = ry + rect.size.h;
    let ox = overlap.loc.x;
    let oy = overlap.loc.y;
    let or = ox + overlap.size.w;
    let ob = oy + overlap.size.h;

    let mut out = Vec::new();
    if oy > ry {
        out.push(Rectangle::new(Point::from((rx, ry)), Size::new(rect.size.w, oy - ry)));
    }
    if ob < rb {
        out.push(Rectangle::new(Point::from((rx, ob)), Size::new(rect.size.w, rb - ob)));
    }
    if ox > rx {
        out.push(Rectangle::new(Point::from((rx, oy)), Size::new(ox - rx, overlap.size.h)));
    }
    if or < rr {
        out.push(Rectangle::new(Point::from((or, oy)), Size::new(rr - or, overlap.size.h)));
    }
    out
}

/// Draw a geometric glyph centered in the shortened 20 px button. Minimize and
/// maximize are about half their previous size; close is smaller still.
fn draw_glyph(
    out: &mut Vec<SolidColorRenderElement>,
    button: DecorButton,
    rect: Rectangle<i32, Logical>,
    color: Color32F,
    next: &mut impl FnMut() -> Id,
    scale: Scale<f64>,
    commit: usize,
    covered: &[Rectangle<i32, Logical>],
) {
    let cx = rect.loc.x + rect.size.w / 2;
    let cy = rect.loc.y + rect.size.h / 2;
    let mut line = |r: Rectangle<i32, Logical>| {
        push_rect(out, r, color, next, scale, commit, covered);
    };

    match button {
        DecorButton::Minimize => {
            line(Rectangle::new(Point::from((cx - 3, cy + 1)), Size::new(6, 1)));
        }
        DecorButton::Maximize => {
            // 6x6 rectangle outline with 1 px strokes.
            line(Rectangle::new(Point::from((cx - 3, cy - 3)), Size::new(6, 1)));
            line(Rectangle::new(Point::from((cx - 3, cy + 2)), Size::new(6, 1)));
            line(Rectangle::new(Point::from((cx - 3, cy - 3)), Size::new(1, 6)));
            line(Rectangle::new(Point::from((cx + 2, cy - 3)), Size::new(1, 6)));
        }
        DecorButton::Close => {
            // Tiny 7x7 X with 1 px strokes.
            for i in -3..=3 {
                line(Rectangle::new(Point::from((cx + i, cy + i)), Size::new(1, 1)));
                line(Rectangle::new(Point::from((cx + i, cy - i)), Size::new(1, 1)));
            }
        }
    }
}
