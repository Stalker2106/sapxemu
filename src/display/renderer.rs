use std::{collections::VecDeque, io::Stdout};

use crossterm::{execute, terminal::{disable_raw_mode, LeaveAlternateScreen}};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    prelude::CrosstermBackend,
    style::{Color, Modifier, Style, Stylize},
    symbols,
    text::{Line, Span},
    widgets::{Block, BorderType, Cell, LineGauge, Paragraph, Row, Table, TableState, Tabs},
    Frame, Terminal,
};

use bit_vec::BitVec;

use crate::{
    bitvecutils::{bitvec_to_usize, get_bitvec_subset, BinaryDisplay},
    computer::Computer,
    clock::Clock,
    config::{MICROCODE_STEP_BITS, OPCODE_SIZE, WORD_SIZE},
    control::{
        control::{ControlLine, MICROCODE_LINES},
        decoder::{Decoder, OpCode},
        sequencer::FETCH_STEPS,
    },
};

use super::widgets::*;

const MIN_WIDTH: u16 = 100;
const MIN_HEIGHT: u16 = 30;
const HISTORY: usize = 256;
/// Sidebar tabs, selected with F1, F2, ...
const TABS: [&str; 2] = ["RAM", "Microcode"];
const C_ROW_HIGHLIGHT: Color = Color::Indexed(58);
const T_BOX_WIDTH: u16 = 17;

/// UI-only state accumulated between frames.
struct UiState {
    clock_high: bool,
    clock_running: bool,
    frequency: f64,
    cycles: u64,
    clock_history: VecDeque<bool>,
    /// Selected sidebar tab (see `TABS`).
    tab: usize,
}

impl UiState {
    fn new() -> Self {
        Self { clock_high: false, clock_running: true, frequency: 1.0, cycles: 0, clock_history: VecDeque::new(), tab: 0 }
    }

    fn record(&mut self, clock_high: bool) {
        if clock_high {
            self.cycles += 1;
        }
        push_bounded(&mut self.clock_history, clock_high);
    }
}

fn format_hz(f: f64) -> String {
    if f < 1.0 { format!("{f} Hz") } else { format!("{f:.0} Hz") }
}

fn push_bounded<T>(queue: &mut VecDeque<T>, value: T) {
    if queue.len() == HISTORY {
        queue.pop_front();
    }
    queue.push_back(value);
}

// ---------------------------------------------------------------------------
// Helpers over the computer state
// ---------------------------------------------------------------------------

fn is_on(computer: &Computer, line: &ControlLine) -> bool {
    computer.control_links[line].borrow().get_state()
}

fn pins(computer: &Computer, lines: &[ControlLine]) -> Vec<(ControlLine, bool)> {
    lines.iter().map(|l| (l.clone(), is_on(computer, l))).collect()
}

/// Activity of a component given its load and drive lines (load wins).
fn activity(computer: &Computer, load: &[ControlLine], drive: &[ControlLine], misc: &[ControlLine]) -> Activity {
    if load.iter().any(|l| is_on(computer, l)) {
        Activity::Load
    } else if drive.iter().any(|l| is_on(computer, l)) {
        Activity::Drive
    } else if misc.iter().any(|l| is_on(computer, l)) {
        Activity::Misc
    } else {
        Activity::Idle
    }
}

fn mnemonic(decoder: &Decoder, opcode: &BitVec) -> Option<String> {
    decoder.lookup(opcode).map(|op| op.to_string())
}

/// Disassemble a RAM word: high nibble is the opcode, low nibble the operand.
fn disassemble(decoder: &Decoder, word: &BitVec) -> Option<(String, usize)> {
    let operand_bits = WORD_SIZE - OPCODE_SIZE;
    let opcode = get_bitvec_subset(word, operand_bits, OPCODE_SIZE);
    let operand = bitvec_to_usize(&get_bitvec_subset(word, 0, operand_bits));
    mnemonic(decoder, &opcode).map(|m| (m, operand))
}

// ---------------------------------------------------------------------------
// Datapath
// ---------------------------------------------------------------------------

/// One row of the datapath: `[pins][component][bus link]` on the left side of
/// the bus or `[bus link][component][pins]` on the right side.
struct Slot {
    pins: Rect,
    body: Rect,
    link: Rect,
}

