use std::{cell::RefCell, collections::HashMap, ops::Deref, rc::Rc};

use bit_vec::BitVec;

use crate::{bitvecutils::bitvec_to_usize, components::{bus::Bus, register::RORegister}, clock::ClockDriven, config::{RAM_SIZE, WORD_SIZE}, control::control::ControlLine, link::Link};

/// A plain addressable memory: `len` words of `word_size` bits each.
/// Used both for the RAM and for the microcode ROM.
#[derive(Clone)]
pub struct Memory {
    words: Vec<BitVec>,
    word_size: usize,
}

impl Memory {
    pub fn new(len: usize, word_size: usize) -> Self {
        Self { words: vec![BitVec::from_elem(word_size, false); len], word_size }
    }

    /// Load an image where each word is stored as `word_size / 8` bytes,
    /// big-endian. Missing words are zero, extra bytes are ignored.
    pub fn from_bytes(bytes: &[u8], len: usize, word_size: usize) -> Self {
        let mut memory = Self::new(len, word_size);
        let word_bytes = word_size.div_ceil(8);
        for (addr, chunk) in bytes.chunks(word_bytes).take(len).enumerate() {
            let value = chunk.iter().fold(0u64, |acc, &b| acc << 8 | b as u64);
            memory.write_value(addr, value);
        }
        memory
    }

    /// Serialize back to the format read by `from_bytes`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let word_bytes = self.word_size.div_ceil(8);
        self.words
            .iter()
            .flat_map(|w| (bitvec_to_usize(w) as u64).to_be_bytes()[8 - word_bytes..].to_vec())
            .collect()
    }

    pub fn read(&self, addr: usize) -> BitVec {
        self.words[addr].clone()
    }

    pub fn write(&mut self, addr: usize, value: &BitVec) {
        self.words[addr] = value.clone();
    }

    /// Write a word given as an integer (bit 0 = least significant bit).
    pub fn write_value(&mut self, addr: usize, value: u64) {
        let word = &mut self.words[addr];
        for bit in 0..self.word_size {
            word.set(bit, value >> bit & 1 == 1);
        }
    }
}

/// Read-only access to the words as a slice (`memory[addr]`, `iter()`, `len()`).
impl Deref for Memory {
    type Target = [BitVec];

    fn deref(&self) -> &[BitVec] {
        &self.words
    }
}

// RAM: a memory addressed by the MAR and connected to the bus.
pub struct RAM {
    control_links: HashMap<ControlLine, Rc<RefCell<Link>>>,
    bus: Rc<RefCell<Bus>>,
    pub memory: Memory,
    pub mar: Rc<RefCell<RORegister>>,
}

impl RAM {
    pub fn new(control_links: HashMap<ControlLine, Rc<RefCell<Link>>>, bus: Rc<RefCell<Bus>>, mar: Rc<RefCell<RORegister>>, ramdump: &[u8]) -> Self {
        Self {
            control_links,
            bus,
            memory: Memory::from_bytes(ramdump, RAM_SIZE, WORD_SIZE),
            mar
        }
    }
}

impl ClockDriven for RAM {
    fn drive_bus(&mut self) {
        if self.control_links[&ControlLine::RO].borrow().get_state() {
            let index = bitvec_to_usize(&self.mar.borrow().read());
            self.bus.borrow_mut().write(&self.memory.read(index));
        }
    }

    fn latch(&mut self) {
        if self.control_links[&ControlLine::RI].borrow().get_state() {
            let index = bitvec_to_usize(&self.mar.borrow().read());
            let value = self.bus.borrow().read();
            self.memory.write(index, &value);
        }
    }
}
