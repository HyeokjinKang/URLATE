//! app/ui.rs
//! Pointer state and the widgets of the settings and dialogs.

use super::{App, What, svg};
use crate::gfx::{Base, WHITE, black, fade, hex, mont};
use femtovg::{Align, Color, Paint, Path};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn at(self, x: f32, y: f32) -> Rect {
        Rect { x, y, ..self }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn grow(self, by: f32) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + by * 2.0, self.h + by * 2.0)
    }

    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
}

struct List {
    id: &'static str,
    anchor: Rect,
    options: Vec<String>,
    selected: usize,
}

#[derive(Default)]
pub struct Ui {
    pub mouse: (f32, f32),
    /// Whether widgets take input now.
    pub enabled: bool,
    pub clip: Option<Rect>,
    pub wheel: f32,
    down: bool,
    pressed_at: Option<(f32, f32)>,
    released: Option<(f32, f32)>,
    drag: Option<&'static str>,
    hand: bool,
    shown_hand: bool,
    elapsed: f32,
    eases: HashMap<String, f32>,
    list: Option<List>,
    picked: Option<(&'static str, usize)>,
}

impl Ui {
    pub fn handle(&mut self, what: &What) {
        match what {
            What::Pointer(x, y) => self.mouse = (*x, *y),
            What::Button { number: 0, down: true } => {
                self.down = true;
                self.pressed_at = Some(self.mouse);
            }
            What::Button { number: 0, down: false } => {
                self.down = false;
                self.released = Some(self.mouse);
            }
            What::Wheel(delta) => self.wheel += delta,
            _ => {}
        }
    }

    /// Forgets a press that began on what is no longer there.
    pub fn release(&mut self) {
        self.down = false;
        self.pressed_at = None;
        self.released = None;
        self.drag = None;
        self.list = None;
    }

    pub fn begin(&mut self, elapsed: f32, enabled: bool) {
        self.elapsed = elapsed;
        self.enabled = enabled && self.list.is_none();
        self.hand = false;
        self.clip = None;
    }

    /// Ends a frame. Returns the pointer to show when it changed: a hand over what can be clicked.
    pub fn finish(&mut self) -> Option<bool> {
        self.wheel = 0.0;
        if self.released.take().is_some() {
            self.pressed_at = None;
            self.drag = None;
        }
        (self.hand != self.shown_hand).then(|| {
            self.shown_hand = self.hand;
            self.hand
        })
    }

    fn inside(&self, r: Rect, point: (f32, f32)) -> bool {
        r.contains(point) && self.clip.is_none_or(|clip| clip.contains(point))
    }

    pub fn hover(&self, r: Rect) -> bool {
        self.enabled && self.drag.is_none() && self.inside(r, self.mouse)
    }

    pub fn click(&mut self, r: Rect) -> bool {
        if !self.hover(r) {
            return false;
        }
        self.hand = true;
        self.released.is_some() && self.pressed_at.is_some_and(|at| self.inside(r, at))
    }

    /// A click anywhere, in the coordinates of the screen.
    pub fn click_anywhere(&mut self) -> bool {
        self.enabled && self.released.is_some() && self.pressed_at.is_some()
    }

    pub fn is_held(&self, r: Rect) -> bool {
        self.enabled && self.down && self.pressed_at.is_some_and(|at| self.inside(r, at))
    }

    /// Whether the pointer drags this widget, wherever it is by now.
    fn dragging(&mut self, id: &'static str, r: Rect) -> bool {
        if self.drag.is_none() && self.is_held(r) {
            self.drag = Some(id);
        }
        if self.enabled && self.inside(r, self.mouse) && self.drag.is_none() {
            self.hand = true;
        }
        self.enabled && self.drag == Some(id)
    }

    /// Moves a named value towards a target, taking `ms` to cross from 0 to 1.
    pub fn ease(&mut self, id: &str, target: f32, ms: f32) -> f32 {
        let step = self.elapsed / ms;
        match self.eases.get_mut(id) {
            Some(value) => {
                *value += (target - *value).clamp(-step, step);
                *value
            }
            None => {
                self.eases.insert(id.to_string(), target);
                target
            }
        }
    }

