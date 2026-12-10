//! Decoded `STATUS` register.

use crate::register::{
    STATUS_AINT, STATUS_AVALID, STATUS_CPSAT, STATUS_GINT, STATUS_PINT, STATUS_PVALID,
};

/// Decoded `STATUS` register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Status {
    /// A new color measurement is available.
    pub color_valid: bool,
    /// A new proximity measurement is available.
    pub proximity_valid: bool,
    /// Gesture interrupt flag.
    pub gesture_interrupt: bool,
    /// Color interrupt flag.
    pub light_interrupt: bool,
    /// Proximity interrupt flag.
    pub proximity_interrupt: bool,
    /// The clear photodiode saturated: color values are unreliable.
    pub clear_saturated: bool,
}

impl Status {
    /// Decodes a `STATUS` register value.
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            color_valid: byte & STATUS_AVALID != 0,
            proximity_valid: byte & STATUS_PVALID != 0,
            gesture_interrupt: byte & STATUS_GINT != 0,
            light_interrupt: byte & STATUS_AINT != 0,
            proximity_interrupt: byte & STATUS_PINT != 0,
            clear_saturated: byte & STATUS_CPSAT != 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_every_flag() {
        let s = Status::from_byte(0b1011_0111);
        assert!(s.color_valid);
        assert!(s.proximity_valid);
        assert!(s.gesture_interrupt);
        assert!(s.light_interrupt);
        assert!(s.proximity_interrupt);
        assert!(s.clear_saturated);
        assert_eq!(Status::from_byte(0), Status::default());
    }
}
