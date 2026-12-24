//! "Schematic" window: modules as cards on both sides of an 8-lane W bus.
//!
//! Every bit of a module has its own wire to its lane of the bus, so you can
//! see which bits a module is connected to (the PC and MAR only use the low
//! four). A module that drives the bus has its
//! wires drawn in orange with the arrow pointing at the bus; a module that
//! loads from it in blue with the arrow pointing at the module. On an active
//! wire, a 1 is drawn bright and thick, a 0 faint and thin.

use bit_vec::BitVec;
use imgui::{Condition, DrawListMut, Ui};

use super::{
    card::{draw_card, hex_dec, Card, CARD_H},
    clock_view::TRIGGER_HZ,
    computer_panel::run_state,
    layout,
    theme::{format_hz, is_on, line_kind, line_owner, rgb, Activity, Rgba, BUS, DIM, GRAY, LOAD, MISC, WHITE},
    Frame, Win,
};
use crate::{
    bitvecutils::{bitvec_to_usize, get_bitvec_subset},
    computer::Computer,
    emulator::Emulator,
    config::{OPCODE_SIZE, WORD_SIZE},
    control::{control::{ControlLine, MICROCODE_LINES}, decoder::Decoder},
};

const ROWS: usize = 4;
const CARD_W: f32 = 196.0;
const CARD_GAP: f32 = 10.0;
const LANE_GAP: f32 = 14.0;
const BUS_PAD: f32 = 10.0;
const WIRE_GAP: f32 = 6.0;
const LABEL_H: f32 = 52.0;

const IDLE_WIRE: Rgba = [1.0, 1.0, 1.0, 0.10];
const LANE_ON: Rgba = [0.92, 0.96, 1.0, 1.0];
const LANE_OFF: Rgba = rgb(48, 78, 132);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

struct Module {
    name: &'static str,
    lines: &'static [ControlLine],
    value: BitVec,
    /// What the module puts on the bus when it drives it, if not its value
    /// (the IR only outputs its operand).
    output: Option<BitVec>,
    /// Second text line (decoded instruction, ALU operation...).
    note: String,
    tooltip: Option<String>,
}

/// What the module is doing with the bus this cycle.
fn activity(computer: &Computer, m: &Module) -> Option<Activity> {
    let on = |kind| m.lines.iter().any(|l| line_kind(l) == kind && is_on(computer, l));
    if on(Activity::Drive) {
        Some(Activity::Drive)
    } else if on(Activity::Load) {
        Some(Activity::Load)
    } else {
        None
    }
}

fn with_alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// Geometry shared by the drawing passes.
struct Geometry {
    origin: [f32; 2],
    bus_x0: f32,
    left_x: f32,
    right_x: f32,
    /// Top of the first row of modules.
    top: f32,
    /// Top of the bus labels (name, transfer, lane numbers).
    labels: f32,
}

impl Geometry {
    fn new(origin: [f32; 2], width: f32) -> Self {
        let bus_w = LANE_GAP * (WORD_SIZE - 1) as f32 + BUS_PAD * 2.0;
        let bus_x0 = origin[0] + (width - bus_w) / 2.0;
        let ribbon = ((width - bus_w) / 2.0 - CARD_W).max(36.0);
        // The clock card sits above the left column, beside the bus labels.
        let top = origin[1] + (CARD_H + CARD_GAP).max(LABEL_H);
        Self {
            origin,
            bus_x0,
            left_x: bus_x0 - ribbon - CARD_W,
            right_x: bus_x0 + bus_w + ribbon,
            top,
            labels: top - LABEL_H,
        }
    }

    fn bus_w(&self) -> f32 {
        LANE_GAP * (WORD_SIZE - 1) as f32 + BUS_PAD * 2.0
    }

    fn bus_bottom(&self) -> f32 {
        self.top + ROWS as f32 * CARD_H + (ROWS - 1) as f32 * CARD_GAP
    }

    /// Lanes read MSB to LSB from left to right, like a binary number.
    fn lane_x(&self, bit: usize) -> f32 {
        self.bus_x0 + BUS_PAD + LANE_GAP * (WORD_SIZE - 1 - bit) as f32
    }

    fn clock_min(&self) -> [f32; 2] {
        [self.left_x, self.origin[1]]
    }

    fn card_min(&self, side: Side, row: usize) -> [f32; 2] {
        let x = if side == Side::Left { self.left_x } else { self.right_x };
        [x, self.top + row as f32 * (CARD_H + CARD_GAP)]
    }