    pub fn close_list(&mut self) -> bool {
        self.list.take().is_some()
    }
}

/* ---- Scrolling ---------------------------------------------------------- */

#[derive(Default, Clone, Copy)]
pub struct Scroll {
    pub at: f32,
    pub target: f32,
}

impl Scroll {
    /// Follows the wheel over an area `view` high with `content` inside. Returns the scrolled distance.
    pub fn update(&mut self, ui: &Ui, area: Rect, content: f32) -> f32 {
        let end = (content - area.h).max(0.0);
        if ui.enabled && area.contains(ui.mouse) {
            self.target -= ui.wheel * area.h * 0.18;
        }
        self.target = self.target.clamp(0.0, end);
        self.at += (self.target - self.at) * (1.0 - (-ui.elapsed / 60.0).exp());
        if (self.target - self.at).abs() < 0.5 {
            self.at = self.target;
        }
        self.at = self.at.clamp(0.0, end);
        self.at.round()
    }

    /// Scrolls just far enough to show a part of the content.
    pub fn reveal(&mut self, top: f32, bottom: f32, view: f32) {
        if top < self.target {
            self.target = top;
        } else if bottom > self.target + view {
            self.target = bottom - view;
        }
    }

    pub fn jump(&mut self) {
        self.at = self.target;
    }
}

/* ---- Widgets ------------------------------------------------------------ */

/// Fill and text colour of a button.
pub type Tone = (&'static str, &'static str, &'static str);
pub const DARK: Tone = ("#373737", "#222222", "#ffffff");
pub const GRAY: Tone = ("#f2f2f2", "#e6e6e6", "#404040");
pub const RED: Tone = ("#e56464", "#d65151", "#ffffff");

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::rgbaf(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

impl App {
    pub(super) fn button(&mut self, r: Rect, label: &str, (fill, hover, ink): Tone) -> bool {
        let over = self.ui.hover(r);
        let clicked = self.ui.click(r);
        let vh = self.dim().vh(1.0);
        let t = self.ui.ease(
            &format!("button{label}{}", r.x as i32),
            if over { 1.0 } else { 0.0 },
            200.0,
        );
        let color = mix(hex(fill), hex(hover), t);
        self.g.round_rect(r.x, r.y, r.w, r.h, vh, &Paint::color(color));
        let (cx, cy) = r.center();
        self.g.text(
            label,
            cx,
            cy,
            mont(600, vh * 1.8),
            Align::Center,
            Base::Middle,
            hex(ink),
        );
        clicked
    }

    /// A button that leads to another screen.
    pub(super) fn arrow_button(&mut self, r: Rect, label: &str) -> bool {
        let clicked = self.button(r, "", DARK);
        let vh = self.dim().vh(1.0);
        let (_, cy) = r.center();
        self.g.text(
            label,
            r.x + vh * 2.0,
            cy,
            mont(600, vh * 1.8),
            Align::Left,
            Base::Middle,
            WHITE,
        );
        let (x, size) = (r.right() - vh * 2.0, vh * 0.45);
        let mut path = Path::new();
        path.move_to(x - size, cy - size);
        path.line_to(x, cy);
        path.line_to(x - size, cy + size);
        self.g.stroke(&path, &Paint::color(WHITE), vh * 0.2);
        clicked
    }

    /// A slider over the middle of `area`. Returns the new value while it moves.
    pub(super) fn slider(
        &mut self,
        id: &'static str,
        area: Rect,
        value: f32,
        low: f32,
        high: f32,
        step: f32,
    ) -> Option<f32> {
        let vh = self.dim().vh(1.0);
        let dragging = self.ui.dragging(id, area.grow(vh * 0.5));
        let over = dragging || self.ui.hover(area.grow(vh * 0.5));
        let mut value = value;
        let mut moved = None;
        if dragging {
            let ratio = ((self.ui.mouse.0 - area.x) / area.w).clamp(0.0, 1.0);
            let new = ((low + (high - low) * ratio) / step).round() * step;
            if new != value {
                moved = Some(new);
                value = new;
            }
        }
        let thickness = (vh * 0.56).max(2.0);
        let (_, cy) = area.center();
        let filled = area.w * ((value - low) / (high - low)).clamp(0.0, 1.0);
        let radius = thickness / 2.0;
        self.g.round_rect(
            area.x,
            cy - radius,
            area.w,
            thickness,
            radius,
            &Paint::color(hex("#e2e2e2")),
        );
        self.g.round_rect(
            area.x,
            cy - radius,
            filled,
            thickness,
            radius,
            &Paint::color(hex("#373737")),
        );
        let thumb = self.ui.ease(id, if over { 1.0 } else { 0.0 }, 150.0);
        if thumb > 0.0 {
            let r = vh * 1.1 * thumb;
            self.g.circle(area.x + filled, cy, r, &Paint::color(hex("#373737")));
            self.g
                .circle(area.x + filled, cy, (r - vh * 0.28).max(0.0), &Paint::color(WHITE));
        }
        moved
    }

    /// A switch at the right end of a row. Returns whether it was flipped.
    pub(super) fn toggle(&mut self, id: &'static str, right: f32, cy: f32, on: bool) -> bool {
        let vh = self.dim().vh(1.0);
        let r = Rect::new(right - vh * 5.4, cy - vh * 1.5, vh * 5.4, vh * 3.0);
        let clicked = self.ui.click(r);
        let t = self.ui.ease(id, if on { 1.0 } else { 0.0 }, 180.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let color = mix(hex("#dcdcdc"), hex("#373737"), t);
        self.g.round_rect(r.x, r.y, r.w, r.h, r.h / 2.0, &Paint::color(color));
        let x = r.x + vh * 1.5 + (r.w - vh * 3.0) * eased;
        self.g.circle(x, cy + vh * 0.1, vh * 1.15, &Paint::color(black(0.15)));
        self.g.circle(x, cy, vh * 1.15, &Paint::color(WHITE));
        clicked
    }

    /// A drop-down list. Returns the option that was picked.
    pub(super) fn choose(&mut self, id: &'static str, r: Rect, options: &[String], selected: usize) -> Option<usize> {
        let vh = self.dim().vh(1.0);
        let fill = if self.ui.hover(r) { "#ebebeb" } else { "#f2f2f2" };
        self.g.round_rect(r.x, r.y, r.w, r.h, vh, &Paint::color(hex(fill)));
        self.g
            .round_rect_line(r.x, r.y, r.w, r.h, vh, 1.0, &Paint::color(hex("#e4e4e4")));
        let (_, cy) = r.center();
        let font = mont(600, vh * 1.8);
        let label = self
            .g
            .fit(options.get(selected).map_or("", |s| s), font, r.w - vh * 6.0);
        self.g.text(
            &label,
            r.x + vh * 2.0,
            cy,
            font,
            Align::Left,
            Base::Middle,
            hex("#404040"),
        );
        self.draw_icon(svg!("nav-arrow-down"), r.right() - vh * 3.6, cy - vh * 1.1, vh * 2.2);
        if self.ui.click(r) {
            self.ui.list = Some(List {
                id,
                anchor: r,
                options: options.to_vec(),
                selected,
            });
            self.ui.released = None;
            self.ui.pressed_at = None;
        }
        self.ui
            .picked
            .take_if(|(picked, _)| *picked == id)
            .map(|(_, option)| option)
    }

    pub(super) fn draw_list(&mut self) {
        let Some(list) = &self.ui.list else { return };
        let d = self.dim();
        let vh = d.vh(1.0);
        let (id, anchor, options, selected) = (list.id, list.anchor, list.options.clone(), list.selected);
        let row = vh * 4.4;
        let pad = vh * 0.6;
        let height = row * options.len() as f32 + pad * 2.0;
        let below = anchor.bottom() + vh * 0.6;
        let y = if below + height > d.h {
            anchor.y - vh * 0.6 - height
        } else {
            below
        };
        let r = Rect::new(anchor.x, y, anchor.w, height);
        self.shadow(r, vh, 0.3);
        self.g.round_rect(r.x, r.y, r.w, r.h, vh, &Paint::color(WHITE));
        self.ui.enabled = true;
        let mut picked = None;
        for (i, option) in options.iter().enumerate() {
            let item = Rect::new(r.x + pad, r.y + pad + row * i as f32, r.w - pad * 2.0, row);
            let over = self.ui.hover(item);
            if self.ui.click(item) {
                picked = Some(i);
            }
            if over || i == selected {
                let fill = if i == selected {
                    hex("#373737")
                } else {
                    fade(black(1.0), 0.05)
                };
                self.g
                    .round_rect(item.x, item.y, item.w, item.h, vh * 0.7, &Paint::color(fill));
            }
            let ink = if i == selected { WHITE } else { hex("#404040") };
            let (_, cy) = item.center();
            self.g.text(
                option,
                item.x + vh * 1.4,
                cy,
                mont(600, vh * 1.8),
                Align::Left,
                Base::Middle,
                ink,
            );
        }
        if let Some(option) = picked {
            self.ui.picked = Some((id, option));
        }
        if self.ui.released.is_some() {
            self.ui.list = None;
        }
    }
}
