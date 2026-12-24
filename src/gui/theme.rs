//! Colours and control-line helpers shared by the windows.

use crate::{computer::Computer, control::control::ControlLine};

pub type Rgba = [f32; 4];

pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

// Okabe–Ito colour-blind-safe palette.
pub const ORANGE: Rgba = rgb(230, 159, 0);
pub const SKY_BLUE: Rgba = rgb(86, 180, 233);
pub const VERMILLION: Rgba = rgb(213, 94, 0);
pub const BLUISH_GREEN: Rgba = rgb(0, 158, 115);
pub const REDDISH_PURPLE: Rgba = rgb(204, 121, 167);
pub const YELLOW: Rgba = rgb(240, 228, 66);
pub const BLUE: Rgba = rgb(0, 114, 178);

/// Ordered so neighbouring entries contrast in lightness as well as hue.
const LINE_PALETTE: [Rgba; 7] = [ORANGE, SKY_BLUE, VERMILLION, BLUISH_GREEN, REDDISH_PURPLE, YELLOW, BLUE];

/// A module latching from the bus.
pub const LOAD: Rgba = SKY_BLUE;
/// A module driving the bus.
pub const DRIVE: Rgba = ORANGE;
/// Any other control (CE, SU, HLT, CLK).
pub const MISC: Rgba = REDDISH_PURPLE;
/// Instruction fetch / execute phases.
pub const FETCH: Rgba = SKY_BLUE;
pub const EXEC: Rgba = ORANGE;

/// MiniXBVM colours.
/// Dark navy, so the sky-blue load wires and the lit lanes stand out on it.
pub const BUS: Rgba = rgb(22, 44, 88);
pub const PC_ROW: Rgba = rgb(255, 0, 0);
pub const EMPTY_ROW: Rgba = rgb(47, 79, 79);
pub const ROW_HIGHLIGHT: Rgba = [0.26, 0.59, 0.98, 0.35];

pub const WHITE: Rgba = rgb(255, 255, 255);
pub const GRAY: Rgba = rgb(160, 160, 160);
pub const DIM: Rgba = rgb(90, 90, 90);
pub const BLACK: Rgba = rgb(0, 0, 0);

/// Each microcode control line gets its own colour, cycling through the
/// palette by bit position so adjacent bits never share one.
pub fn line_color(line: &ControlLine) -> Rgba {
    line.bit().map_or(GRAY, |b| LINE_PALETTE[b % LINE_PALETTE.len()])
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Load,
    Drive,
    Misc,
}

impl Activity {
    pub fn color(self) -> Rgba {
        match self {
            Activity::Load => LOAD,
            Activity::Drive => DRIVE,
            Activity::Misc => MISC,
        }
    }
}

/// The kind of action a control line triggers when asserted.
pub fn line_kind(line: &ControlLine) -> Activity {
    use ControlLine::*;
    match line {
        MI | RI | II | AI | BI | OI | J | FI => Activity::Load,
        RO | IO | AO | EO | CO => Activity::Drive,
        CLK | HLT | SU | CE => Activity::Misc,
    }
}

/// Short name of the module a control line belongs to.
pub fn line_owner(line: &ControlLine) -> &'static str {
    use ControlLine::*;
    match line {
        MI => "MAR",
        RI | RO => "RAM",
        II | IO => "IR",
        AI | AO => "A",
        EO | SU => "ALU",
        BI => "B",
        OI => "OUT",
        CE | CO | J => "PC",
        FI => "FLAGS",
        CLK => "CLK",
        HLT => "CTRL",
    }
}

/// Control lines in display order, grouped by the module they drive.
pub const CONTROL_GROUPS: &[&[ControlLine]] = &[
    &[ControlLine::CLK, ControlLine::HLT],
    &[ControlLine::MI],
    &[ControlLine::RI, ControlLine::RO],
    &[ControlLine::II, ControlLine::IO],
    &[ControlLine::AI, ControlLine::AO],
    &[ControlLine::EO, ControlLine::SU],
    &[ControlLine::BI],
    &[ControlLine::OI],
    &[ControlLine::CE, ControlLine::CO, ControlLine::J],
    &[ControlLine::FI],
];

pub fn is_on(computer: &Computer, line: &ControlLine) -> bool {
    computer.control_links[line].borrow().get_state()
}

pub fn format_hz(f: f64) -> String {
    if f < 1.0 { format!("{f} Hz") } else { format!("{f:.0} Hz") }
}

/// Dear ImGui dark style, as MiniXBVM used it.
pub fn apply_style(style: &mut imgui::Style) {
    style.use_dark_colors();
    style.window_rounding = 0.0;
    style.frame_rounding = 0.0;
    style.window_title_align = [0.0, 0.5];
}
