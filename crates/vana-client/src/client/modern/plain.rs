//! Plain egui windows drawn before the game's art exists (the first run, the data-load error) in the theme: its
//! backdrop, frame, buttons, ticks, bar and colours.

use super::{Modern, borders, chrome, kit};
use egui::{Color32, Context, LayerId, Rect, Sense, Stroke, Ui, pos2, vec2};

impl Modern {
    /// The theme's colour `name` ("text", "gold", "alert" ...).
    pub fn plain_colour(&self, name: &str) -> Color32 {
        self.theme.color(name)
    }

    /// The screen under the window: the theme's darkest colour.
    pub fn plain_backdrop(&self, ctx: &Context) {
        ctx.layer_painter(LayerId::background()).rect_filled(ctx.content_rect(), 0.0, self.theme.color("charcoal"));
    }

    /// The theme's window frame over `r`, under the window's contents (on the backdrop's layer, after it).
    pub fn plain_frame(&self, ctx: &Context, r: Rect) {
        ctx.layer_painter(LayerId::background()).add(borders::window(self, "window_normal", r));
    }

    /// A button in the theme; true when clicked (never while `enabled` is false).
    pub fn plain_button(&self, ui: &mut Ui, label: &str, enabled: bool) -> bool {
        let s = kit::Btn { lit: false, cursor: false, off: !enabled };
        kit::clicked(&kit::button(ui, self, label, 0.0, s), s)
    }

    /// A tick box and its label in the theme; a click turns `on`.
    pub fn plain_check(&self, ui: &mut Ui, on: &mut bool, label: &str) {
        let size = self.theme.ui;
        let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(size), Color32::WHITE);
        let (r, resp) = ui.allocate_exact_size(vec2(size * 1.2 + 8.0 + g.size().x, size * 1.6), Sense::click());
        let side = size * 1.2;
        let bx = Rect::from_min_size(pos2(r.min.x, r.center().y - side / 2.0), vec2(side, side));
        let face = if resp.hovered() { "controls/input_focused" } else { "controls/input_normal" };
        chrome::nine(ui.painter(), self, face, bx, chrome::Scale::Fit(side), Color32::WHITE);
        if *on {
            let k = side / 16.0;
            let tick = [pos2(4.0, 8.5), pos2(7.0, 11.5), pos2(12.5, 5.0)].map(|q| bx.min + q.to_vec2() * k);
            ui.painter().line(tick.to_vec(), Stroke::new(2.0 * k.max(0.8), self.theme.color("gold")));
        }
        ui.painter().galley(pos2(bx.max.x + 8.0, r.center().y - g.size().y / 2.0), g, self.theme.color("text"));
        if resp.clicked() {
            *on = !*on;
        }
    }

    /// A progress bar `width` wide at `f` (0 .. 1), as the theme draws its bars.
    pub fn plain_bar(&self, ui: &mut Ui, f: f32, width: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
        chrome::gauge(ui.painter(), self, "cast", r, f, None);
    }
}
