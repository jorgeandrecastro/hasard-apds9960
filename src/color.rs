//! Color measurement type.

/// One color measurement: 16-bit clear, red, green and blue channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ColorData {
    /// Clear (unfiltered) channel: ambient light intensity.
    pub clear: u16,
    /// Red channel.
    pub red: u16,
    /// Green channel.
    pub green: u16,
    /// Blue channel.
    pub blue: u16,
}

impl ColorData {
    /// Decodes the eight data registers starting at `CDATAL`
    /// (clear, red, green, blue, little-endian).
    pub const fn from_registers(raw: [u8; 8]) -> Self {
        Self {
            clear: u16::from_le_bytes([raw[0], raw[1]]),
            red: u16::from_le_bytes([raw[2], raw[3]]),
            green: u16::from_le_bytes([raw[4], raw[5]]),
            blue: u16::from_le_bytes([raw[6], raw[7]]),
        }
    }

    /// Integer-only approximation of the color as 8-bit RGB, each channel
    /// normalised by the clear channel. Returns black when `clear` is zero.
    pub const fn rgb888(&self) -> [u8; 3] {
        if self.clear == 0 {
            return [0, 0, 0];
        }
        [
            scale(self.red, self.clear),
            scale(self.green, self.clear),
            scale(self.blue, self.clear),
        ]
    }
}

const fn scale(channel: u16, clear: u16) -> u8 {
    let v = channel as u32 * 255 / clear as u32;
    if v > 255 { 255 } else { v as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_little_endian_channels() {
        let c = ColorData::from_registers([0x34, 0x12, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00]);
        assert_eq!(c.clear, 0x1234);
        assert_eq!((c.red, c.green, c.blue), (1, 2, 3));
    }

    #[test]
    fn rgb888_is_normalised_by_clear() {
        let c = ColorData {
            clear: 1000,
            red: 1000,
            green: 500,
            blue: 0,
        };
        assert_eq!(c.rgb888(), [255, 127, 0]);
    }

    #[test]
    fn rgb888_handles_zero_and_overshoot() {
        assert_eq!(ColorData::default().rgb888(), [0, 0, 0]);
        let c = ColorData {
            clear: 10,
            red: 60000,
            green: 0,
            blue: 0,
        };
        assert_eq!(c.rgb888()[0], 255);
    }
}
