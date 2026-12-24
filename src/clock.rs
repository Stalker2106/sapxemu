use std::time::{Duration, Instant};

/// Selectable clock frequencies, in Hz.
pub const FREQUENCIES: &[f64] = &[0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0];

/// Software clock driven from the main loop. Each `tick` that is due toggles
/// the clock phase; it can be paused, single-stepped and sped up or down.
pub struct Clock {
    freq_index: usize,
    running: bool,
    high: bool,
    next_edge: Instant,
}

impl Clock {
    pub fn new(frequency: f64) -> Self {
        let freq_index = FREQUENCIES
            .iter()
            .position(|&f| f >= frequency)
            .unwrap_or(FREQUENCIES.len() - 1);
        Self { freq_index, running: true, high: false, next_edge: Instant::now() }
    }

    pub fn frequency(&self) -> f64 {
        FREQUENCIES[self.freq_index]
    }

    pub fn freq_index(&self) -> usize {
        self.freq_index
    }

    pub fn set_freq_index(&mut self, index: usize) {
        self.freq_index = index.min(FREQUENCIES.len() - 1);
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn is_high(&self) -> bool {
        self.high
    }

    fn half_period(&self) -> Duration {
        Duration::from_secs_f64(0.5 / self.frequency())
    }

    pub fn toggle_running(&mut self) {
        self.running = !self.running;
        self.next_edge = Instant::now();
    }

    pub fn pause(&mut self) {
        self.running = false;
    }

    pub fn faster(&mut self) {
        self.freq_index = (self.freq_index + 1).min(FREQUENCIES.len() - 1);
    }

    pub fn slower(&mut self) {
        self.freq_index = self.freq_index.saturating_sub(1);
    }

    /// Force the clock phase (used when rewinding).
    pub fn set_high(&mut self, high: bool) {
        self.high = high;
    }

    /// Toggle the phase immediately and return the new phase.
    pub fn step(&mut self) -> bool {
        self.high = !self.high;
        self.next_edge = Instant::now() + self.half_period();
        self.high
    }

    /// If running and an edge is due, toggle the phase and return it. Call
    /// it in a loop: at high frequencies several edges fall due per frame.
    pub fn tick(&mut self) -> Option<bool> {
        let now = Instant::now();
        if !self.running || now < self.next_edge {
            return None;
        }
        self.high = !self.high;
        self.next_edge += self.half_period();
        // After a stall (window dragged, machine asleep) don't try to catch up.
        if now.duration_since(self.next_edge) > Duration::from_millis(250) {
            self.next_edge = now + self.half_period();
        }
        Some(self.high)
    }
}

/// A module clocked by the rising edge of the system clock.
///
/// On the breadboard every chip sees the edge at the same instant: drivers
/// have had their value on the bus all through the low half of the clock and
/// latches take it on the edge. The emulator reproduces that with two
/// passes over all modules, so the order they are visited in does not matter:
/// first every module drives the bus, then every module latches.
pub trait ClockDriven {
    /// Put this module's value on the bus if its output line is raised.
    fn drive_bus(&mut self) {}
    /// Rising edge: take the bus value (or count) if its input line is raised.
    fn latch(&mut self) {}
}
