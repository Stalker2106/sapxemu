//! Source of the microcode ROM image (`rom/microcode.bin`).
//!
//! The emulator never reads this table directly: it only executes the binary
//! image. Edit the table, then regenerate the image with
//!
//! ```text
//! cargo run -- --gen-microcode rom/microcode.bin
//! ```

use crate::{
    config::{CONTROL_WORD_SIZE, MICROCODE_SIZE, MICROCODE_STEPS, MICROCODE_STEP_BITS, OPCODE_SIZE},
    control::{
        control::{encode_control_word, ControlLine::{self, *}},
        decoder::OpCode,
    },
    components::memory::Memory,
};

/// Fetch cycle, shared by every opcode (T0-T2).
pub const FETCH: &[&[ControlLine]] = &[
    &[CO, MI], // PC -> MAR
    &[RO, II], // RAM[MAR] -> IR
    &[CE],     // PC++
];

/// Execute steps of each instruction (T3 onwards).
fn execute(opcode: OpCode) -> &'static [&'static [ControlLine]] {
    match opcode {
        OpCode::NOP => &[],
        OpCode::LDA => &[&[MI], &[RO, AI]],
        OpCode::ADD => &[&[MI], &[RO, BI], &[EO, AI]],
        OpCode::SUB => &[&[MI], &[RO, BI], &[EO, SU, AI]],
        OpCode::MUL => &[],
        OpCode::OUT => &[&[AO, OI]],
        OpCode::HLT => &[&[HLT]],
    }
}

/// Build the microcode ROM contents.
pub fn build_rom() -> Memory {
    let mut rom = Memory::new(MICROCODE_SIZE, CONTROL_WORD_SIZE);
    for opcode in 0..1 << OPCODE_SIZE {
        // Every opcode, even unused ones, must fetch: the step counter reads
        // the ROM with whatever opcode is in the IR.
        let exec = OpCode::from_value(opcode).map(execute).unwrap_or(&[]);
        let steps: Vec<&[ControlLine]> = FETCH.iter().chain(exec.iter()).copied().collect();
        assert!(steps.len() <= MICROCODE_STEPS, "opcode {opcode:#X} has more than {MICROCODE_STEPS} micro-steps");
        for (step, lines) in steps.iter().enumerate() {
            rom.write_value(opcode << MICROCODE_STEP_BITS | step, encode_control_word(lines));
        }
    }
    rom
}
