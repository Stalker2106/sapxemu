//! "Control Word" window: every control line as a badge, lit in its colour
//! when asserted, grouped by the module it drives.

use imgui::Condition;

use super::{
    theme::{is_on, line_color, line_kind, line_owner, Activity, BLACK, CONTROL_GROUPS, DIM},
    layout, Frame, Win,
};
use crate::control::control::ControlLine;

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.control_word;
    if !open {
        return;
    }
    let ui = f.ui;
    let computer = &f.emu.computer;
    let clock_high = f.emu.clock.is_high();
    ui.window("Control Word")
        .position(layout(ui, Win::ControlWord).0, Condition::FirstUseEver)
        .size(layout(ui, Win::ControlWord).1, Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            let pad = [6.0, 3.0];
            for (g, group) in CONTROL_GROUPS.iter().enumerate() {
                if g > 0 {
                    ui.same_line_with_spacing(0.0, 14.0);
                }
                for (i, line) in group.iter().enumerate() {
                    if i > 0 {
                        ui.same_line_with_spacing(0.0, 4.0);
                    }
                    // CLK is not driven by the controller: mirror the clock.
                    let on = if *line == ControlLine::CLK { clock_high } else { is_on(computer, line) };
                    let name = line.to_string();
                    let text = ui.calc_text_size(&name);
                    let size = [text[0] + pad[0] * 2.0, text[1] + pad[1] * 2.0];
                    let pos = ui.cursor_screen_pos();
                    {
                        let draw = ui.get_window_draw_list();
                        let max = [pos[0] + size[0], pos[1] + size[1]];
                        if on {
                            draw.add_rect(pos, max, line_color(line)).filled(true).build();
                        } else {
                            draw.add_rect(pos, max, DIM).build();
                        }
                        draw.add_text([pos[0] + pad[0], pos[1] + pad[1]], if on { BLACK } else { DIM }, &name);
                    }
                    ui.dummy(size);
                    if ui.is_item_hovered() {
                        let what = match line_kind(line) {
                            Activity::Load => "load from bus",
                            Activity::Drive => "drive bus",
                            _ => "control",
                        };
                        ui.tooltip_text(format!("{name}: {} {what}", line_owner(line)));
                    }
                }
            }
        });
    f.state.visible.control_word = open;
}
