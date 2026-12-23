use std::{env, fs};

use config::{CONTROL_WORD_SIZE, MICROCODE_SIZE};
use components::memory::Memory;

use clock::Clock;
use computer::Computer;
use config::CLOCK_FREQUENCY;
use display::renderer::Renderer;
use events::keyboard::{handle_keyboard, Action};

mod components;
mod display;
mod bitvecutils;
mod config;
mod control;
mod clock;
mod link;
mod events;
mod computer;

/// Microcode EEPROM image compiled into the binary, used unless
/// `--microcode FILE` is given.
const DEFAULT_MICROCODE: &[u8] = include_bytes!("../rom/microcode.bin");

const USAGE: &str = "usage: sapxemu [--microcode ROM.bin] [PROGRAM.bin]\n       sapxemu --gen-microcode ROM.bin";

fn main() {
    let mut program: Option<String> = None;
    let mut microcode_path: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--microcode" => match args.next() {
                Some(path) => microcode_path = Some(path),
                None => return eprintln!("{USAGE}"),
            },
            "--gen-microcode" => {
                let Some(path) = args.next() else { return eprintln!("{USAGE}") };
                return match fs::write(&path, control::microcode::build_rom().to_bytes()) {
                    Ok(()) => println!("Wrote microcode image to {path}"),
                    Err(e) => eprintln!("Error writing '{path}': {e}"),
                };
            }
            "-h" | "--help" => return println!("{USAGE}"),
            _ => program = Some(arg),
        }
    }

    let microcode_bytes = match &microcode_path {
        Some(path) => match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => return eprintln!("Error reading microcode '{path}': {e}"),
        },
        None => DEFAULT_MICROCODE.to_vec(),
    };
    let rom_bytes = MICROCODE_SIZE * CONTROL_WORD_SIZE / 8;
    if microcode_bytes.len() != rom_bytes {
        return eprintln!("Invalid microcode image: must be {rom_bytes} bytes, got {}", microcode_bytes.len());
    }
    let microcode = Memory::from_bytes(&microcode_bytes, MICROCODE_SIZE, CONTROL_WORD_SIZE);

    let ramdump = match &program {
        Some(path) => match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => return eprintln!("Error reading file '{path}': {e}"),
        },
        None => Vec::new(),
    };

    let mut clock = Clock::new(CLOCK_FREQUENCY);
    let mut computer = Computer::new(ramdump.clone(), microcode.clone());
    let mut renderer = Renderer::new();
    // Number of clock edges applied since the last reset, used to step back.
    let mut edges: u64 = 0;
    renderer.draw(&clock, &computer);

    loop {
        let action = handle_keyboard(clock.time_to_next_edge()).unwrap_or(None);
        // `Some(phase)` when the clock produced an edge this iteration.
        let mut edge = None;
        match action {
            Some(Action::Quit) => break,
            Some(Action::ToggleClock) if !computer.halted => clock.toggle_running(),
            Some(Action::Step) if !computer.halted => {
                clock.pause();
                edge = Some(clock.step());
            }
            Some(Action::StepBack) => {
                clock.pause();
                if edges > 0 {
                    // The emulator is deterministic: rewind by replaying all
                    // edges but the last one from a fresh machine.
                    edges -= 1;
                    computer = Computer::new(ramdump.clone(), microcode.clone());
                    renderer.reset();
                    let mut high = false;
                    for _ in 0..edges {
                        high = !high;
                        computer.on_clock_edge(high);
                        renderer.record_edge(high);
                    }
                    clock.set_high(high);
                }
            }
            Some(Action::Tab(n)) => renderer.select_tab(n),
            Some(Action::NextTab) => renderer.next_tab(),
            Some(Action::Faster) => clock.faster(),
            Some(Action::Slower) => clock.slower(),
            Some(Action::Reset) => {
                computer = Computer::new(ramdump.clone(), microcode.clone());
                renderer.reset();
                clock.set_high(false);
                edges = 0;
            }
            _ => {}
        }
        if edge.is_none() {
            edge = clock.tick();
        }
        if let Some(high) = edge {
            computer.on_clock_edge(high);
            renderer.record_edge(high);
            edges += 1;
            if computer.halted {
                clock.pause();
            }
        }
        if edge.is_some() || action.is_some() {
            renderer.draw(&clock, &computer);
        }
    }
    renderer.stop();
}