    fn height(&self) -> f32 {
        self.bus_bottom() - self.origin[1] + 8.0
    }
}

fn draw_bus(draw: &DrawListMut, ui: &Ui, g: &Geometry, computer: &Computer, bits: &BitVec) {
    let (x0, x1) = (g.bus_x0, g.bus_x0 + g.bus_w());
    draw.add_rect([x0, g.top - 6.0], [x1, g.bus_bottom() + 6.0], BUS).filled(true).rounding(4.0).build();
    for bit in 0..WORD_SIZE {
        let x = g.lane_x(bit);
        let on = bits.get(bit).unwrap_or(false);
        let label = bit.to_string();
        let lw = ui.calc_text_size(&label)[0];
        draw.add_text([x - lw / 2.0, g.labels + 34.0], GRAY, &label);
        draw.add_line([x, g.top - 6.0], [x, g.bus_bottom() + 6.0], if on { LANE_ON } else { LANE_OFF })
            .thickness(if on { 2.5 } else { 1.0 })
            .build();
    }
    // Name and value above the lanes, transfer on the line below.
    let owners = |kind: Activity| {
        let mut names: Vec<&str> =
            MICROCODE_LINES.iter().filter(|l| line_kind(l) == kind && is_on(computer, l)).map(line_owner).collect();
        names.dedup();
        names.join(", ")
    };
    let (from, to) = (owners(Activity::Drive), owners(Activity::Load));
    let v = bitvec_to_usize(bits);
    let centered = |text: &str, y: f32, color: Rgba| {
        let w = ui.calc_text_size(text)[0];
        draw.add_text([(x0 + x1 - w) / 2.0, y], color, text);
    };
    centered(&format!("W BUS  0x{v:02X} · {v}"), g.labels, WHITE);
    if !from.is_empty() || !to.is_empty() {
        let or_dash = |s: String| if s.is_empty() { "—".to_string() } else { s };
        centered(&format!("{} → {}", or_dash(from), or_dash(to)), g.labels + 17.0, GRAY);
    }
}

/// Wires from each bit of the module to its bus lane, plus a direction arrow.
fn draw_wires(draw: &DrawListMut, g: &Geometry, computer: &Computer, bus_bits: &BitVec, m: &Module, side: Side, row: usize) {
    let card = g.card_min(side, row);
    let act = activity(computer, m);
    let width = m.value.len();
    let edge_x = if side == Side::Left { card[0] + CARD_W } else { card[0] };
    let span = WIRE_GAP * (width - 1) as f32;
    let first_y = card[1] + (CARD_H - span) / 2.0;
    for i in 0..width {
        // Top wire is the module's most significant bit.
        let local = width - 1 - i;
        let bit = local;
        let y = first_y + WIRE_GAP * i as f32;
        let lane = g.lane_x(bit);
        let (color, thickness) = match act {
            Some(a) if bus_bits.get(bit).unwrap_or(false) => (a.color(), 2.0),
            Some(a) => (with_alpha(a.color(), 0.35), 1.0),
            None => (IDLE_WIRE, 1.0),
        };
        if act.is_some() {
            draw.add_line([edge_x, y], [lane, y], color).thickness(thickness).build();
            draw.add_circle([lane, y], 2.5, color).filled(true).build();
        } else {
            // Idle: a stub up to the edge of the bus only.
            let bus_edge = if side == Side::Left { g.bus_x0 } else { g.bus_x0 + g.bus_w() };
            draw.add_line([edge_x, y], [bus_edge, y], color).thickness(thickness).build();
        }
    }
    // Arrow at the end the data flows into.
    if let Some(a) = act {
        let size = 7.0;
        let towards_bus = a == Activity::Drive;
        let pointing_right = towards_bus == (side == Side::Left);
        let tip_x = match (side, towards_bus) {
            (Side::Left, true) => g.bus_x0 - 2.0,
            (Side::Left, false) => edge_x + 2.0,
            (Side::Right, true) => g.bus_x0 + g.bus_w() + 2.0,
            (Side::Right, false) => edge_x - 2.0,
        };
        let dir = if pointing_right { 1.0 } else { -1.0 };
        let top = first_y - 10.0;
        draw.add_triangle([tip_x, top], [tip_x - dir * size * 1.4, top - size], [tip_x - dir * size * 1.4, top + size], a.color())
            .filled(true)
            .build();
    }
}

