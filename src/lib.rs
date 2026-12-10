//! # hasard-apds9960
//!
//! Asynchronous `no_std` driver for the APDS-9960 gesture, proximity, color
//! and ambient light sensor over I²C, part of the
//! [Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.
//!
//! Select one of two mutually exclusive backends:
//!
//! - `riscv` (default): Hasard async time dependencies for RISC-V.
//! - `arm`: Embassy time dependencies for ARM/Cortex-M.
//!
//! For Embassy, disable default features and select `arm`:
//!
//! ```toml
//! hasard-apds9960 = { version = "0.1", default-features = false, features = ["arm"] }
//! ```
//!
//! Do not enable features from both backend families, including their
//! individual `time-*` features. The application must provide the selected
//! framework's time driver. Without any backend feature, the driver still
//! works with your own [`DelayNs`](embedded_hal_async::delay::DelayNs).
//!
//! The crate is organized into independent layers:
//!
//! | Module          | Role                                                          |
//! | --------------- | ------------------------------------------------------------- |
//! | [`register`]    | Register map, bit masks and known device identifiers          |
//! | [`config`]      | Driver timing and safety options ([`Config`])                 |
//! | [`settings`]    | `CONTROL` / `GCONF2` registers, integration time              |
//! | [`status`]      | Decoded `STATUS` register ([`Status`])                        |
//! | [`color`]       | [`ColorData`]: clear, red, green, blue                        |
//! | [`gesture`]     | FIFO datasets and direction detection ([`Gesture`])           |
//! | [`error`]       | [`Error`] type                                                |
//! | [`driver`]      | [`Apds9960`]: init, color, proximity, gestures, interrupts    |
//!
//! ## Error handling
//!
//! | Variant                    | Meaning                                          |
//! | -------------------------- | ------------------------------------------------ |
//! | [`Error::I2c`]             | Bus failure (NACK, arbitration, ...)             |
//! | [`Error::DeviceNotFound`]  | `ID` register is not an APDS-9960 identifier     |
//! | [`Error::NotReady`]        | No new measurement available yet                 |
//! | [`Error::InvalidThresholds`] | Low proximity threshold not below the high one |
//! | [`Error::FifoOverflow`]    | Gesture FIFO overflowed (it has been cleared)    |
//! | [`Error::VerifyFailed`]    | Register read-back differs from what was written |
//!
//! ## Example
//!
//! ```ignore
//! use embedded_hal_async::i2c::I2c;
//! use hasard_apds9960::{Apds9960, Gesture};
//!
//! async fn run<I: I2c>(i2c: I) -> Result<(), hasard_apds9960::Error<I::Error>> {
//!     let mut sensor = Apds9960::new_with_timer(i2c);
//!     sensor.init().await?;
//!
//!     // Color
//!     sensor.enable_light().await?;
//!     let color = sensor.color().await?;
//!     let _rgb = color.rgb888();          // [u8; 3], integer only
//!
//!     // Gestures
//!     sensor.enable_gesture().await?;
//!     if let Some(Gesture::Up) = sensor.wait_gesture(500).await? {
//!         // ...
//!     }
//!     Ok(())
//! }
//! ```
//!
//! ## Notes
//!
//! - The APDS-9960 has a fixed I²C address (`0x39`).
//! - Modules sold as "APDS-9930 RGB / gesture" carry an APDS-9960. The
//!   `VL` pin powers the infrared LED and must be tied to 3.3 V.
//! - `INT` is an open-drain output: read it with your HAL's GPIO and add a
//!   pull-up if your board has none.
//! - Gesture directions follow the photodiode layout; rotate the board if
//!   they are mirrored in your mounting.

#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(all(feature = "time-riscv", feature = "time-arm"))]
compile_error!(
    "the `riscv` and `arm` backends are mutually exclusive: enable features from one family only"
);

pub mod color;
pub mod config;
pub mod driver;
pub mod error;
pub mod gesture;
pub mod register;
pub mod settings;
pub mod status;

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub mod delay;

#[cfg(test)]
mod test_util;

pub use color::ColorData;
pub use config::Config;
#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub use delay::TimerDelay;
pub use driver::Apds9960;
pub use error::Error;
pub use gesture::{Gesture, GestureSample};
pub use settings::{
    AlsGain, GestureSettings, GestureWait, IntegrationTime, LedBoost, LedDrive, ProxGain, Settings,
};
pub use status::Status;