fn split_slot(area: Rect, side: Side) -> Slot {
    match side {
        Side::Left => {
            let [pins, body, link] =
                Layout::horizontal([Constraint::Length(5), Constraint::Fill(1), Constraint::Length(6)]).areas(area);
            Slot { pins, body, link }
        }
        Side::Right => {
            let [link, body, pins] =
                Layout::horizontal([Constraint::Length(6), Constraint::Fill(1), Constraint::Length(5)]).areas(area);
            Slot { pins, body, link }
        }
    }
}

fn column_rows(area: Rect) -> [Rect; 9] {
    Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area)
}

/// Draw a register-like component: block, LEDs and value line.
fn render_register(frame: &mut Frame, area: Rect, title: &str, act: Activity, bits: &BitVec, led: Color, extra: Option<Line<'static>>) {
    let block = component_block(title, act, area.width);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let mut lines = vec![Line::from(leds(bits, led)), value_line(bitvec_to_usize(bits), bits.len())];
    if let Some(extra) = extra {
        lines.push(extra);
    }
    render_centered(frame, lines, inner);
}

fn render_clock(frame: &mut Frame, area: Rect, ui: &UiState) {
    let act = if ui.clock_high { Activity::Misc } else { Activity::Idle };
    let block = component_block("Clock", act, area.width);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let history: Vec<bool> = ui.clock_history.iter().copied().collect();
    let [top, bottom] = clock_wave(&history, inner.width.saturating_sub(2) as usize);
    let phase = if ui.clock_high {
        Span::styled("▲ HIGH", Style::default().fg(C_LOAD).bold())
    } else {
        Span::styled("▼ LOW ", Style::default().fg(Color::Gray))
    };
    let status = Line::from(vec![
        Span::styled(format_hz(ui.frequency), Style::default().fg(C_HEX)),
        Span::styled("  ·  ", Style::default().fg(C_IDLE)),
        if ui.clock_running {
            Span::styled("RUN", Style::default().fg(C_LOAD).bold())
        } else {
            Span::styled("PAUSE", Style::default().fg(C_DRIVE).bold())
        },
        Span::styled("  ·  ", Style::default().fg(C_IDLE)),
        phase,
    ]);
    render_centered(frame, vec![top, bottom, status], inner);
}

fn render_left(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState, decoder: &Decoder) {
    let rows = column_rows(area);
    use ControlLine::*;

    // Clock
    let clock = split_slot(rows[0], Side::Left);
    render_clock(frame, clock.body, ui);

    // Memory address register
    let mar = split_slot(rows[2], Side::Left);
    let mar_act = activity(computer, &[MI], &[], &[]);
    render_pins(frame, &pins(computer, &[MI]), Side::Left, mar.pins);
    render_register(frame, mar.body, "Mem. Address Reg.", mar_act, &computer.mar.borrow().data, Color::Yellow, None);
    render_bus_link(frame, mar_act, Side::Right, mar.link);

    // RAM: show the word currently addressed by the MAR
    let ram = split_slot(rows[4], Side::Left);
    let ram_act = activity(computer, &[RI], &[RO], &[]);
    let addr = bitvec_to_usize(&computer.mar.borrow().read());
    let word = &computer.ram.memory[addr];
    let asm = match disassemble(decoder, word) {
        Some((m, operand)) => Line::from(vec![
            Span::styled(format!("[0x{addr:X}] "), Style::default().fg(Color::Gray)),
            Span::styled(m, Style::default().fg(C_EXEC).bold()),
            Span::styled(format!(" {operand}"), Style::default().fg(Color::White)),
        ]),
        None => Line::styled(format!("[0x{addr:X}] data"), Style::default().fg(Color::Gray)),
    };
    render_pins(frame, &pins(computer, &[RI, RO]), Side::Left, ram.pins);
    render_register(frame, ram.body, "RAM", ram_act, word, C_LED_ON, Some(asm));
    render_bus_link(frame, ram_act, Side::Right, ram.link);

    // Instruction register
    let ir = split_slot(rows[6], Side::Left);
    let ir_act = activity(computer, &[II], &[IO], &[]);
    let ir_bits = computer.ir.borrow().read();
    let decoded = match mnemonic(decoder, &ir_bits) {
        Some(m) => Line::from(vec![
            Span::styled("decoded ", Style::default().fg(Color::Gray)),
            Span::styled(m, Style::default().fg(C_EXEC).bold()),
        ]),
        None => Line::styled("unknown opcode", Style::default().fg(Color::Red)),
    };
    render_pins(frame, &pins(computer, &[II, IO]), Side::Left, ir.pins);
    render_register(frame, ir.body, "Instruction Reg.", ir_act, &ir_bits, C_FETCH, Some(decoded));
    render_bus_link(frame, ir_act, Side::Right, ir.link);
}

