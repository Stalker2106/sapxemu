//! "Programmer" window, after MiniXBVM's: an assembly editor with example
//! programs, the generated machine code, the compiler output, and buttons to
//! compile and to load the result into RAM.

use imgui::{Condition, TableColumnFlags, TableColumnSetup, TableFlags};

use super::{
    layout,
    theme::{BLUISH_GREEN, DIM, GRAY, Rgba, VERMILLION, WHITE},
    Frame, Win,
};
use crate::{
    assembler::{assemble, disassemble, Errors, Program, EXAMPLE_ADD, EXAMPLE_SUB},
    config::{OPCODE_SIZE, WORD_SIZE},
};

/// Lines shown in the compilation output.
const LOG_LINES: f32 = 5.0;

pub struct Programmer {
    pub source: String,
    /// Last compilation and the source it was made from.
    result: Option<(String, Result<Program, Errors>)>,
    log: Vec<(String, Rgba)>,
}

impl Programmer {
    /// Start from the program in RAM, or from an example if there is none.
    pub fn new(program: &[u8]) -> Self {
        let source = disassemble(program);
        Self {
            source: if source.is_empty() { EXAMPLE_ADD.to_string() } else { source },
            result: None,
            log: vec![("Write a program, then Compile and Load to RAM.".to_string(), GRAY)],
        }
    }

    fn compile(&mut self) {
        let result = assemble(&self.source);
        self.log = match &result {
            Ok(program) => vec![(format!("Compiled with success! ({} words)", program.len()), BLUISH_GREEN)],
            Err(errors) => errors
                .iter()
                .map(|e| (e.clone(), VERMILLION))
                .chain([("Compilation aborted due to errors".to_string(), VERMILLION)])
                .collect(),
        };
        self.result = Some((self.source.clone(), result));
    }

    /// The compiled program, if the last compilation succeeded and the
    /// source has not changed since.
    fn loadable(&self) -> Option<&Program> {
        match &self.result {
            Some((source, Ok(program))) if *source == self.source => Some(program),
            _ => None,
        }
    }

    fn stale(&self) -> bool {
        matches!(&self.result, Some((source, _)) if *source != self.source)
    }
}

pub fn draw(f: &mut Frame) {
    let mut open = f.state.visible.programmer;
    if !open {
        return;
    }
    let ui = f.ui;
    let p = &mut f.state.programmer;
    let mut load = None;
    ui.window("Programmer")
        .position(layout(ui, Win::Programmer).0, Condition::FirstUseEver)
        .size(layout(ui, Win::Programmer).1, Condition::FirstUseEver)
        .menu_bar(true)
        .opened(&mut open)
        .build(|| {
            if let Some(_bar) = ui.begin_menu_bar() {
                if let Some(_menu) = ui.begin_menu("Example Programs") {
                    for (name, source) in [("Addition", EXAMPLE_ADD), ("Subtraction", EXAMPLE_SUB)] {
                        if ui.menu_item(name) {
                            p.source = source.to_string();
                        }
                    }
                }
            }

            // Room left under the editor for the output and the buttons.
            let style = ui.clone_style();
            let bottom = ui.text_line_height_with_spacing()
                + ui.text_line_height() * LOG_LINES
                + style.window_padding[1] * 2.0
                + style.item_spacing[1]
                + ui.frame_height_with_spacing();

            if let Some(_tabs) = ui.tab_bar("programmer_tabs") {
                if let Some(_tab) = ui.tab_item("Assembly") {
                    let [w, h] = ui.content_region_avail();
                    ui.input_text_multiline("##asm", &mut p.source, [w, (h - bottom).max(60.0)])
                        .allow_tab_input(true)
                        .build();
                }
                if let Some(_tab) = ui.tab_item("Generated") {
                    let [w, h] = ui.content_region_avail();
                    generated(ui, p, [w, (h - bottom).max(60.0)]);
                }
            }

            ui.text("Compilation output");
            if p.stale() {
                ui.same_line();
                ui.text_colored(GRAY, "(source changed since)");
            }
            ui.child_window("log").size([0.0, ui.text_line_height() * LOG_LINES + style.window_padding[1] * 2.0]).border(true).build(|| {
                for (line, color) in &p.log {
                    ui.text_colored(*color, line);
                }
            });

            if ui.button("Compile") {
                p.compile();
            }
            ui.same_line();
            let program = p.loadable().map(|program| program.iter().map(|w| w.value).collect::<Vec<u8>>());
            {
                let _disabled = ui.begin_disabled(program.is_none());
                if ui.button("Load to RAM") {
                    load = program;
                }
            }
            if ui.is_item_hovered_with_flags(imgui::ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
                ui.tooltip_text(if p.loadable().is_some() {
                    "Write the program into RAM from address 0 and reset the computer"
                } else {
                    "Compile the program first"
                });
            }
        });
    if let Some(bytes) = load {
        p.log.push((format!("Loaded {} words to RAM, computer reset.", bytes.len()), BLUISH_GREEN));
        f.emu.load_program(bytes);
    }
    f.state.visible.programmer = open;
}

/// Machine code of the last successful compilation: address, word in binary
/// (opcode | operand) and hexadecimal, and the source line it came from.
fn generated(ui: &imgui::Ui, p: &Programmer, size: [f32; 2]) {
    let program = match &p.result {
        Some((_, Ok(program))) => program,
        Some((_, Err(_))) => return ui.text_colored(VERMILLION, "Compilation failed, see the output below."),
        None => return ui.text_colored(GRAY, "Nothing compiled yet."),
    };
    let flags = TableFlags::BORDERS | TableFlags::ROW_BG | TableFlags::SCROLL_Y;
    let Some(_table) = ui.begin_table_with_sizing("generated", 4, flags, size, 0.0) else { return };
    ui.table_setup_scroll_freeze(0, 1);
    for name in ["Adr", "Word", "Hex"] {
        ui.table_setup_column_with(TableColumnSetup { flags: TableColumnFlags::WIDTH_FIXED, ..TableColumnSetup::new(name) });
    }
    ui.table_setup_column_with(TableColumnSetup { flags: TableColumnFlags::WIDTH_STRETCH, ..TableColumnSetup::new("Source") });
    ui.table_headers_row();
    let operand_bits = WORD_SIZE - OPCODE_SIZE;
    for (address, word) in program.iter().enumerate() {
        ui.table_next_row();
        ui.table_next_column();
        ui.text_colored(GRAY, format!("{address:04b}"));
        ui.table_next_column();
        let v = word.value as usize;
        ui.text(format!("{:04b} {:0operand_bits$b}", v >> operand_bits, v & ((1 << operand_bits) - 1)));
        ui.table_next_column();
        ui.text_colored(WHITE, format!("{v:02X}"));
        ui.table_next_column();
        ui.text_colored(DIM, format!("{:>3}", word.line));
        ui.same_line();
        ui.text(&word.source);
    }
}
