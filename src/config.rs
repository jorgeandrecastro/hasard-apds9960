//! Driver timing and safety options.

/// Timing and safety options of the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// Wait after setting the power-on bit, in ms (datasheet: 7.4 ms).
    pub wakeup_delay_ms: u32,
    /// Read back and compare every register write.
    pub verify_writes: bool,
    /// Check at [`init`](crate::Apds9960::init) that the `ID` register holds a
    /// known APDS-9960 identifier (detects a missing or wrong device).
    pub probe_on_init: bool,
    /// Minimum level every photodiode must reach for a gesture dataset to be
    /// taken into account.
    pub gesture_threshold: u8,
    /// Minimum variation, in percent, of the up/down or left/right ratio
    /// between the first and the last dataset to report a gesture.
    pub gesture_sensitivity: u8,
    /// Delay between two FIFO polls in
    /// [`wait_gesture`](crate::Apds9960::wait_gesture), in ms.
    pub gesture_poll_ms: u32,
}

impl Config {
    /// Datasheet-based defaults, with write verification and probing enabled.
    pub const DEFAULT: Self = Self {
        wakeup_delay_ms: 10,
        verify_writes: true,
        probe_on_init: true,
        gesture_threshold: 10,
        gesture_sensitivity: 20,
        gesture_poll_ms: 30,
    };

    /// Returns a copy with another wake-up wait.
    #[must_use]
    pub const fn with_wakeup_delay_ms(mut self, ms: u32) -> Self {
        self.wakeup_delay_ms = ms;
        self
    }

    /// Returns a copy with write verification switched on or off.
    #[must_use]
    pub const fn with_verify_writes(mut self, verify: bool) -> Self {
        self.verify_writes = verify;
        self
    }

    /// Returns a copy with the init-time probe switched on or off.
    #[must_use]
    pub const fn with_probe_on_init(mut self, probe: bool) -> Self {
        self.probe_on_init = probe;
        self
    }

    /// Returns a copy with another gesture dataset threshold.
    #[must_use]
    pub const fn with_gesture_threshold(mut self, threshold: u8) -> Self {
        self.gesture_threshold = threshold;
        self
    }

    /// Returns a copy with another gesture sensitivity (percent).
    #[must_use]
    pub const fn with_gesture_sensitivity(mut self, percent: u8) -> Self {
        self.gesture_sensitivity = percent;
        self
    }

    /// Returns a copy with another gesture polling period.
    #[must_use]
    pub const fn with_gesture_poll_ms(mut self, ms: u32) -> Self {
        self.gesture_poll_ms = ms;
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builders_change_one_field() {
        let c = Config::DEFAULT
            .with_wakeup_delay_ms(20)
            .with_verify_writes(false)
            .with_probe_on_init(false)
            .with_gesture_threshold(5)
            .with_gesture_sensitivity(30)
            .with_gesture_poll_ms(10);
        assert_eq!(c.wakeup_delay_ms, 20);
        assert!(!c.verify_writes);
        assert!(!c.probe_on_init);
        assert_eq!(c.gesture_threshold, 5);
        assert_eq!(c.gesture_sensitivity, 30);
        assert_eq!(c.gesture_poll_ms, 10);
        assert_eq!(Config::default(), Config::DEFAULT);
    }
}