fn render_right(frame: &mut Frame, area: Rect, computer: &Computer) {
    let rows = column_rows(area);
    use ControlLine::*;

    // Program counter
    let pc = split_slot(rows[0], Side::Right);
    let pc_act = activity(computer, &[J], &[CO], &[CE]);
    render_pins(frame, &pins(computer, &[CO, J, CE]), Side::Right, pc.pins);
    render_register(frame, pc.body, "Program Counter", pc_act, computer.pc.counter.q(), C_LOAD, None);
    render_bus_link(frame, pc_act, Side::Left, pc.link);

    // A register
    let a = split_slot(rows[2], Side::Right);
    let a_act = activity(computer, &[AI], &[AO], &[]);
    render_pins(frame, &pins(computer, &[AI, AO]), Side::Right, a.pins);
    render_register(frame, a.body, "A Register", a_act, &computer.reg_a.borrow().data, C_LED_ON, None);
    render_bus_link(frame, a_act, Side::Left, a.link);

    // ALU, fed by A and B
    let alu_on = is_on(computer, &EO);
    let arrow_style = Style::default().fg(if alu_on { C_MISC } else { C_IDLE }).bold();
    for (row, symbol) in [(rows[3], "▼ ▼"), (rows[5], "▲ ▲")] {
        let slot = split_slot(row, Side::Right);
        frame.render_widget(Paragraph::new(Span::styled(symbol, arrow_style)).centered(), slot.body);
    }
    let alu = split_slot(rows[4], Side::Right);
    let alu_act = activity(computer, &[], &[EO], &[SU]);
    render_pins(frame, &pins(computer, &[EO, SU]), Side::Right, alu.pins);
    render_alu(frame, alu.body, computer, alu_act);
    render_bus_link(frame, alu_act, Side::Left, alu.link);

    // B register
    let b = split_slot(rows[6], Side::Right);
    let b_act = activity(computer, &[BI], &[], &[]);
    render_pins(frame, &pins(computer, &[BI]), Side::Right, b.pins);
    render_register(frame, b.body, "B Register", b_act, &computer.reg_b.borrow().data, C_LED_ON, None);
    render_bus_link(frame, b_act, Side::Left, b.link);

    // Output register with a seven-segment display
    let out = split_slot(rows[8], Side::Right);
    let out_act = activity(computer, &[OI], &[], &[]);
    render_pins(frame, &pins(computer, &[OI]), Side::Right, out.pins);
    let block = component_block("Output", out_act, out.body.width);
    let inner = block.inner(out.body);
    frame.render_widget(block, out.body);
    let value = bitvec_to_usize(&computer.reg_out.data);
    let lines = if inner.height >= 3 {
        seven_segment(value, 3, C_LED_ON)
    } else {
        vec![value_line(value, WORD_SIZE)]
    };
    render_centered(frame, lines, inner);
    render_bus_link(frame, out_act, Side::Left, out.link);
}

fn render_alu(frame: &mut Frame, area: Rect, computer: &Computer, act: Activity) {
    let a = bitvec_to_usize(&computer.reg_a.borrow().data);
    let b = bitvec_to_usize(&computer.reg_b.borrow().data);
    let max = 1usize << WORD_SIZE;
    let subtract = is_on(computer, &ControlLine::SU);
    let (result, carry, op) = if subtract {
        ((a + max - b) % max, a >= b, "−")
    } else {
        ((a + b) % max, a + b >= max, "+")
    };
    let block = component_block("ALU", act, area.width);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let flag = |name: &'static str, set: bool| {
        Span::styled(
            format!(" {name} "),
            if set { Style::default().fg(Color::Black).bg(C_MISC).bold() } else { Style::default().fg(C_IDLE) },
        )
    };
    let mut result_bits = BitVec::from_elem(WORD_SIZE, false);
    for i in 0..WORD_SIZE {
        result_bits.set(i, result >> i & 1 == 1);
    }
    let lines = vec![
        Line::from(vec![
            Span::styled(format!("A {a}"), Style::default().fg(Color::White)),
            Span::styled(format!(" {op} "), Style::default().fg(C_MISC).bold()),
            Span::styled(format!("B {b}"), Style::default().fg(Color::White)),
            Span::styled(" = ", Style::default().fg(C_IDLE)),
            Span::styled(format!("{result}"), Style::default().fg(Color::White).bold()),
        ]),
        Line::from(leds(&result_bits, C_LED_ON)),
        Line::from(vec![flag("CF", carry), Span::raw(" "), flag("ZF", result == 0)]),
    ];
    render_centered(frame, lines, inner);
}

