use std::time::{Duration, Instant};

/// Selectable clock frequencies, in Hz.
const FREQUENCIES: &[f64] = &[0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];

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

    /// If running and an edge is due, toggle the phase and return it.
    pub fn tick(&mut self) -> Option<bool> {
        if self.running && Instant::now() >= self.next_edge {
            Some(self.step())
        } else {
            None
        }
    }

    /// How long the main loop may wait for input before the next edge is due.
    pub fn time_to_next_edge(&self) -> Duration {
        if self.running {
            self.next_edge.saturating_duration_since(Instant::now())
        } else {
            Duration::from_millis(250)
        }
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
