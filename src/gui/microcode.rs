//! "Microcode" window: every ROM address (opcode | step), its instruction and
//! its control word, one column per control line in that line's colour.

use imgui::{Condition, StyleVar, TableBgTarget, TableColumnFlags, TableColumnSetup, TableFlags, TableRowFlags};

use super::{
    theme::{line_color, Rgba, DIM, EXEC, FETCH, GRAY, ROW_HIGHLIGHT},
    layout, Frame, Win,
};
use crate::{
    config::{CONTROL_WORD_SIZE, MICROCODE_STEP_BITS, OPCODE_SIZE, STEPS_PER_INSTRUCTION},
    control::{control::MICROCODE_LINES, decoder::OpCode},
};

/// Rows the step counter never reaches.
const UNREACHABLE: Rgba = [0.25, 0.25, 0.25, 1.0];

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.microcode;
    if !open {
        return;
    }
    let ui = f.ui;
    let computer = &f.emu.computer;
    let sequencer = computer.sequencer.borrow();
    let current = sequencer.opcode() << MICROCODE_STEP_BITS | sequencer.current_step();
    let scroll_to = (f.state.last_rom_address != Some(current)).then_some(current);
    f.state.last_rom_address = Some(current);

    ui.window("Microcode")
        .position(layout(ui, Win::Microcode).0, Condition::FirstUseEver)
        .size(layout(ui, Win::Microcode).1, Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            // Usage bar, as in the RAM window. The ROM has holes (unused
            // steps of each opcode), so count the words that set any line.
            let size = computer.microcode.len();
            let used = computer.microcode.iter().filter(|word| word.any()).count();
            // Layout (words × bits), then usage.
            ui.text(format!("ROM {size}×{CONTROL_WORD_SIZE}"));
            if ui.is_item_hovered() {
                ui.tooltip_text(format!(
                    "{size} words of {CONTROL_WORD_SIZE} bits ({} bits)\naddress = opcode ({OPCODE_SIZE} bits) | step ({MICROCODE_STEP_BITS} bits)",
                    size * CONTROL_WORD_SIZE
                ));
            }
            ui.same_line();
            let fraction = used as f32 / size as f32;
            imgui::ProgressBar::new(fraction)
                .overlay_text(format!("{used}/{size} used · {:.0}%", fraction * 100.0))
                .size([ui.content_region_avail()[0], 0.0])
                .build(ui);
            if ui.is_item_hovered() {
                ui.tooltip_text("Microcode words that drive at least one control line");
            }

            // Bits are shown MSB first, like the ROM word is written.
            let lines: Vec<_> = MICROCODE_LINES.iter().rev().collect();
            let bits = lines.len();
            let _padding = ui.push_style_var(StyleVar::CellPadding([3.0, 1.0]));
            let flags = TableFlags::BORDERS_INNER_V | TableFlags::ROW_BG | TableFlags::SCROLL_Y | TableFlags::SIZING_FIXED_FIT;
            let Some(_table) = ui.begin_table_with_sizing("microcode", 2 + bits, flags, [0.0, ui.content_region_avail()[1]], 0.0) else {
                return;
            };
            ui.table_setup_scroll_freeze(2, 1);
            ui.table_setup_column("ADR");
            ui.table_setup_column("OP");
            for line in &lines {
                ui.table_setup_column_with(TableColumnSetup {
                    flags: TableColumnFlags::WIDTH_FIXED,
                    ..TableColumnSetup::new(line.to_string())
                });
            }

            // Header: each line's name written vertically above its bit.
            ui.table_next_row_with_flags(TableRowFlags::HEADERS);
            ui.table_set_column_index(0);
            ui.text_colored(GRAY, "\n\nADR");
            ui.table_set_column_index(1);
            ui.text_colored(GRAY, "\n\nOP");
            for (i, line) in lines.iter().enumerate() {
                ui.table_set_column_index(2 + i);
                let name = line.to_string();
                let vertical: Vec<String> = (0..3).map(|r| name.chars().nth(r).map_or(" ".into(), |c| c.to_string())).collect();
                ui.text_colored(line_color(line), vertical.join("\n"));
            }

            for (addr, word) in computer.microcode.iter().enumerate() {
                ui.table_next_row();
                if addr == current {
                    ui.table_set_bg_color(TableBgTarget::ROW_BG1, ROW_HIGHLIGHT);
                    if scroll_to.is_some() {
                        ui.set_scroll_here_y_with_ratio(0.5);
                    }
                }
                let opcode = addr >> MICROCODE_STEP_BITS;
                let step = addr & ((1 << MICROCODE_STEP_BITS) - 1);
                // The step counter is cleared on reaching 5: T5-T7 are never addressed.
                let unreachable = step >= STEPS_PER_INSTRUCTION;
                let pick = |c: Rgba| if unreachable { UNREACHABLE } else { c };
                ui.table_set_column_index(0);
                ui.text_colored(pick(EXEC), format!("{opcode:0w$b}", w = OPCODE_SIZE));
                if unreachable && ui.is_item_hovered() {
                    ui.tooltip_text("Never executed: the step counter is cleared when it reaches 5 (T0-T4 only)");
                }
                ui.same_line_with_spacing(0.0, 4.0);
                ui.text_colored(pick(FETCH), format!("{step:0w$b}", w = MICROCODE_STEP_BITS));
                ui.table_set_column_index(1);
                match OpCode::from_value(opcode) {
                    Some(op) => ui.text_colored(pick(EXEC), op.to_string()),
                    None => ui.text_colored(pick(DIM), "---"),
                }
                for (i, line) in lines.iter().enumerate() {
                    ui.table_set_column_index(2 + i);
                    let set = word.get(bits - 1 - i).unwrap_or(false);
                    let color: Rgba = if set { pick(line_color(line)) } else { pick(DIM) };
                    ui.text_colored(color, if set { "1" } else { "0" });
                }
            }
        });
    f.state.visible.microcode = open;
}
