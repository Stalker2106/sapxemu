//! "Controller" window: current instruction and phase, the step counter
//! card and the micro-steps of the instruction in the IR.

use imgui::{Condition, TableBgTarget, TableFlags};

use super::{
    card::{card, Card},
    theme::{line_color, Rgba, DIM, EXEC, FETCH, GRAY, MISC},
    layout, Frame, Win,
};
use crate::control::sequencer::FETCH_STEPS;

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.controller;
    if !open {
        return;
    }
    let ui = f.ui;
    let clock_low = !f.emu.clock.is_high();
    let computer = &f.emu.computer;
    let ticks = f.emu.ticks();
    let sequencer = computer.sequencer.borrow();
    let step = sequencer.current_step();
    let fetching = step < FETCH_STEPS;
    // T0-T4 always. While fetching (T0-T1) the IR still holds the previous
    // instruction, so T2-T4 are drawn dimmed: they are not known yet.
    let steps = sequencer.instruction_steps();
    let phase_color: Rgba = if fetching { FETCH } else { EXEC };
    // The step decoder's T5 output is wired to the counter's clear input:
    // the count never rests on 5, it goes 4 -> 0 at once. Show that pulse
    // during the half cycle right after the counter wrapped.
    let reset_pulse = step == 0 && clock_low && f.emu.edges > 0;
    let rst_color: Rgba = if reset_pulse { MISC } else { DIM };

    ui.window("Controller")
        .position(layout(ui, Win::Controller).0, Condition::FirstUseEver)
        .size(layout(ui, Win::Controller).1, Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            ui.text("Instruction:");
            ui.same_line();
            if fetching {
                ui.text_colored(FETCH, "fetching…");
            } else {
                match sequencer.decoder().lookup(&computer.ir.borrow().opcode()) {
                    Some(op) => ui.text_colored(EXEC, op.to_string()),
                    None => ui.text_colored(DIM, "???"),
                }
            }
            ui.text("Phase:");
            ui.same_line();
            ui.text_colored(phase_color, if fetching { "FETCH" } else { "EXECUTE" });
            ui.text(format!("Tick: {ticks}"));
            ui.separator();

            // Counts on the falling edge (inverted clock); its outputs are
            // the low address bits of the microcode ROM.
            let counter = computer.step_counter.borrow();
            let note = format!("T{step}");
            card(ui, &Card {
                title: "Step Counter",
                badges: vec![("RST".into(), rst_color)],
                value: counter.q(),
                value_text: None,
                note: &note,
                note_color: phase_color,
                active: clock_low.then_some(MISC),
            });
            if ui.is_item_hovered() {
                ui.tooltip_text("Counts on the falling clock edge. RST: when the count reaches 5, the decoder's T5 output clears it back to 0.");
            }
            ui.separator();

            let Some(_table) = ui.begin_table_with_flags("steps", 2, TableFlags::BORDERS | TableFlags::SIZING_FIXED_FIT) else {
                return;
            };
            ui.table_setup_column("Step");
            ui.table_setup_column("Control lines");
            ui.table_headers_row();
            for (t, lines) in steps.iter().enumerate() {
                ui.table_next_row();
                let color = if t < FETCH_STEPS { FETCH } else { EXEC };
                if t == step {
                    ui.table_set_bg_color(TableBgTarget::ROW_BG1, [color[0], color[1], color[2], 0.30]);
                }
                let stale = fetching && t >= FETCH_STEPS;
                ui.table_set_column_index(0);
                ui.text_colored(if stale { DIM } else { color }, format!("T{t}"));
                ui.same_line();
                ui.text_colored(GRAY, if t < FETCH_STEPS { "F" } else { "E" });
                ui.table_set_column_index(1);
                if lines.is_empty() {
                    ui.text_colored(DIM, "—");
                }
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        ui.same_line();
                    }
                    ui.text_colored(if stale { DIM } else { line_color(line) }, line.to_string());
                }
                if stale && ui.is_item_hovered() {
                    ui.tooltip_text("Previous instruction: the new opcode reaches the IR at the end of T1");
                }
            }
            // T5 is not a step: reaching it clears the counter.
            ui.table_next_row();
            if reset_pulse {
                ui.table_set_bg_color(TableBgTarget::ROW_BG1, [MISC[0], MISC[1], MISC[2], 0.30]);
            }
            ui.table_set_column_index(0);
            ui.text_colored(rst_color, "T5");
            ui.same_line();
            ui.text_colored(rst_color, "RST");
            ui.table_set_column_index(1);
            ui.text_colored(rst_color, "clears the step counter → T0");
            if ui.is_item_hovered() {
                ui.tooltip_text("Not a step: the step decoder's T5 output is wired to the counter's clear input, so the count goes from 4 straight back to 0.");
            }
        });
    f.state.visible.controller = open;
}
