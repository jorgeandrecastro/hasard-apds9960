//! Control, gesture and timing settings.

use crate::register::CONTROL_VALID_MASK;

/// Gain of the color / ambient light engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum AlsGain {
    /// ×1
    X1 = 0,
    /// ×4
    X4 = 1,
    /// ×16
    X16 = 2,
    /// ×64
    X64 = 3,
}

impl AlsGain {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => AlsGain::X1,
            1 => AlsGain::X4,
            2 => AlsGain::X16,
            _ => AlsGain::X64,
        }
    }
}

/// Gain of the proximity engine (also used for gestures).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ProxGain {
    /// ×1
    X1 = 0,
    /// ×2
    X2 = 1,
    /// ×4
    X4 = 2,
    /// ×8
    X8 = 3,
}

impl ProxGain {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => ProxGain::X1,
            1 => ProxGain::X2,
            2 => ProxGain::X4,
            _ => ProxGain::X8,
        }
    }
}

/// Drive current of the infrared LED.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum LedDrive {
    /// 100 mA
    Ma100 = 0,
    /// 50 mA
    Ma50 = 1,
    /// 25 mA
    Ma25 = 2,
    /// 12.5 mA
    Ma12_5 = 3,
}

impl LedDrive {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => LedDrive::Ma100,
            1 => LedDrive::Ma50,
            2 => LedDrive::Ma25,
            _ => LedDrive::Ma12_5,
        }
    }
}

/// Additional current multiplier applied to the LED drive during
/// proximity and gesture pulses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum LedBoost {
    /// 100 %
    Pct100 = 0,
    /// 150 %
    Pct150 = 1,
    /// 200 %
    Pct200 = 2,
    /// 300 %
    Pct300 = 3,
}

/// Wait time between gesture cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum GestureWait {
    /// 0 ms
    Ms0 = 0,
    /// 2.8 ms
    Ms2_8 = 1,
    /// 5.6 ms
    Ms5_6 = 2,
    /// 8.4 ms
    Ms8_4 = 3,
    /// 14.0 ms
    Ms14 = 4,
    /// 22.4 ms
    Ms22_4 = 5,
    /// 30.8 ms
    Ms30_8 = 6,
    /// 39.2 ms
    Ms39_2 = 7,
}

impl GestureWait {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b111 {
            0 => GestureWait::Ms0,
            1 => GestureWait::Ms2_8,
            2 => GestureWait::Ms5_6,
            3 => GestureWait::Ms8_4,
            4 => GestureWait::Ms14,
            5 => GestureWait::Ms22_4,
            6 => GestureWait::Ms30_8,
            _ => GestureWait::Ms39_2,
        }
    }
}

/// Decoded `CONTROL` register: LED drive, proximity gain, color gain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Settings {
    /// Infrared LED drive current.
    pub led_drive: LedDrive,
    /// Proximity gain.
    pub prox_gain: ProxGain,
    /// Color / ambient light gain.
    pub als_gain: AlsGain,
}

impl Settings {
    /// Power-on defaults: 100 mA, proximity ×1, color ×1.
    pub const DEFAULT: Self = Self {
        led_drive: LedDrive::Ma100,
        prox_gain: ProxGain::X1,
        als_gain: AlsGain::X1,
    };

    /// Decodes a `CONTROL` register value (reserved bits ignored).
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            led_drive: LedDrive::from_bits(byte >> 6),
            prox_gain: ProxGain::from_bits(byte >> 2),
            als_gain: AlsGain::from_bits(byte),
        }
    }

    /// Encodes the settings as a `CONTROL` register value.
    pub const fn to_byte(&self) -> u8 {
        ((self.led_drive as u8) << 6) | ((self.prox_gain as u8) << 2) | (self.als_gain as u8)
    }

    /// Returns a copy with another LED drive current.
    #[must_use]
    pub const fn with_led_drive(mut self, drive: LedDrive) -> Self {
        self.led_drive = drive;
        self
    }

    /// Returns a copy with another proximity gain.
    #[must_use]
    pub const fn with_prox_gain(mut self, gain: ProxGain) -> Self {
        self.prox_gain = gain;
        self
    }

    /// Returns a copy with another color gain.
    #[must_use]
    pub const fn with_als_gain(mut self, gain: AlsGain) -> Self {
        self.als_gain = gain;
        self
    }

    pub(crate) const fn masked(byte: u8) -> u8 {
        byte & CONTROL_VALID_MASK
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Decoded `GCONF2` register: gesture gain, LED drive and wait time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct GestureSettings {
    /// Gesture gain.
    pub gain: ProxGain,
    /// Infrared LED drive current during gestures.
    pub led_drive: LedDrive,
    /// Wait between gesture cycles.
    pub wait: GestureWait,
}

impl GestureSettings {
    /// Driver defaults for gestures: ×4 gain, 100 mA, 2.8 ms wait (these
    /// differ from the power-on values, which give a short detection range).
    pub const DEFAULT: Self = Self {
        gain: ProxGain::X4,
        led_drive: LedDrive::Ma100,
        wait: GestureWait::Ms2_8,
    };

    /// Decodes a `GCONF2` register value (reserved bit ignored).
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            gain: ProxGain::from_bits(byte >> 5),
            led_drive: LedDrive::from_bits(byte >> 3),
            wait: GestureWait::from_bits(byte),
        }
    }

    /// Encodes the settings as a `GCONF2` register value.
    pub const fn to_byte(&self) -> u8 {
        ((self.gain as u8) << 5) | ((self.led_drive as u8) << 3) | (self.wait as u8)
    }

    /// Returns a copy with another gesture gain.
    #[must_use]
    pub const fn with_gain(mut self, gain: ProxGain) -> Self {
        self.gain = gain;
        self
    }

    /// Returns a copy with another LED drive current.
    #[must_use]
    pub const fn with_led_drive(mut self, drive: LedDrive) -> Self {
        self.led_drive = drive;
        self
    }

    /// Returns a copy with another wait time.
    #[must_use]
    pub const fn with_wait(mut self, wait: GestureWait) -> Self {
        self.wait = wait;
        self
    }

    pub(crate) const fn masked(byte: u8) -> u8 {
        byte & 0x7F
    }
}