fn draw_module_card(draw: &DrawListMut, ui: &Ui, g: &Geometry, computer: &Computer, m: &Module, side: Side, row: usize) {
    let badges = m
        .lines
        .iter()
        .map(|line| (line.to_string(), if is_on(computer, line) { line_kind(line).color() } else { DIM }))
        .collect();
    let card = Card {
        title: m.name,
        badges,
        value: &m.value,
        value_text: None,
        note: &m.note,
        note_color: WHITE,
        active: activity(computer, m).map(|a| a.color()),
    };
    draw_card(draw, ui, g.card_min(side, row), CARD_W, &card);
}

/// The clock module: its level as one bit, the frequency and the run state. It is not on the bus, so it has no wires.
fn draw_clock_card(draw: &DrawListMut, ui: &Ui, g: &Geometry, emu: &Emulator) {
    let high = emu.clock.is_high();
    let halted = emu.computer.halted;
    let level = BitVec::from_elem(1, high);
    let (state, state_color) = run_state(emu);
    // Frequency first so it never moves; the level only while it can be
    // followed (above TRIGGER_HZ it changes faster than the screen redraws).
    let frequency = emu.clock.frequency();
    let value_text = if emu.clock.is_running() && frequency >= TRIGGER_HZ {
        format_hz(frequency)
    } else {
        format!("{} · {}", format_hz(frequency), if high { "HIGH" } else { "LOW" })
    };
    let card = Card {
        title: "Clock",
        badges: vec![("HLT".into(), if halted { MISC } else { DIM })],
        value: &level,
        value_text: Some(value_text),
        note: state,
        note_color: state_color,
        active: high.then_some(LOAD),
    };
    draw_card(draw, ui, g.clock_min(), CARD_W, &card);
}

/// What the bus carries this cycle: whatever the driving modules put on it
/// (undriven bits read 0), or the last latched value when nothing drives it.
fn bus_value(computer: &Computer, modules: &[&Module]) -> BitVec {
    let drivers: Vec<_> = modules.iter().filter(|m| activity(computer, m) == Some(Activity::Drive)).collect();
    if drivers.is_empty() {
        return computer.bus.borrow().read();
    }
    let mut bits = BitVec::from_elem(WORD_SIZE, false);
    for m in drivers {
        let out = m.output.as_ref().unwrap_or(&m.value);
        for bit in 0..out.len() {
            if out[bit] {
                bits.set(bit, true);
            }
        }
    }
    bits
}

fn disassemble(decoder: &Decoder, word: &BitVec) -> String {
    let operand_bits = WORD_SIZE - OPCODE_SIZE;
    let opcode = get_bitvec_subset(word, operand_bits, OPCODE_SIZE);
    let operand = bitvec_to_usize(&get_bitvec_subset(word, 0, operand_bits));
    decoder.lookup(&opcode).map_or("data".into(), |op| format!("{op} {operand}"))
}

fn alu_result(computer: &Computer) -> (BitVec, &'static str) {
    let a = bitvec_to_usize(&computer.reg_a.borrow().data);
    let b = bitvec_to_usize(&computer.reg_b.borrow().data);
    let max = 1usize << WORD_SIZE;
    let (value, op) = if is_on(computer, &ControlLine::SU) { ((a + max - b) % max, "A − B") } else { ((a + b) % max, "A + B") };
    let mut bits = BitVec::from_elem(WORD_SIZE, false);
    for i in 0..WORD_SIZE {
        bits.set(i, value >> i & 1 == 1);
    }
    (bits, op)
}