fn render_bus(frame: &mut Frame, area: Rect, computer: &Computer) {
    let data = computer.bus.borrow().read();
    let value = bitvec_to_usize(&data);
    let all: Vec<ControlLine> = CONTROL_GROUPS.iter().flat_map(|g| g.iter().cloned()).collect();
    let drivers: Vec<&str> = all.iter().filter(|l| line_kind(l) == Activity::Drive && is_on(computer, l)).map(line_owner).collect();
    let loaders: Vec<&str> = all.iter().filter(|l| line_kind(l) == Activity::Load && is_on(computer, l)).map(line_owner).collect();
    let driven = !drivers.is_empty();

    let block = Block::bordered()
        .border_type(if driven { BorderType::Thick } else { BorderType::Rounded })
        .border_style(Style::default().fg(if driven { C_DRIVE } else { C_IDLE }))
        .title(Line::from(Span::styled(" W BUS ", Style::default().fg(C_DRIVE).bold())).centered());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::styled(format!("0x{value:02X}"), Style::default().fg(C_HEX).bold()),
        Line::styled(format!("{value}"), Style::default().fg(Color::White).bold()),
        Line::styled(data.to_bin_string(), Style::default().fg(Color::Gray)),
        Line::raw(""),
    ];
    let bus_led = if driven { C_DRIVE } else { Color::Gray };
    for i in (0..data.len()).rev() {
        let bit = data.get(i).unwrap_or(false);
        lines.push(Line::from(vec![
            Span::styled(format!("b{i}  "), Style::default().fg(C_IDLE)),
            if bit { Span::styled("●", Style::default().fg(bus_led).bold()) } else { Span::styled("○", Style::default().fg(C_IDLE)) },
            Span::styled("  ", Style::default()),
            if bit {
                Span::styled("1", Style::default().fg(Color::White).bold())
            } else {
                Span::styled("0", Style::default().fg(C_IDLE))
            },
        ]));
    }
    lines.push(Line::raw(""));
    let route = |label: &'static str, who: &[&str], color: Color| {
        let text = if who.is_empty() { "—".to_string() } else { who.join(",") };
        Line::from(vec![
            Span::styled(label, Style::default().fg(Color::Gray)),
            Span::styled(text, Style::default().fg(if who.is_empty() { C_IDLE } else { color }).bold()),
        ])
    };
    lines.push(route("from ", &drivers, C_DRIVE));
    lines.push(route("to ", &loaders, C_LOAD));
    render_centered(frame, lines, inner);
}

fn render_datapath(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState, decoder: &Decoder) {
    let [left, bus, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(14), Constraint::Fill(1)]).areas(area);
    render_left(frame, left, computer, ui, decoder);
    render_bus(frame, bus, computer);
    render_right(frame, right, computer);
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