impl Default for GestureSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Color integration time, stored as the `ATIME` register value
/// (`256 - cycles`, one cycle lasts 2.78 ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IntegrationTime(u8);

impl IntegrationTime {
    /// 37 cycles, about 103 ms.
    pub const DEFAULT: Self = Self(0xDB);
    /// Shortest integration: 1 cycle, 2.78 ms.
    pub const MIN: Self = Self(0xFF);
    /// Longest integration: 256 cycles, 711 ms.
    pub const MAX: Self = Self(0x00);

    /// Builds the integration time from a number of cycles (`1..=256`).
    pub const fn from_cycles(cycles: u16) -> Option<Self> {
        if cycles >= 1 && cycles <= 256 {
            Some(Self((256 - cycles) as u8))
        } else {
            None
        }
    }

    /// Builds the integration time from a raw `ATIME` register value.
    pub const fn from_register(raw: u8) -> Self {
        Self(raw)
    }

    /// Raw `ATIME` register value.
    pub const fn to_register(&self) -> u8 {
        self.0
    }

    /// Number of integration cycles (`1..=256`).
    pub const fn cycles(&self) -> u16 {
        256 - self.0 as u16
    }

    /// Integration duration in microseconds (2.78 ms per cycle).
    pub const fn micros(&self) -> u32 {
        self.cycles() as u32 * 2_780
    }
}

impl Default for IntegrationTime {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_zero() {
        assert_eq!(Settings::DEFAULT.to_byte(), 0x00);
        assert_eq!(Settings::from_byte(0x00), Settings::DEFAULT);
    }

    #[test]
    fn control_encodes_every_field() {
        let s = Settings::DEFAULT
            .with_led_drive(LedDrive::Ma12_5)
            .with_prox_gain(ProxGain::X8)
            .with_als_gain(AlsGain::X64);
        assert_eq!(s.to_byte(), 0b1100_1111);
        assert_eq!(Settings::from_byte(0b1100_1111), s);
    }

    #[test]
    fn control_roundtrips_for_all_values() {
        for byte in 0..=255u8 {
            let m = Settings::masked(byte);
            assert_eq!(Settings::from_byte(byte).to_byte(), m);
        }
    }

    #[test]
    fn control_reserved_bits_are_ignored_on_decode() {
        assert_eq!(Settings::from_byte(0b0011_0000), Settings::DEFAULT);
        assert_eq!(Settings::masked(0xFF), 0xCF);
    }

    #[test]
    fn gesture_settings_default_matches_register() {
        assert_eq!(GestureSettings::DEFAULT.to_byte(), 0x41);
        assert_eq!(GestureSettings::from_byte(0x41), GestureSettings::DEFAULT);
    }

    #[test]
    fn gesture_settings_roundtrip() {
        for byte in 0..=255u8 {
            let m = GestureSettings::masked(byte);
            assert_eq!(GestureSettings::from_byte(byte).to_byte(), m);
        }
        let g = GestureSettings::DEFAULT
            .with_gain(ProxGain::X8)
            .with_led_drive(LedDrive::Ma25)
            .with_wait(GestureWait::Ms39_2);
        assert_eq!(g.to_byte(), 0b0111_0111);
    }

    #[test]
    fn integration_time_conversions() {
        assert_eq!(IntegrationTime::from_cycles(1), Some(IntegrationTime::MIN));
        assert_eq!(
            IntegrationTime::from_cycles(256),
            Some(IntegrationTime::MAX)
        );
        assert_eq!(IntegrationTime::from_cycles(0), None);
        assert_eq!(IntegrationTime::from_cycles(257), None);
        assert_eq!(IntegrationTime::DEFAULT.cycles(), 37);
        assert_eq!(IntegrationTime::DEFAULT.micros(), 102_860);
        assert_eq!(IntegrationTime::MIN.micros(), 2_780);
        assert_eq!(IntegrationTime::from_register(0xC0).cycles(), 64);
    }
}
