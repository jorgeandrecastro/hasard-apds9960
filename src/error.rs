//! Driver error type.

/// Errors returned by the driver.
///
/// `E` is the error type of the underlying I²C bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// Underlying I²C bus error (NACK, arbitration loss, ...).
    I2c(E),
    /// The `ID` register does not hold a known APDS-9960 identifier: no
    /// APDS-9960 answers at `0x39` (wrong chip, floating bus, ...).
    DeviceNotFound,
    /// The requested measurement is not ready yet (the engine is disabled or
    /// the integration time has not elapsed).
    NotReady,
    /// The low proximity threshold is not strictly below the high one.
    InvalidThresholds,
    /// The gesture FIFO overflowed; it has been cleared and the gesture in
    /// progress is lost.
    FifoOverflow,
    /// A register read back after a write did not match what was written.
    VerifyFailed,
}

impl<E> Error<E> {
    /// `true` if the error comes from the I²C bus itself.
    pub fn is_bus_error(&self) -> bool {
        matches!(self, Error::I2c(_))
    }

    /// Returns the bus error, if this is one.
    pub fn into_i2c(self) -> Option<E> {
        match self {
            Error::I2c(e) => Some(e),
            _ => None,
        }
    }
}

impl<E: core::fmt::Debug> core::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::I2c(e) => write!(f, "I2C bus error: {:?}", e),
            Error::DeviceNotFound => f.write_str("APDS-9960 not found at 0x39"),
            Error::NotReady => f.write_str("APDS-9960 measurement not ready"),
            Error::InvalidThresholds => {
                f.write_str("low proximity threshold must be below the high threshold")
            }
            Error::FifoOverflow => f.write_str("APDS-9960 gesture FIFO overflow"),
            Error::VerifyFailed => f.write_str("register read-back mismatch"),
        }
    }
}

impl<E: core::fmt::Debug> core::error::Error for Error<E> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_error_helpers() {
        assert!(Error::I2c(1u8).is_bus_error());
        assert!(!Error::<u8>::VerifyFailed.is_bus_error());
        assert_eq!(Error::I2c(9u8).into_i2c(), Some(9));
        assert_eq!(Error::<u8>::NotReady.into_i2c(), None);
    }

    #[test]
    fn display_messages() {
        assert_eq!(
            format!("{}", Error::<u8>::DeviceNotFound),
            "APDS-9960 not found at 0x39"
        );
        assert_eq!(format!("{}", Error::I2c(5u8)), "I2C bus error: 5");
        assert_eq!(
            format!("{}", Error::<u8>::FifoOverflow),
            "APDS-9960 gesture FIFO overflow"
        );
    }
}