fn render_ram_table(frame: &mut Frame, area: Rect, computer: &Computer, decoder: &Decoder) {
    let mar = bitvec_to_usize(&computer.mar.borrow().read());
    let pc = bitvec_to_usize(&computer.pc.read());
    let header = Row::new(["", "ADR", "DATA", "HEX", "ASM"])
        .style(Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD | Modifier::UNDERLINED));
    let rows = computer.ram.memory.iter().enumerate().map(|(addr, word)| {
        let value = bitvec_to_usize(word);
        let marker = if addr == pc {
            Span::styled("P", Style::default().fg(C_LOAD).bold())
        } else {
            Span::raw(" ")
        };
        let asm = match disassemble(decoder, word) {
            Some((m, operand)) => Line::from(vec![
                Span::styled(m, Style::default().fg(C_EXEC)),
                Span::styled(format!(" {operand:X}"), Style::default().fg(Color::Gray)),
            ]),
            None => Line::styled("·", Style::default().fg(C_IDLE)),
        };
        let row = Row::new(vec![
            Cell::from(marker),
            Cell::from(Span::styled(format!("{addr:X}"), Style::default().fg(Color::Gray))),
            Cell::from(Span::styled(word.to_bin_string(), Style::default().fg(if value == 0 { C_IDLE } else { Color::White }))),
            Cell::from(Span::styled(format!("{value:02X}"), Style::default().fg(C_HEX))),
            Cell::from(asm),
        ]);
        if addr == mar {
            row.style(Style::default().bg(C_ROW_HIGHLIGHT))
        } else {
            row
        }
    });
    let table = Table::new(
        rows,
        [Constraint::Length(1), Constraint::Length(3), Constraint::Length(8), Constraint::Length(3), Constraint::Fill(1)],
    )
    .header(header)
    .column_spacing(1);
    frame.render_widget(table, area);
}

/// Microcode ROM, shown like the RAM: address, stored word, decoded lines.
fn render_microcode(frame: &mut Frame, area: Rect, computer: &Computer) {
    let sequencer = computer.sequencer.borrow();
    let current = sequencer.opcode() << MICROCODE_STEP_BITS | sequencer.current_step();
    // Data bits are shown MSB first; column `i` is bit `bits - 1 - i`.
    let lines_msb_first: Vec<&ControlLine> = MICROCODE_LINES.iter().rev().collect();
    let bits = lines_msb_first.len();
    let adr_width = (OPCODE_SIZE + 1 + MICROCODE_STEP_BITS) as u16;
    // Put a space between bit columns when there is room for it.
    let op_width = 3;
    let spaced = area.width >= adr_width + 1 + op_width + 1 + (bits * 2 - 1) as u16;
    let gap = if spaced { " " } else { "" };
    let data_width = if spaced { bits * 2 - 1 } else { bits } as u16;
    let with_gaps = |spans: Vec<Span<'static>>| -> Line<'static> {
        let mut out = Vec::with_capacity(spans.len() * 2);
        for (i, span) in spans.into_iter().enumerate() {
            if i > 0 && !gap.is_empty() {
                out.push(Span::raw(gap));
            }
            out.push(span);
        }
        Line::from(out)
    };

    // Header: each control line's name written vertically above its bit.
    let names: Vec<String> = lines_msb_first.iter().map(|l| l.to_string()).collect();
    let label_rows = names.iter().map(|n| n.len()).max().unwrap_or(1);
    let bit_labels: Vec<Line> = (0..label_rows)
        .map(|r| {
            with_gaps(
                names
                    .iter()
                    .enumerate()
                    .map(|(col, n)| {
                        let c = n.chars().nth(r).unwrap_or(' ').to_string();
                        Span::styled(c, Style::default().fg(line_color(lines_msb_first[col])).bold())
                    })
                    .collect(),
            )
        })
        .collect();
    let mut adr_label = vec![Line::raw(""); label_rows - 1];
    adr_label.push(Line::styled("ADR", Style::default().fg(Color::Gray).bold()));
    let mut op_label = vec![Line::raw(""); label_rows - 1];
    op_label.push(Line::styled("OP", Style::default().fg(Color::Gray).bold()));
    let header = Row::new(vec![Cell::from(adr_label), Cell::from(op_label), Cell::from(bit_labels)]).height(label_rows as u16);

    let rows = computer.microcode.iter().enumerate().map(|(addr, word)| {
        let data: Vec<Span> = lines_msb_first
            .iter()
            .enumerate()
            .map(|(col, line)| {
                if word.get(bits - 1 - col).unwrap_or(false) {
                    Span::styled("1", Style::default().fg(line_color(line)).bold())
                } else {
                    // Unset bits stay neutral grey: 1 vs 0 is told apart by
                    // brightness, not hue.
                    Span::styled("0", Style::default().fg(Color::Indexed(239)))
                }
            })
            .collect();
        Row::new(vec![
            // Address = opcode bits (from the IR) | step bits (step counter).
            Cell::from(Line::from(vec![
                Span::styled(format!("{:0w$b}", addr >> MICROCODE_STEP_BITS, w = OPCODE_SIZE), Style::default().fg(C_EXEC)),
                Span::raw(" "),
                Span::styled(format!("{:0w$b}", addr & ((1 << MICROCODE_STEP_BITS) - 1), w = MICROCODE_STEP_BITS), Style::default().fg(C_HEX)),
            ])),
            // Mnemonic of the opcode this address belongs to.
            Cell::from(match OpCode::from_value(addr >> MICROCODE_STEP_BITS) {
                Some(op) => Span::styled(op.to_string(), Style::default().fg(C_EXEC).bold()),
                None => Span::styled("---", Style::default().fg(C_IDLE)),
            }),
            Cell::from(with_gaps(data)),
        ])
    });
    let table = Table::new(rows, [Constraint::Length(adr_width), Constraint::Length(op_width), Constraint::Length(data_width)])
        .header(header)
        .column_spacing(1)
        .row_highlight_style(Style::default().bg(C_ROW_HIGHLIGHT));
    // Selecting the current address also scrolls it into view.
    let mut state = TableState::default().with_selected(Some(current));
    frame.render_stateful_widget(table, area, &mut state);
}

