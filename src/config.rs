
pub const CLOCK_FREQUENCY: f64 = 1.0; /* Hz, initial value */

pub const WORD_SIZE: usize = 8; /* Bits */
pub const OPCODE_SIZE: usize = 4; /* Bits */
pub const RAM_SIZE: usize = 16; /* Bits */

/* Microcode ROM: addressed by opcode << MICROCODE_STEP_BITS | step */
pub const MICROCODE_STEP_BITS: usize = 3; /* Bits, i.e. up to 8 micro-steps per instruction */
pub const MICROCODE_STEPS: usize = 1 << MICROCODE_STEP_BITS;
/* Every instruction takes T0-T4: the step decoder's T5 output clears the step counter */
pub const STEPS_PER_INSTRUCTION: usize = 5;
pub const MICROCODE_SIZE: usize = (1 << OPCODE_SIZE) * MICROCODE_STEPS; /* Words */
pub const CONTROL_WORD_SIZE: usize = 16; /* Bits, stored as 2 big-endian bytes */
