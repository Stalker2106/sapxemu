//! Reusable drawing helpers for the emulator UI: styled blocks, LED rows,
//! control-line badges, bus connectors and a few small composite widgets.

use bit_vec::BitVec;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
    Frame,
};

use crate::{bitvecutils::BinaryDisplay, control::control::ControlLine};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

/// A component latching a value from the bus (xI lines, J).
pub const C_LOAD: Color = Color::LightGreen;
/// A component driving the bus (xO lines).
pub const C_DRIVE: Color = Color::Yellow;
/// Any other control (CE, SU, HLT, CLK, ...).
pub const C_MISC: Color = Color::LightCyan;
/// Idle borders, wires and labels.
pub const C_IDLE: Color = Color::DarkGray;
/// Lit LED.
pub const C_LED_ON: Color = Color::LightRed;
/// Instruction fetch phase.
pub const C_FETCH: Color = Color::LightBlue;
/// Instruction execute phase.
pub const C_EXEC: Color = Color::LightMagenta;
/// Hex values.
pub const C_HEX: Color = Color::Cyan;

/// Colour-blind-safe palette (Okabe–Ito, as xterm-256 colours readable on a
/// dark background), ordered so neighbouring entries contrast in lightness
/// as well as hue.
const LINE_PALETTE: [Color; 7] = [
    Color::Indexed(214), // orange
    Color::Indexed(74),  // sky blue
    Color::Indexed(166), // vermillion
    Color::Indexed(36),  // bluish green
    Color::Indexed(175), // reddish purple
    Color::Indexed(227), // yellow
    Color::Indexed(32),  // blue
];

/// Each microcode control line gets its own colour, cycling through
/// [`LINE_PALETTE`] by bit position so adjacent bits never share one.
pub fn line_color(line: &ControlLine) -> Color {
    line.bit().map_or(C_IDLE, |b| LINE_PALETTE[b % LINE_PALETTE.len()])
}

/// What a component (or a control line) is currently doing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Load,
    Drive,
    Misc,
}

impl Activity {
    pub fn color(self) -> Color {
        match self {
            Activity::Idle => C_IDLE,
            Activity::Load => C_LOAD,
            Activity::Drive => C_DRIVE,
            Activity::Misc => C_MISC,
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

/// Short name of the component a control line belongs to.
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

/// Control lines in display order, grouped by the component they drive.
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

// ---------------------------------------------------------------------------
// Primitive helpers
// ---------------------------------------------------------------------------

/// Rounded block whose border lights up with the component's activity, with
/// a small status tag in the top-right corner while active.
/// The activity tag (LOAD/OUT/ACTIVE) is left out when the block, `width`
/// columns wide, has no room for it next to the title.
pub fn component_block(title: &str, activity: Activity, width: u16) -> Block<'static> {
    let color = activity.color();
    let border = if activity == Activity::Idle {
        Style::default().fg(C_IDLE)
    } else {
        Style::default().fg(color).add_modifier(Modifier::BOLD)
    };
    let title_style = if activity == Activity::Idle {
        Style::default().fg(Color::Gray).bold()
    } else {
        Style::default().fg(color).bold()
    };
    let mut block = Block::bordered()
        .border_type(if activity == Activity::Idle { BorderType::Rounded } else { BorderType::Thick })
        .border_style(border)
        .title(Line::from(Span::styled(format!(" {title} "), title_style)).left_aligned());
    let tag = match activity {
        Activity::Idle => None,
        Activity::Load => Some(" LOAD "),
        Activity::Drive => Some(" OUT "),
        Activity::Misc => Some(" ACTIVE "),
    };
    // Title and tag each carry their own padding, plus the two corners.
    let tag = tag.filter(|t| title.chars().count() + 2 + t.len() + 2 <= width as usize);
    if let Some(tag) = tag {
        block = block.title_top(
            Line::from(Span::styled(tag, Style::default().fg(Color::Black).bg(color).bold())).right_aligned(),
        );
    }
    block
}

/// Plain rounded panel used for the non-datapath parts of the screen.
pub fn panel(title: &str, accent: Color) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(C_IDLE))
        .title(Line::from(Span::styled(format!(" {title} "), Style::default().fg(accent).bold())))
}

/// One LED per bit, most significant first, grouped by nibble.
pub fn leds(bits: &BitVec, on: Color) -> Vec<Span<'static>> {
    let bin = bits.to_bin_string();
    let len = bin.len();
    let mut spans = Vec::with_capacity(len + len / 4);
    for (i, c) in bin.chars().enumerate() {
        if i > 0 && (len - i) % 4 == 0 {
            spans.push(Span::raw(" "));
        }
        spans.push(if c == '1' {
            Span::styled("●", Style::default().fg(on).bold())
        } else {
            Span::styled("○", Style::default().fg(C_IDLE))
        });
    }
    spans
}

/// `0x05 · 5 · 00000101` with each representation in its own color.
pub fn value_line(value: usize, bits: usize) -> Line<'static> {
    let hex_digits = bits.div_ceil(4);
    Line::from(vec![
        Span::styled(format!("0x{:0w$X}", value, w = hex_digits), Style::default().fg(C_HEX).bold()),
        Span::styled(" · ", Style::default().fg(C_IDLE)),
        Span::styled(format!("{value}"), Style::default().fg(Color::White).bold()),
        Span::styled(" · ", Style::default().fg(C_IDLE)),
        Span::styled(format!("{:0w$b}", value, w = bits), Style::default().fg(Color::Gray)),
    ])
}