/// Sidebar with tabs drawn on its top border: F1 RAM, F2 microcode.
fn render_sidebar(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState, decoder: &Decoder) {
    let legend = match ui.tab {
        0 => Line::from(vec![
            Span::styled(" P ", Style::default().fg(C_LOAD).bold()),
            Span::styled("PC  ", Style::default().fg(Color::Gray)),
            Span::styled(" MAR ", Style::default().fg(Color::White).bg(C_ROW_HIGHLIGHT)),
            Span::raw(" "),
        ]),
        _ => Line::from(vec![
            Span::styled(" current address ", Style::default().fg(Color::White).bg(C_ROW_HIGHLIGHT)),
            Span::raw(" "),
        ]),
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(C_IDLE))
        .title_bottom(legend.right_aligned());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let titles = TABS.iter().enumerate().map(|(i, t)| {
        Line::from(vec![
            Span::styled(format!("F{} ", i + 1), Style::default().fg(C_IDLE)),
            Span::raw(*t),
        ])
    });
    let tabs = Tabs::new(titles)
        .select(ui.tab)
        .style(Style::default().fg(Color::Gray))
        .highlight_style(Style::default().fg(Color::Black).bg(C_LED_ON).bold())
        .divider(Span::styled("│", Style::default().fg(C_IDLE)))
        .padding(" ", " ");
    frame.render_widget(tabs, Rect { x: area.x + 1, y: area.y, width: area.width.saturating_sub(2), height: 1 });

    match ui.tab {
        0 => render_ram_table(frame, inner, computer, decoder),
        _ => render_microcode(frame, inner, computer),
    }
}

// ---------------------------------------------------------------------------
// Control panel
// ---------------------------------------------------------------------------

fn render_control_word(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState) {
    let mut spans = Vec::new();
    for (i, group) in CONTROL_GROUPS.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" │ ", Style::default().fg(C_IDLE)));
        }
        for (j, line) in group.iter().enumerate() {
            if j > 0 {
                spans.push(Span::raw(" "));
            }
            // The CLK line is not driven by the controller: mirror the clock instead.
            let on = if *line == ControlLine::CLK { ui.clock_high } else { is_on(computer, line) };
            spans.push(badge(line, on));
        }
    }
    let block = panel("Control Word", C_MISC);
    frame.render_widget(Paragraph::new(Line::from(spans)).centered().block(block), area);
}

