//! Instruction set mnemonics. The actual behaviour of each instruction lives
//! in the microcode ROM (see `sequencer.rs` / `microcode.rs`); this table is
//! only used to name opcodes, for the UI and the microcode generator.

use std::fmt;

use bit_vec::BitVec;

use crate::bitvecutils::bitvec_to_usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpCode {
    NOP = 0x0, // No operation
    LDA = 0x1, // Load A from memory
    ADD = 0x2, // A = A + memory
    SUB = 0x3, // A = A - memory
    MUL = 0x4, // Multiply (not implemented in microcode)
    OUT = 0x5, // Output A
    HLT = 0xF, // Halt
}

impl OpCode {
    pub const ALL: [OpCode; 7] = [OpCode::NOP, OpCode::LDA, OpCode::ADD, OpCode::SUB, OpCode::MUL, OpCode::OUT, OpCode::HLT];

    pub fn value(self) -> usize {
        self as usize
    }

    pub fn from_value(value: usize) -> Option<OpCode> {
        Self::ALL.into_iter().find(|op| op.value() == value)
    }
}

impl fmt::Display for OpCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            OpCode::NOP => "NOP",
            OpCode::LDA => "LDA",
            OpCode::ADD => "ADD",
            OpCode::SUB => "SUB",
            OpCode::MUL => "MUL",
            OpCode::OUT => "OUT",
            OpCode::HLT => "HLT",
        };
        write!(f, "{}", s)
    }
}

pub struct Decoder;

impl Decoder {
    pub fn new() -> Self {
        Self
    }

    /// Find the opcode matching the given instruction bits, if any.
    pub fn lookup(&self, instruction: &BitVec) -> Option<OpCode> {
        OpCode::from_value(bitvec_to_usize(instruction))
    }
}
