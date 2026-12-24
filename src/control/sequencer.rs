use std::{cell::RefCell, rc::Rc};

use crate::{
    bitvecutils::bitvec_to_usize,
    config::{MICROCODE_STEP_BITS, STEPS_PER_INSTRUCTION},
    control::{
        control::{decode_control_word, ControlLine},
        decoder::Decoder,
    },
    components::{ir::InstructionRegister, memory::Memory},
};

use crate::components::counter::Counter;

/// Number of fetch micro-steps at the start of every instruction (T0-T1).
/// Only used to label steps in the UI: the microcode ROM is what actually runs.
pub const FETCH_STEPS: usize = 2;

/// Microcode ROM addressing.
///
/// The ROM is a plain `Memory` whose address lines are wired to the opcode in
/// the IR and to the step counter (a [`Counter`]): `address = opcode << 3 | step`.
/// Each word is a control word, one bit per control line.
///
/// As on Ben Eater's breadboard, the step counter cannot know how long an
/// instruction is: it always counts T0-T4 and is cleared when it reaches 5.
/// Steps an instruction does not need hold an all-zero word and do nothing.
pub struct Sequencer {
    microcode: Rc<Memory>,
    ir: Rc<RefCell<InstructionRegister>>,
    step_counter: Rc<RefCell<Counter>>,
    decoder: Decoder,
}

impl Sequencer {
    pub fn new(microcode: Rc<Memory>, ir: Rc<RefCell<InstructionRegister>>, step_counter: Rc<RefCell<Counter>>) -> Self {
        Self { microcode, ir, step_counter, decoder: Decoder::new() }
    }

    /// Opcode currently in the IR, i.e. the ROM row being executed.
    pub fn opcode(&self) -> usize {
        bitvec_to_usize(&self.ir.borrow().opcode())
    }

    fn rom_address(&self, step: usize) -> usize {
        self.opcode() << MICROCODE_STEP_BITS | step
    }

    pub fn current_step(&self) -> usize {
        self.step_counter.borrow().value()
    }

    /// The T0-T4 control words for the opcode in the IR, fetch included
    /// (empty steps give an empty list).
    pub fn instruction_steps(&self) -> Vec<Vec<ControlLine>> {
        (0..STEPS_PER_INSTRUCTION)
            .map(|step| decode_control_word(&self.microcode[self.rom_address(step)]))
            .collect()
    }

    pub fn decoder(&self) -> &Decoder {
        &self.decoder
    }

    pub fn get_current_step_controls(&self) -> Vec<ControlLine> {
        decode_control_word(&self.microcode.read(self.rom_address(self.current_step())))
    }

    /// Falling clock edge: count, and clear back to T0 on reaching 5 (the
    /// step decoder's T5 output is wired to the counter's clear input).
    pub fn increment_step(&mut self) {
        let mut counter = self.step_counter.borrow_mut();
        counter.clock(None, true);
        if counter.value() == STEPS_PER_INSTRUCTION {
            counter.clear();
        }
    }
}