fn render_sequencer(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState) {
    let sequencer = computer.sequencer.borrow();
    let decoder = sequencer.decoder();
    let step = sequencer.current_step();
    let fetching = step < FETCH_STEPS;
    // Micro-steps read from the EEPROM for the opcode in the IR. While
    // fetching, the IR still holds the previous instruction: only show T0-T2.
    let mut all_steps = sequencer.instruction_steps();
    if fetching {
        all_steps.truncate(FETCH_STEPS);
    }
    let total = all_steps.len();

    let block = panel("Controller · Sequencer", C_EXEC);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [info, steps] = Layout::horizontal([Constraint::Length(17), Constraint::Fill(1)]).spacing(1).areas(inner);

    // Info column
    let ir_bits = computer.ir.borrow().read();
    let instr = if fetching {
        Span::styled("fetching…", Style::default().fg(C_FETCH).italic())
    } else {
        match mnemonic(decoder, &ir_bits) {
            Some(m) => Span::styled(m, Style::default().fg(C_EXEC).bold()),
            None => Span::styled("???", Style::default().fg(Color::Red).bold()),
        }
    };
    let (phase_text, phase_color) = if fetching { ("FETCH", C_FETCH) } else { ("EXECUTE", C_EXEC) };
    let label = |s: &'static str| Span::styled(s, Style::default().fg(Color::Gray));
    let info_lines = vec![
        Line::from(vec![label("Instr  "), instr]),
        Line::from(vec![label("Phase  "), Span::styled(phase_text, Style::default().fg(Color::Black).bg(phase_color).bold())]),
        Line::from(vec![
            label("Tick   "),
            Span::styled(format!("{}", ui.cycles), Style::default().fg(Color::White).bold()),
        ]),
    ];
    let [text_area, gauge_area] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(info);
    frame.render_widget(Paragraph::new(info_lines), text_area);
    let ratio = if total == 0 { 0.0 } else { ((step + 1) as f64 / total as f64).min(1.0) };
    frame.render_widget(
        LineGauge::default()
            .ratio(ratio)
            .label(Span::styled(format!("T{step}/{} ", total.max(1) - 1), Style::default().fg(Color::Gray)))
            .line_set(symbols::line::THICK)
            .filled_style(Style::default().fg(phase_color))
            .unfilled_style(Style::default().fg(C_IDLE)),
        gauge_area,
    );

    // T-state boxes: only the steps that exist for the current instruction.
    let mut widths = vec![Constraint::Length(T_BOX_WIDTH); total];
    widths.push(Constraint::Fill(1));
    let cells = Layout::horizontal(widths).spacing(1).split(steps);
    for t in 0..total {
        let is_fetch = t < FETCH_STEPS;
        let controls: Option<&Vec<ControlLine>> = all_steps.get(t);
        let current = t == step;
        let color = if is_fetch { C_FETCH } else { C_EXEC };
        let (border_type, border_style) = if current {
            (BorderType::Thick, Style::default().fg(color).bold())
        } else if controls.is_some() {
            (BorderType::Rounded, Style::default().fg(Color::Gray))
        } else {
            (BorderType::Rounded, Style::default().fg(Color::Indexed(238)))
        };
        let title_style = if current {
            Style::default().fg(Color::Black).bg(color).bold()
        } else {
            Style::default().fg(color)
        };
        let block = Block::bordered()
            .border_type(border_type)
            .border_style(border_style)
            .title(Span::styled(format!(" T{t} "), title_style))
            .title_top(Line::from(Span::styled(if is_fetch { "F " } else { "E " }, Style::default().fg(C_IDLE))).right_aligned());
        let content = match controls {
            Some(lines) if lines.is_empty() => Line::styled("—", Style::default().fg(C_IDLE)),
            Some(lines) => {
                let mut spans = Vec::new();
                for (i, l) in lines.iter().enumerate() {
                    if i > 0 {
                        spans.push(Span::raw(" "));
                    }
                    spans.push(badge(l, current && is_on(computer, l)));
                }
                Line::from(spans)
            }
            None => Line::raw(""),
        };
        frame.render_widget(Paragraph::new(content).centered().block(block), cells[t]);
    }
}

// ---------------------------------------------------------------------------
// Header / footer
// ---------------------------------------------------------------------------

fn render_header(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState) {
    let halted = computer.halted;
    let (state, state_color) = if halted {
        (" ■ HALTED ", Color::Red)
    } else if ui.clock_running {
        (" ▶ RUNNING ", C_LOAD)
    } else {
        (" ⏸ PAUSED ", C_DRIVE)
    };
    let line = Line::from(vec![
        Span::styled(" ◆ SAP-1 EMULATOR ", Style::default().fg(Color::Black).bg(C_EXEC).bold()),
        Span::raw(" "),
        Span::styled(state, Style::default().fg(Color::Black).bg(state_color).bold()),
        Span::styled("  ", Style::default()),
        Span::styled(format!("tick {}", ui.cycles), Style::default().fg(Color::Gray)),
        Span::styled("  ·  ", Style::default().fg(C_IDLE)),
        Span::styled(format!("{WORD_SIZE}-bit word, {}-word RAM", computer.ram.memory.len()), Style::default().fg(Color::Gray)),
    ]);
    frame.render_widget(Paragraph::new(line).style(Style::default().bg(Color::Indexed(234))), area);
}

