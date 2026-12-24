use std::{env, fs};

use config::{CONTROL_WORD_SIZE, MICROCODE_SIZE};
use components::memory::Memory;

use emulator::Emulator;

mod assembler;
mod components;
mod bitvecutils;
mod config;
mod control;
mod clock;
mod link;
mod computer;
mod emulator;
mod gui;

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

    gui::run(Emulator::new(ramdump, microcode));
}
