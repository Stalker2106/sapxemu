//! Module card: name, control-line badges, one cell per bit, value and note.
//! Used by the schematic and the controller window.

use bit_vec::BitVec;
use imgui::{DrawListMut, Ui};

use super::theme::{Rgba, DIM, GRAY, WHITE};
use crate::bitvecutils::bitvec_to_usize;

pub const CARD_H: f32 = 68.0;
const BIT_CELL: f32 = 14.0;
const PAD: f32 = 8.0;
const CARD_BG: Rgba = [0.08, 0.08, 0.09, 0.95];
const LED_ON: Rgba = [0.95, 0.95, 0.95, 1.0];

pub struct Card<'a> {
    pub title: &'a str,
    /// Right-aligned labels next to the title (control lines), with colours.
    pub badges: Vec<(String, Rgba)>,
    pub value: &'a BitVec,
    /// Text under the bits; hex and decimal of the value when `None`.
    pub value_text: Option<String>,
    /// Right-aligned text on the value line.
    pub note: &'a str,
    pub note_color: Rgba,
    /// Border colour when active; `None` draws an idle card.
    pub active: Option<Rgba>,
}

pub fn hex_dec(bits: &BitVec) -> String {
    let v = bitvec_to_usize(bits);
    format!("0x{v:0w$X} · {v}", w = bits.len().div_ceil(4))
}

/// Draw a card in the rectangle starting at `min`.
pub fn draw_card(draw: &DrawListMut, ui: &Ui, min: [f32; 2], width: f32, card: &Card) {
    let max = [min[0] + width, min[1] + CARD_H];
    draw.add_rect(min, max, CARD_BG).filled(true).rounding(4.0).build();
    draw.add_rect(min, max, card.active.unwrap_or(DIM))
        .rounding(4.0)
        .thickness(if card.active.is_some() { 2.0 } else { 1.0 })
        .build();

    let line_h = ui.text_line_height();
    draw.add_text([min[0] + PAD, min[1] + 5.0], WHITE, card.title);
    let mut x = max[0] - PAD;
    for (text, color) in card.badges.iter().rev() {
        x -= ui.calc_text_size(text)[0];
        draw.add_text([x, min[1] + 5.0], *color, text);
        x -= 6.0;
    }

    // One cell per bit, most significant first.
    let bits = card.value.len();
    let cells_y = min[1] + 5.0 + line_h + 6.0;
    for i in 0..bits {
        let cx = min[0] + PAD + i as f32 * (BIT_CELL + 3.0);
        let (c0, c1) = ([cx, cells_y], [cx + BIT_CELL, cells_y + BIT_CELL]);
        if card.value.get(bits - 1 - i).unwrap_or(false) {
            draw.add_rect(c0, c1, LED_ON).filled(true).rounding(2.0).build();
        } else {
            draw.add_rect(c0, c1, DIM).rounding(2.0).build();
        }
    }
    let text_y = cells_y + BIT_CELL + 5.0;
    let value_text = card.value_text.clone().unwrap_or_else(|| hex_dec(card.value));
    draw.add_text([min[0] + PAD, text_y], GRAY, value_text);
    if !card.note.is_empty() {
        let w = ui.calc_text_size(card.note)[0];
        draw.add_text([max[0] - PAD - w, text_y], card.note_color, card.note);
    }
}

/// Draw a card at the cursor, spanning the available width, and advance.
pub fn card(ui: &Ui, card: &Card) {
    let min = ui.cursor_screen_pos();
    let width = ui.content_region_avail()[0];
    draw_card(&ui.get_window_draw_list(), ui, min, width, card);
    ui.dummy([width, CARD_H]);
}