fn render_footer(frame: &mut Frame, area: Rect) {
    let key = |k: &'static str, desc: &'static str| {
        vec![
            Span::styled(format!(" {k} "), Style::default().fg(Color::Black).bg(Color::Gray).bold()),
            Span::styled(format!(" {desc}   "), Style::default().fg(Color::Gray)),
        ]
    };
    let mut spans = key("Space", "run / pause");
    spans.extend(key("←/→", "step back / forward"));
    spans.extend(key("↑/↓", "faster / slower"));
    spans.extend(key("F1/F2", "tabs"));
    spans.extend(key("r", "reset"));
    spans.extend(key("q", "quit"));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render(frame: &mut Frame, computer: &Computer, ui: &UiState) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = vec![
            Line::styled("Terminal too small", Style::default().fg(Color::Red).bold()),
            Line::styled(
                format!("need {MIN_WIDTH}×{MIN_HEIGHT}, have {}×{}", area.width, area.height),
                Style::default().fg(Color::Gray),
            ),
        ];
        render_centered(frame, msg, area);
        return;
    }

    let [header, body, control, sequencer, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(6),
        Constraint::Length(1),
    ])
    .areas(area);
    // Sidebar takes about two fifths of the width, within sensible bounds.
    let sidebar_width = (area.width * 2 / 5).clamp(36, 48);
    let [datapath, sidebar] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_width)]).spacing(1).areas(body);

    let sequencer_ref = computer.sequencer.borrow();
    let decoder = sequencer_ref.decoder();

    render_header(frame, header, computer, ui);
    render_datapath(frame, datapath, computer, ui, decoder);
    render_sidebar(frame, sidebar, computer, ui, decoder);
    render_control_word(frame, control, computer, ui);
    // Step counter box to the right of the controller panel.
    let [sequencer, step_counter] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(19)]).spacing(1).areas(sequencer);
    render_sequencer(frame, sequencer, computer, ui);
    render_step_counter(frame, step_counter, computer, ui);
    render_footer(frame, footer);
}

/// Step counter: clocked on the falling edge, not on the bus. Its outputs
/// are the low address bits of the microcode ROM, next to the IR's opcode.
fn render_step_counter(frame: &mut Frame, area: Rect, computer: &Computer, ui: &UiState) {
    let step = computer.sequencer.borrow().current_step();
    let (phase, color) = if step < FETCH_STEPS { ("fetch", C_FETCH) } else { ("execute", C_EXEC) };
    let label = Line::from(vec![
        Span::styled(format!("T{step}"), Style::default().fg(color).bold()),
        Span::styled(format!(" · {phase}"), Style::default().fg(Color::Gray)),
    ]);
    // It counts on the falling edge: highlight it during the low half.
    let act = if ui.clock_high { Activity::Idle } else { Activity::Misc };
    render_register(frame, area, "Step Counter", act, computer.step_counter.borrow().q(), color, Some(label));
}

pub struct Renderer {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    ui: UiState,
}

impl Renderer {
    pub fn new() -> Self {
        color_eyre::install().unwrap();
        Self { terminal: ratatui::init(), ui: UiState::new() }
    }

    /// Clear the run history; the selected tab is kept.
    pub fn reset(&mut self) {
        let tab = self.ui.tab;
        self.ui = UiState::new();
        self.ui.tab = tab;
    }

    pub fn select_tab(&mut self, tab: usize) {
        self.ui.tab = tab.min(TABS.len() - 1);
    }

    pub fn next_tab(&mut self) {
        self.ui.tab = (self.ui.tab + 1) % TABS.len();
    }

    /// Record a clock edge in the UI history (tick counter, waveform).
    pub fn record_edge(&mut self, high: bool) {
        self.ui.record(high);
    }

    pub fn draw(&mut self, clock: &Clock, computer: &Computer) {
        self.ui.clock_high = clock.is_high();
        self.ui.clock_running = clock.is_running();
        self.ui.frequency = clock.frequency();
        let ui = &self.ui;
        self.terminal.draw(|f| render(f, computer, ui)).unwrap();
    }

    pub fn stop(&mut self) {
        disable_raw_mode().unwrap();
        execute!(self.terminal.backend_mut(), LeaveAlternateScreen).unwrap();
        self.terminal.show_cursor().unwrap();
    }
}
