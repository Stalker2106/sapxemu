//! "Computer" window: the output display (7-segment), and the clock: run
//! state, tick, waveform, frequency and the transport buttons.

use imgui::{Condition, TreeNodeFlags};

use super::{
    clock_view::{draw_waveform, icon_button, waveform_halves, Icon, TRIGGER_HZ},
    layout,
    theme::{format_hz, Rgba, DIM, GRAY, LOAD, MISC, VERMILLION, WHITE},
    Frame, Win,
};
use crate::{bitvecutils::bitvec_to_usize, clock::FREQUENCIES};

const DIGITS: usize = 3;
const DISPLAY_H: f32 = 84.0;
const WAVE_H: f32 = 40.0;
const BUTTON: [f32; 2] = [52.0, 34.0];
const PANEL_BG: Rgba = [0.03, 0.03, 0.04, 1.0];

/// Run state shown in the panel and on the schematic's clock card.
pub fn run_state(emu: &crate::emulator::Emulator) -> (&'static str, Rgba) {
    if emu.computer.halted {
        ("Halted", MISC)
    } else if emu.clock.is_running() {
        ("Running", LOAD)
    } else {
        ("Paused", WHITE)
    }
}

/// Three 7-segment digits, unlit segments ("8") showing faintly behind.
fn display(ui: &imgui::Ui, value: usize, font: imgui::FontId) {
    let min = ui.cursor_screen_pos();
    let width = ui.content_region_avail()[0];
    let max = [min[0] + width, min[1] + DISPLAY_H];
    let draw = ui.get_window_draw_list();
    draw.add_rect(min, max, PANEL_BG).filled(true).rounding(4.0).build();
    draw.add_rect(min, max, DIM).rounding(4.0).build();
    let _font = ui.push_font(font);
    let [digit_w, digit_h] = ui.calc_text_size("8");
    let gap = 10.0;
    let total = DIGITS as f32 * digit_w + (DIGITS - 1) as f32 * gap;
    let x0 = min[0] + (width - total) / 2.0;
    let y = min[1] + (DISPLAY_H - digit_h) / 2.0;
    let text = format!("{value:>DIGITS$}");
    for (i, c) in text.chars().enumerate() {
        let x = x0 + i as f32 * (digit_w + gap);
        draw.add_text([x, y], [VERMILLION[0], VERMILLION[1], VERMILLION[2], 0.10], "8");
        if c != ' ' {
            draw.add_text([x, y], VERMILLION, c.to_string());
        }
    }
    drop(_font);
    ui.dummy([width, DISPLAY_H]);
}

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.computer;
    if !open {
        return;
    }
    let ui = f.ui;
    let emu = &mut *f.emu;
    let fonts = f.fonts;
    ui.window("Computer")
        .position(layout(ui, Win::Computer).0, Condition::FirstUseEver)
        .size(layout(ui, Win::Computer).1, Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            if ui.collapsing_header("Display", TreeNodeFlags::DEFAULT_OPEN) {
                display(ui, bitvec_to_usize(&emu.computer.reg_out.data), fonts.segment);
            }

            if ui.collapsing_header("Clock", TreeNodeFlags::DEFAULT_OPEN) {
                // State on the left, tick count on the right.
                let (state, color) = run_state(emu);
                ui.text_colored(color, state);
                ui.same_line();
                ui.text_colored(GRAY, "·");
                ui.same_line();
                let high = emu.clock.is_high();
                let frequency = emu.clock.frequency();
                let triggered = emu.clock.is_running() && frequency >= TRIGGER_HZ;
                if triggered {
                    // The level changes faster than the screen redraws.
                    ui.text_colored(LOAD, format_hz(frequency));
                } else {
                    ui.text_colored(if high { LOAD } else { GRAY }, if high { "HIGH" } else { "LOW" });
                }
                let tick = format!("Tick {}", emu.ticks());
                ui.same_line_with_pos(ui.window_content_region_max()[0] - ui.calc_text_size(&tick)[0]);
                ui.text(&tick);

                // Waveform of the last edges.
                let min = ui.cursor_screen_pos();
                let width = ui.content_region_avail()[0];
                let max = [min[0] + width, min[1] + WAVE_H];
                {
                    let draw = ui.get_window_draw_list();
                    draw.add_rect(min, max, PANEL_BG).filled(true).rounding(4.0).build();
                    let (lo, hi) = ([min[0] + 8.0, min[1] + 6.0], [max[0] - 8.0, max[1] - 6.0]);
                    draw_waveform(&draw, lo, hi, emu.edges, high, LOAD, waveform_halves(frequency), triggered);
                }
                ui.dummy([width, WAVE_H]);
                if ui.is_item_hovered() {
                    ui.tooltip_text(
                        "Clock signal. Registers latch on the rising edge; the step counter advances on the falling edge.\n\
                         From 8 Hz, while running, the view is triggered on the rising edge (like an oscilloscope) so it stands still.",
                    );
                }

                // Frequency.
                ui.set_next_item_width(-1.0);
                let mut index = emu.clock.freq_index() as i32;
                if ui
                    .slider_config("##frequency", 0, FREQUENCIES.len() as i32 - 1)
                    .display_format(format_hz(emu.clock.frequency()))
                    .build(&mut index)
                {
                    emu.clock.set_freq_index(index as usize);
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text("Clock frequency (Up / Down)");
                }

                // Transport, centred.
                ui.dummy([0.0, 2.0]);
                let spacing = ui.clone_style().item_spacing[0];
                let row_w = 4.0 * BUTTON[0] + 3.0 * spacing;
                let x = ui.cursor_pos()[0] + (ui.content_region_avail()[0] - row_w) / 2.0;
                ui.set_cursor_pos([x.max(ui.cursor_pos()[0]), ui.cursor_pos()[1]]);
                let halted = emu.computer.halted;
                let running = emu.clock.is_running();
                if icon_button(ui, "reset", Icon::Reset, BUTTON, true, "Restart: reset all registers and reload the program (R)") {
                    emu.reset();
                }
                ui.same_line();
                if icon_button(ui, "back", Icon::StepBack, BUTTON, emu.edges > 0, "Step one clock edge back (Left)") {
                    emu.step_back();
                }
                ui.same_line();
                let (icon, tip) = if running { (Icon::Pause, "Pause the clock (Space)") } else { (Icon::Play, "Run the clock (Space)") };
                if icon_button(ui, "run", icon, BUTTON, !halted, tip) {
                    emu.toggle_running();
                }
                ui.same_line();
                if icon_button(ui, "next", Icon::StepForward, BUTTON, !halted, "Step one clock edge forward (Right)") {
                    emu.step();
                }
            }
        });
    f.state.visible.computer = open;
}