/// Render `lines` centered both horizontally and vertically inside `area`.
pub fn render_centered(frame: &mut Frame, lines: Vec<Line<'static>>, area: Rect) {
    let height = (lines.len() as u16).min(area.height);
    let y = area.y + (area.height - height) / 2;
    frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center),
        Rect { x: area.x, y, width: area.width, height },
    );
}

/// A control line drawn as a small badge, filled when asserted.
pub fn badge(line: &ControlLine, active: bool) -> Span<'static> {
    let text = format!(" {line} ");
    if active {
        Span::styled(text, Style::default().fg(Color::Black).bg(line_kind(line).color()).bold())
    } else {
        Span::styled(text, Style::default().fg(Color::Gray).bg(Color::Indexed(236)))
    }
}

// ---------------------------------------------------------------------------
// Wiring
// ---------------------------------------------------------------------------

/// Which side of the component the control-line pins sit on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A control-line pin (` MI ─`) next to a component.
pub fn render_pin(frame: &mut Frame, line: &ControlLine, active: bool, side: Side, area: Rect) {
    let color = if active { line_kind(line).color() } else { C_IDLE };
    let wire = Span::styled(if active { "━" } else { "─" }, Style::default().fg(color));
    let label = if active {
        Span::styled(format!("{:^4}", line.to_string()), Style::default().fg(Color::Black).bg(color).bold())
    } else {
        Span::styled(format!("{:^4}", line.to_string()), Style::default().fg(Color::Gray))
    };
    let (spans, alignment) = match side {
        Side::Left => (vec![label, wire], Alignment::Right),
        Side::Right => (vec![wire, label], Alignment::Left),
    };
    frame.render_widget(Paragraph::new(Line::from(spans)).alignment(alignment), area);
}

/// Stack the pins of a component vertically, evenly spread over `area`.
pub fn render_pins(frame: &mut Frame, pins: &[(ControlLine, bool)], side: Side, area: Rect) {
    if pins.is_empty() || area.height == 0 {
        return;
    }
    let n = pins.len() as u16;
    // Keep pins off the component's border rows when there is room.
    let area = if area.height >= n + 2 {
        Rect { y: area.y + 1, height: area.height - 2, ..area }
    } else {
        area
    };
    let slot = area.height / n;
    for (i, (line, active)) in pins.iter().enumerate() {
        let y = area.y + slot * i as u16 + slot.saturating_sub(1) / 2;
        render_pin(frame, line, *active, side, Rect { x: area.x, y, width: area.width, height: 1 });
    }
}

/// Horizontal data path between a component and the bus. The arrow shows the
/// direction data flows: into the component on load, onto the bus on drive.
/// `bus_side` tells on which side of `area` the bus is.
pub fn render_bus_link(frame: &mut Frame, activity: Activity, bus_side: Side, area: Rect) {
    if area.width < 2 || area.height == 0 {
        return;
    }
    let w = area.width as usize;
    let towards_bus = activity == Activity::Drive;
    let text = match activity {
        Activity::Load | Activity::Drive => {
            let body = "━".repeat(w - 1);
            // Arrow points right when data flows right.
            let flows_right = (bus_side == Side::Right) == towards_bus;
            if flows_right { format!("{body}▶") } else { format!("◀{body}") }
        }
        _ => "─".repeat(w),
    };
    let style = Style::default().fg(activity.color()).bold();
    let y = area.y + area.height.saturating_sub(1) / 2;
    frame.render_widget(Paragraph::new(Span::styled(text, style)), Rect { x: area.x, y, width: area.width, height: 1 });
}

// ---------------------------------------------------------------------------
// Composite widgets
// ---------------------------------------------------------------------------

/// Draw a square wave of the recent clock phases (oldest first), two rows tall.
pub fn clock_wave(history: &[bool], width: usize) -> [Line<'static>; 2] {
    let samples: Vec<bool> = history.iter().rev().take(width / 2).rev().copied().collect();
    let mut top = String::new();
    let mut bottom = String::new();
    let mut prev = samples.first().copied().unwrap_or(false);
    for &v in &samples {
        if v != prev {
            top.push(if v { '┌' } else { '┐' });
            bottom.push(if v { '┘' } else { '└' });
        } else {
            top.push(if v { '─' } else { ' ' });
            bottom.push(if v { ' ' } else { '─' });
        }
        top.push(if v { '─' } else { ' ' });
        bottom.push(if v { ' ' } else { '─' });
        prev = v;
    }
    let style = Style::default().fg(C_MISC);
    [Line::styled(top, style), Line::styled(bottom, style)]
}

/// Classic three-row seven-segment rendering of a decimal number.
pub fn seven_segment(value: usize, digits: usize, color: Color) -> Vec<Line<'static>> {
    const SEG: [[&str; 3]; 10] = [
        [" ▁ ", "┃ ┃", "┃▁┃"],
        ["   ", "  ┃", "  ┃"],
        [" ▁ ", " ▁┃", "┃▁ "],
        [" ▁ ", " ▁┃", " ▁┃"],
        ["   ", "┃▁┃", "  ┃"],
        [" ▁ ", "┃▁ ", " ▁┃"],
        [" ▁ ", "┃▁ ", "┃▁┃"],
        [" ▁ ", "  ┃", "  ┃"],
        [" ▁ ", "┃▁┃", "┃▁┃"],
        [" ▁ ", "┃▁┃", " ▁┃"],
    ];
    let text = format!("{:>w$}", value, w = digits);
    (0..3)
        .map(|row| {
            let spans: Vec<Span> = text
                .chars()
                .map(|c| match c.to_digit(10) {
                    Some(d) => Span::styled(format!("{} ", SEG[d as usize][row]), Style::default().fg(color).bold()),
                    None => Span::styled("    ", Style::default()),
                })
                .collect();
            Line::from(spans)
        })
        .collect()
}
