use bit_vec::BitVec;

use crate::bitvecutils::{bitvec_to_usize, increment_bitset};

/// Synchronous binary counter with parallel load and asynchronous clear.
///
/// The SAP-1 uses two: the program counter (wired to the bus) and the
/// micro-step counter (clocked by the inverted clock, feeding the microcode
/// ROM).
#[derive(Clone)]
pub struct Counter {
    /// Outputs, least significant bit first.
    q: BitVec,
}

impl Counter {
    pub fn new(width: usize) -> Self {
        Self { q: BitVec::from_elem(width, false) }
    }

    pub fn width(&self) -> usize {
        self.q.len()
    }

    /// Current outputs.
    pub fn q(&self) -> &BitVec {
        &self.q
    }

    pub fn value(&self) -> usize {
        bitvec_to_usize(&self.q)
    }

    /// Clear input asserted: outputs go to 0 immediately, without a clock edge.
    pub fn clear(&mut self) {
        self.q = BitVec::from_elem(self.width(), false);
    }

    /// Rising clock edge. `load` is the data on the parallel inputs when
    /// load is asserted, which takes priority over counting; `enable` is the
    /// count enable. Counting wraps from the maximum value back to 0.
    pub fn clock(&mut self, load: Option<&BitVec>, enable: bool) {
        if let Some(data) = load {
            for i in 0..self.width() {
                self.q.set(i, data.get(i).unwrap_or(false));
            }
        } else if enable {
            increment_bitset(&mut self.q);
        }
    }
}
