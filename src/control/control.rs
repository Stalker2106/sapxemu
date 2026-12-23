use std::fmt;

use bit_vec::BitVec;


#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ControlLine {
    /// Clock
    CLK,
    /// Halt the computer.
    HLT,
    /// Load address into MAR.
    MI,
    /// Load data into RAM.
    RI,
    /// Output data from RAM.
    RO,
    /// Load instruction into IR.
    II,
    /// Output instruction from IR.
    IO,
    /// Load data into Register A.
    AI,
    /// Output data from Register A.
    AO,
    /// Output ALU result.
    EO,
    /// Set ALU to subtract.
    SU,
    /// Load data into Register B.
    BI,
    /// Load data into Output Register.
    OI,
    /// Increment Program Counter.
    CE,
    /// Output Program Counter.
    CO,
    /// Load bus address into PC.
    J,
    /// Load data into Flags Register.
    FI,
}

impl fmt::Display for ControlLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ControlLine::CLK => "CLK",
            ControlLine::HLT => "HLT",
            ControlLine::MI => "MI",
            ControlLine::RI => "RI",
            ControlLine::RO => "RO",
            ControlLine::II => "II",
            ControlLine::IO => "IO",
            ControlLine::AI => "AI",
            ControlLine::AO => "AO",
            ControlLine::EO => "EO",
            ControlLine::SU => "SU",
            ControlLine::BI => "BI",
            ControlLine::OI => "OI",
            ControlLine::CE => "CE",
            ControlLine::CO => "CO",
            ControlLine::J => "J",
            ControlLine::FI => "FI",
        };
        write!(f, "{}", s)
    }
}

/// Control lines driven by the microcode, in control-word bit order:
/// bit 0 is `HLT`, bit 15 is `FI`. `CLK` is not part of the control word.
pub const MICROCODE_LINES: [ControlLine; 16] = [
    ControlLine::HLT,
    ControlLine::MI,
    ControlLine::RI,
    ControlLine::RO,
    ControlLine::IO,
    ControlLine::II,
    ControlLine::AI,
    ControlLine::AO,
    ControlLine::EO,
    ControlLine::SU,
    ControlLine::BI,
    ControlLine::OI,
    ControlLine::CE,
    ControlLine::CO,
    ControlLine::J,
    ControlLine::FI,
];

impl ControlLine {
    /// Bit index of this line in a microcode control word, if it has one.
    pub fn bit(&self) -> Option<usize> {
        MICROCODE_LINES.iter().position(|l| l == self)
    }
}

/// Control word (as stored in the microcode ROM) asserting `lines`.
pub fn encode_control_word(lines: &[ControlLine]) -> u64 {
    lines.iter().filter_map(|l| l.bit()).fold(0, |word, bit| word | 1 << bit)
}

/// Control lines asserted by a control word read from the microcode ROM.
pub fn decode_control_word(word: &BitVec) -> Vec<ControlLine> {
    MICROCODE_LINES
        .iter()
        .enumerate()
        .filter(|(bit, _)| word.get(*bit).unwrap_or(false))
        .map(|(_, line)| line.clone())
        .collect()
}
