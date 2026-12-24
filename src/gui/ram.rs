//! "RAM" window: usage bar and an address/data table, PC row in red, empty
//! rows dimmed, MAR row highlighted. Header buttons switch the number base.

use imgui::{Condition, TableBgTarget, TableFlags, TableRowFlags};

use super::{
    assets::ICON_ERASE,
    theme::{EMPTY_ROW, PC_ROW, ROW_HIGHLIGHT, WHITE},
    layout, Frame, Win,
};
use crate::{
    bitvecutils::{bitvec_to_usize, get_bitvec_subset},
    config::{OPCODE_SIZE, RAM_SIZE, WORD_SIZE},
    control::decoder::Decoder,
};

const ADDR_BITS: usize = WORD_SIZE - OPCODE_SIZE;

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.ram;
    if !open {
        return;
    }
    let ui = f.ui;
    let fonts = f.fonts;
    let focus = std::mem::take(&mut f.state.focus_ram);
    let mut reset = false;
    let (mut addr_base, mut data_base) = (f.state.addr_base, f.state.data_base);
    let computer = &f.emu.computer;
    ui.window("RAM")
        .position(layout(ui, Win::Ram).0, Condition::FirstUseEver)
        .size(layout(ui, Win::Ram).1, Condition::FirstUseEver)
        .focused(focus)
        .opened(&mut open)
        .build(|| {
            let words = &computer.ram.memory;
            // Used = up to the last non-zero word.
            let used = (0..words.len()).rev().find(|&i| words[i].any()).map_or(0, |i| i + 1);
            // Layout (words × bits), then usage.
            ui.text(format!("RAM {RAM_SIZE}×{WORD_SIZE}"));
            if ui.is_item_hovered() {
                ui.tooltip_text(format!("{RAM_SIZE} words of {WORD_SIZE} bits ({} bits)", RAM_SIZE * WORD_SIZE));
            }
            ui.same_line();
            let width = ui.content_region_avail()[0] - 40.0;
            let fraction = used as f32 / RAM_SIZE as f32;
            imgui::ProgressBar::new(fraction)
                .overlay_text(format!("{used}/{RAM_SIZE} used · {:.0}%", fraction * 100.0))
                .size([width, 0.0])
                .build(ui);
            if ui.is_item_hovered() {
                ui.tooltip_text("Words up to the last non-zero one");
            }
            ui.same_line();
            {
                let _font = ui.push_font(fonts.icons);
                reset = ui.button_with_size(ICON_ERASE, [32.0, 32.0]);
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Restart computer (reload the program)");
            }

            let Some(_table) = ui.begin_table_with_flags("ram", 2, TableFlags::BORDERS) else { return };
            ui.table_setup_column("Address");
            ui.table_setup_column("Data");
            // Custom header: column name plus a base button, as in MiniXBVM.
            ui.table_next_row_with_flags(TableRowFlags::HEADERS);
            for (column, name) in ["Address", "Data"].into_iter().enumerate() {
                ui.table_set_column_index(column);
                let _id = ui.push_id_usize(column);
                let start = ui.cursor_pos()[0];
                let width = ui.content_region_avail()[0];
                ui.table_header(name);
                ui.same_line_with_pos(start + width - 34.0);
                let base = if column == 0 { &mut addr_base } else { &mut data_base };
                if ui.button_with_size(base.label(), [34.0, 0.0]) {
                    *base = base.next(column == 1);
                }
            }

            let decoder = Decoder::new();
            let pc = bitvec_to_usize(&computer.pc.read());
            let mar = bitvec_to_usize(&computer.mar.borrow().read());
            for (addr, word) in words.iter().enumerate() {
                ui.table_next_row();
                if addr == mar {
                    ui.table_set_bg_color(TableBgTarget::ROW_BG1, ROW_HIGHLIGHT);
                }
                let color = if addr == pc {
                    PC_ROW
                } else if addr >= used {
                    EMPTY_ROW
                } else {
                    WHITE
                };
                ui.table_set_column_index(0);
                ui.text_colored(color, addr_base.format(addr, ADDR_BITS));
                ui.table_set_column_index(1);
                ui.text_colored(color, data_base.format(bitvec_to_usize(word), WORD_SIZE));
                if ui.is_item_hovered() {
                    let opcode = get_bitvec_subset(word, ADDR_BITS, OPCODE_SIZE);
                    let operand = bitvec_to_usize(&get_bitvec_subset(word, 0, ADDR_BITS));
                    let what = decoder.lookup(&opcode).map_or("data".to_string(), |op| format!("{op} {operand}"));
                    ui.tooltip_text(what);
                }
            }
        });
    f.state.addr_base = addr_base;
    f.state.data_base = data_base;
    f.state.visible.ram = open;
    if reset {
        f.emu.reset();
    }
}
