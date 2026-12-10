//! APDS-9960 register map and bit masks.

/// Fixed 7-bit I²C address of the APDS-9960.
pub const ADDRESS: u8 = 0x39;

/// Enable register: power, engines and interrupt enables.
pub const ENABLE: u8 = 0x80;
/// ADC integration time (`256 - cycles`, 2.78 ms per cycle).
pub const ATIME: u8 = 0x81;
/// Wait time between proximity/color cycles.
pub const WTIME: u8 = 0x83;
/// Proximity interrupt low threshold.
pub const PILT: u8 = 0x89;
/// Proximity interrupt high threshold.
pub const PIHT: u8 = 0x8B;
/// Interrupt persistence filters.
pub const PERS: u8 = 0x8C;
/// Configuration register 1 (bits 6 and 5 must be written as 1).
pub const CONFIG1: u8 = 0x8D;
/// Proximity pulse count and length.
pub const PPULSE: u8 = 0x8E;
/// Control register: LED drive, proximity gain, color gain.
pub const CONTROL: u8 = 0x8F;
/// Configuration register 2 (LED boost, bit 0 must be written as 1).
pub const CONFIG2: u8 = 0x90;
/// Device identification register.
pub const ID: u8 = 0x92;
/// Status register.
pub const STATUS: u8 = 0x93;
/// First color data register (clear, red, green, blue, 16 bits each, LE).
pub const CDATAL: u8 = 0x94;
/// Proximity data register.
pub const PDATA: u8 = 0x9C;
/// Configuration register 3.
pub const CONFIG3: u8 = 0x9F;
/// Gesture proximity entry threshold.
pub const GPENTH: u8 = 0xA0;
/// Gesture exit threshold.
pub const GEXTH: u8 = 0xA1;
/// Gesture configuration 1 (FIFO threshold, exit mask and persistence).
pub const GCONF1: u8 = 0xA2;
/// Gesture configuration 2 (gain, LED drive, wait time).
pub const GCONF2: u8 = 0xA3;
/// Gesture pulse count and length.
pub const GPULSE: u8 = 0xA6;
/// Gesture configuration 3 (photodiode selection).
pub const GCONF3: u8 = 0xAA;
/// Gesture configuration 4 (gesture mode, FIFO clear).
pub const GCONF4: u8 = 0xAB;
/// Number of datasets currently in the gesture FIFO.
pub const GFLVL: u8 = 0xAE;
/// Gesture status register.
pub const GSTATUS: u8 = 0xAF;
/// Special command: clear all non-gesture interrupts.
pub const AICLEAR: u8 = 0xE7;
/// First gesture FIFO register (up, down, left, right).
pub const GFIFO_U: u8 = 0xFC;

/// `ENABLE`: power on.
pub const EN_PON: u8 = 1 << 0;
/// `ENABLE`: color / ambient light engine.
pub const EN_AEN: u8 = 1 << 1;
/// `ENABLE`: proximity engine.
pub const EN_PEN: u8 = 1 << 2;
/// `ENABLE`: wait timer.
pub const EN_WEN: u8 = 1 << 3;
/// `ENABLE`: color interrupt.
pub const EN_AIEN: u8 = 1 << 4;
/// `ENABLE`: proximity interrupt.
pub const EN_PIEN: u8 = 1 << 5;
/// `ENABLE`: gesture engine.
pub const EN_GEN: u8 = 1 << 6;
/// `ENABLE` bits that are actually stored (bit 7 is reserved).
pub const ENABLE_VALID_MASK: u8 = 0x7F;

/// `GCONF4`: gesture mode.
pub const GCONF4_GMODE: u8 = 1 << 0;
/// `GCONF4`: clear the gesture FIFO (self-clearing).
pub const GCONF4_GFIFO_CLR: u8 = 1 << 2;
/// `GCONF4` bits that are stored (the FIFO clear bit is self-clearing).
pub const GCONF4_VALID_MASK: u8 = 0x03;
/// `GCONF3` bits that are stored.
pub const GCONF3_VALID_MASK: u8 = 0x03;

/// `GSTATUS`: gesture FIFO holds valid data.
pub const GSTATUS_GVALID: u8 = 1 << 0;
/// `GSTATUS`: gesture FIFO overflowed.
pub const GSTATUS_GFOV: u8 = 1 << 1;

/// `STATUS`: color data valid.
pub const STATUS_AVALID: u8 = 1 << 0;
/// `STATUS`: proximity data valid.
pub const STATUS_PVALID: u8 = 1 << 1;
/// `STATUS`: gesture interrupt.
pub const STATUS_GINT: u8 = 1 << 2;
/// `STATUS`: color interrupt.
pub const STATUS_AINT: u8 = 1 << 4;
/// `STATUS`: proximity interrupt.
pub const STATUS_PINT: u8 = 1 << 5;
/// `STATUS`: clear photodiode saturated.
pub const STATUS_CPSAT: u8 = 1 << 7;

/// `CONTROL` bits that are stored (bits 5..4 are reserved).
pub const CONTROL_VALID_MASK: u8 = 0xCF;

/// Identifier of a genuine APDS-9960.
pub const ID_APDS9960: u8 = 0xAB;
/// Identifier reported by some clones / board revisions.
pub const ID_APDS9960_ALT_9C: u8 = 0x9C;
/// Identifier reported by some clones / board revisions.
pub const ID_APDS9960_ALT_A8: u8 = 0xA8;

/// `true` if `id` is an identifier known to belong to an APDS-9960.
pub const fn is_known_id(id: u8) -> bool {
    matches!(id, ID_APDS9960 | ID_APDS9960_ALT_9C | ID_APDS9960_ALT_A8)
}

/// Maximum number of datasets (4 bytes each) in the gesture FIFO.
pub const GESTURE_FIFO_DATASETS: usize = 32;

/// Proximity pulse configuration used outside gesture mode (8 µs, 8 pulses).
pub const PPULSE_PROXIMITY: u8 = 0x87;
/// Proximity pulse configuration used in gesture mode (16 µs, 10 pulses).
pub const PPULSE_GESTURE: u8 = 0x89;
/// Gesture pulse configuration (32 µs, 10 pulses).
pub const GPULSE_DEFAULT: u8 = 0xC9;
/// Gesture proximity entry threshold used by default.
pub const GPENTH_DEFAULT: u8 = 40;
/// Gesture exit threshold used by default.
pub const GEXTH_DEFAULT: u8 = 30;
/// Gesture FIFO threshold = 4 datasets, exit after 1 gesture.
pub const GCONF1_DEFAULT: u8 = 0x40;
/// No wait between cycles (wait timer disabled anyway).
pub const WTIME_DEFAULT: u8 = 0xFF;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ids() {
        assert!(is_known_id(0xAB));
        assert!(is_known_id(0x9C));
        assert!(is_known_id(0xA8));
        assert!(!is_known_id(0x00));
        assert!(!is_known_id(0xFF));
    }

    #[test]
    fn enable_bits_do_not_overlap() {
        let all = [EN_PON, EN_AEN, EN_PEN, EN_WEN, EN_AIEN, EN_PIEN, EN_GEN];
        let mut acc = 0u8;
        for b in all {
            assert_eq!(acc & b, 0);
            acc |= b;
        }
        assert_eq!(acc, ENABLE_VALID_MASK);
    }
}