/// A and B feed the ALU: short links between their cards.
fn draw_alu_links(draw: &DrawListMut, g: &Geometry, computer: &Computer) {
    let color = if is_on(computer, &ControlLine::EO) { MISC } else { DIM };
    let x = g.right_x + CARD_W / 2.0;
    for (from_row, to_row) in [(0usize, 1usize), (2, 1)] {
        let from = g.card_min(Side::Right, from_row);
        let to = g.card_min(Side::Right, to_row);
        let (y0, y1) = if from_row < to_row { (from[1] + CARD_H, to[1]) } else { (from[1], to[1] + CARD_H) };
        draw.add_line([x, y0], [x, y1], color).thickness(2.0).build();
        let dir = if y1 > y0 { 1.0 } else { -1.0 };
        draw.add_triangle([x, y1], [x - 4.0, y1 - dir * 5.0], [x + 4.0, y1 - dir * 5.0], color).filled(true).build();
    }
}

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.schematic;
    if !open {
        return;
    }
    let ui = f.ui;
    let emu = &*f.emu;
    let computer = &emu.computer;
    let mut inspect = false;
    use ControlLine::*;

    let decoder = Decoder::new();
    let mar = bitvec_to_usize(&computer.mar.borrow().read());
    let ram_word = computer.ram.memory[mar].clone();
    let ir = computer.ir.borrow();
    let (alu_bits, alu_op) = alu_result(computer);

    let left = [
        Module { name: "Program Counter", lines: &[CO, J, CE], value: computer.pc.read(), output: None, note: String::new(), tooltip: None },
        Module { name: "Memory Address", lines: &[MI], value: computer.mar.borrow().read(), output: None, note: String::new(), tooltip: None },
        Module {
            name: "RAM",
            lines: &[RI, RO],
            value: ram_word.clone(),
            output: None,
            note: format!("[{mar:X}] {}", disassemble(&decoder, &ram_word)),
            tooltip: Some("Word at the address held by the MAR. Click to inspect the RAM.".into()),
        },
        Module {
            name: "Instruction",
            lines: &[II, IO],
            value: ir.read(),
            output: Some(ir.operand_output()),
            note: decoder.lookup(&ir.opcode()).map_or("???".into(), |op| op.to_string()),
            tooltip: Some("Holds the whole instruction. The opcode (high 4 bits) addresses the microcode ROM; IO puts only the operand (low 4 bits) on the bus.".into()),
        },
    ];
    let right = [
        Module { name: "A Register", lines: &[AI, AO], value: computer.reg_a.borrow().read(), output: None, note: String::new(), tooltip: None },
        Module { name: "ALU", lines: &[EO, SU], value: alu_bits, output: None, note: alu_op.into(), tooltip: Some("Combinational: always outputs A ± B; EO puts it on the bus.".into()) },
        Module { name: "B Register", lines: &[BI], value: computer.reg_b.borrow().read(), output: None, note: String::new(), tooltip: None },
        Module { name: "Output", lines: &[OI], value: computer.reg_out.read(), output: None, note: String::new(), tooltip: None },
    ];

    let (pos, size) = layout(ui, Win::Schematic);
    ui.window("Schematic")
        .position(pos, Condition::FirstUseEver)
        .size(size, Condition::FirstUseEver)
        .opened(&mut open)
        .build(|| {
            let origin = ui.cursor_screen_pos();
            let width = ui.content_region_avail()[0].max(2.0 * CARD_W + 220.0);
            let g = Geometry::new(origin, width);
            let all: Vec<&Module> = left.iter().chain(right.iter()).collect();
            let bus = bus_value(computer, &all);
            {
                let draw = ui.get_window_draw_list();
                draw_bus(&draw, ui, &g, computer, &bus);
                for (side, modules) in [(Side::Left, &left), (Side::Right, &right)] {
                    for (row, m) in modules.iter().enumerate() {
                        draw_wires(&draw, &g, computer, &bus, m, side, row);
                    }
                }
                draw_alu_links(&draw, &g, computer);
                draw_clock_card(&draw, ui, &g, emu);
                for (side, modules) in [(Side::Left, &left), (Side::Right, &right)] {
                    for (row, m) in modules.iter().enumerate() {
                        draw_module_card(&draw, ui, &g, computer, m, side, row);
                    }
                }
            }
            // Hover tooltips and click-to-inspect on the cards.
            ui.set_cursor_screen_pos(g.clock_min());
            ui.invisible_button("clock_card", [CARD_W, CARD_H]);
            if ui.is_item_hovered() {
                ui.tooltip_text(
                    "Clock · drives every module.\nRising edge: registers latch from the bus.\nFalling edge: the step counter advances and the next control word applies.\nHLT stops it.",
                );
            }
            for (side, modules) in [(Side::Left, &left), (Side::Right, &right)] {
                for (row, m) in modules.iter().enumerate() {
                    let min = g.card_min(side, row);
                    ui.set_cursor_screen_pos(min);
                    let _id = ui.push_id(m.name);
                    if ui.invisible_button("card", [CARD_W, CARD_H]) && m.name == "RAM" {
                        inspect = true;
                    }
                    if ui.is_item_hovered() {
                        let mut text = format!("{} · {}", m.name, hex_dec(&m.value));
                        if let Some(tip) = &m.tooltip {
                            text = format!("{text}\n{tip}");
                        }
                        ui.tooltip_text(text);
                    }
                }
            }
            ui.set_cursor_screen_pos(origin);
            ui.dummy([width, g.height()]);
        });
    if inspect {
        f.state.visible.ram = true;
        f.state.focus_ram = true;
    }
    f.state.visible.schematic = open;
}
