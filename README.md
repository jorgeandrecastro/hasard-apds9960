# hasard-apds9960

[![Crates.io](https://img.shields.io/crates/v/hasard-apds9960.svg)](https://crates.io/crates/hasard-apds9960)
[![Docs.rs](https://img.shields.io/docsrs/hasard-apds9960)](https://docs.rs/hasard-apds9960)
[![CI](https://github.com/jorgeandrecastro/hasard-apds9960/actions/workflows/ci.yml/badge.svg)](https://github.com/jorgeandrecastro/hasard-apds9960/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![No Std](https://img.shields.io/badge/no__std-compatible-green.svg)](https://docs.rs/hasard-apds9960)
[![GitHub](https://img.shields.io/badge/GitHub-jorgeandrecastro-181717?logo=github)](https://github.com/jorgeandrecastro/hasard-apds9960)

Asynchronous `no_std` driver for the **APDS-9960** gesture, proximity, color
and ambient light sensor over I²C, part of the
[Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.

## Features

- Async API on `embedded-hal-async` 1.0, zero allocation, zero `unsafe`
- Color: 16-bit clear / red / green / blue in a single I²C transaction,
  integer-only `rgb888()` conversion for MCUs without an FPU
- Proximity: 8-bit reading, interrupt thresholds with ordering validation
- Gestures: up / down / left / right from the 32-dataset FIFO, with
  `read_gesture()` (one FIFO read) and `wait_gesture(timeout_ms)` (polls until
  the motion ends)
- Typed configuration: LED drive, LED boost, proximity / color / gesture gain,
  gesture wait time, color integration time
- Interrupts on `INT`: color and proximity enables, `clear_interrupts()`
- Safety: device probing at init, optional read-back verification of every
  register write, `NotReady` instead of stale data, FIFO overflow detection
- Optional `defmt` support

## Backends

Select one of two mutually exclusive backends:

| Backend | Cargo configuration                                   | Time crate     |
|---------|-------------------------------------------------------|----------------|
| `riscv` | default                                               | `hasard-time`  |
| `arm`   | `default-features = false, features = ["arm"]`        | `embassy-time` |
| none    | `default-features = false` (bring your own `DelayNs`) | -              |

Do not enable features from both backend families, including their individual
`time-*` features. The application must provide the selected framework's time
driver.

## Installation

```toml
# RISC-V / Hasard
hasard-apds9960 = "0.1"

# ARM / Embassy
hasard-apds9960 = { version = "0.1", default-features = false, features = ["arm"] }
```

## Usage

```rust
use embedded_hal_async::i2c::I2c;
use hasard_apds9960::{Apds9960, Error, Gesture};

async fn run<I: I2c>(i2c: I) -> Result<(), Error<I::Error>> {
    let mut sensor = Apds9960::new_with_timer(i2c);
    sensor.init().await?;

    // Color
    sensor.enable_light().await?;
    let color = sensor.color().await?;
    let [r, g, b] = color.rgb888();        // integer only, normalised by clear

    // Proximity
    sensor.enable_proximity().await?;
    let near = sensor.proximity().await?;  // 0 = far, 255 = very close

    // Gestures
    sensor.enable_gesture().await?;
    if let Some(Gesture::Up) = sensor.wait_gesture(500).await? {
        // ...
    }
    Ok(())
}
```

With your own delay: `Apds9960::new(i2c, my_delay)`.

### Gestures

`wait_gesture(timeout_ms)` polls the FIFO every `Config::gesture_poll_ms`,
accumulates the datasets of the motion and returns the direction once the hand
has left the sensor. `read_gesture()` classifies a single FIFO read and suits
an interrupt-driven loop.

The directions follow the photodiode layout of the sensor: rotate the board if
they are mirrored in your mounting. Range and reliability depend on the LED
current and the gain:

```rust
use hasard_apds9960::{GestureSettings, LedBoost, LedDrive, ProxGain};

sensor
    .set_gesture_settings(
        GestureSettings::DEFAULT
            .with_gain(ProxGain::X8)
            .with_led_drive(LedDrive::Ma100),
    )
    .await?;
sensor.set_led_boost(LedBoost::Pct200).await?;
```

### Color and integration time

```rust
use hasard_apds9960::{AlsGain, IntegrationTime, Settings};

sensor
    .set_settings(Settings::DEFAULT.with_als_gain(AlsGain::X16))
    .await?;
sensor
    .set_integration_time(IntegrationTime::from_cycles(64).unwrap()) // ~178 ms
    .await?;
```

`color()` returns `Error::NotReady` while no fresh measurement is available;
`status().await?.clear_saturated` tells when the values are unreliable.

### Proximity interrupt

```rust
sensor.set_proximity_thresholds(20, 200).await?; // low < high
sensor.set_proximity_interrupt(true).await?;
// ... on INT:
sensor.clear_interrupts().await?;
```

`INT` is an open-drain output: read it with your HAL's GPIO (for example an
async `Wait`), with a pull-up if your board has none.

### Driver options

```rust
use hasard_apds9960::Config;

let sensor = sensor.with_config(
    Config::DEFAULT
        .with_verify_writes(false)   // skip register read-back
        .with_probe_on_init(false)   // accept any ID
        .with_gesture_sensitivity(30),
);
```

## Error handling

| Variant                      | Meaning                                          |
|------------------------------|--------------------------------------------------|
| `Error::I2c(e)`              | Bus failure (NACK, arbitration, ...)             |
| `Error::DeviceNotFound`      | `ID` register is not an APDS-9960 identifier     |
| `Error::NotReady`            | No new measurement available yet                 |
| `Error::InvalidThresholds`   | Low proximity threshold not below the high one   |
| `Error::FifoOverflow`        | Gesture FIFO overflowed (it has been cleared)    |
| `Error::VerifyFailed`        | Register read-back differs from what was written |

`Error` implements `Display` and `core::error::Error`.

## Hardware

The APDS-9960 has a fixed I²C address, `0x39`. Boards sold as
"APDS-9930 RGB / gesture" (pins `VL`, `GND`, `VCC`, `SDA`, `SCL`, `INT`) carry
an APDS-9960; `init()` accepts the identifiers `0xAB`, `0x9C` and `0xA8`.

| APDS-9960 board | MCU                           |
|-----------------|-------------------------------|
| VCC             | 3.3 V                         |
| GND             | GND                           |
| SDA             | I²C SDA                       |
| SCL             | I²C SCL                       |
| INT             | GPIO input (optional)         |
| VL              | 3.3 V (powers the IR LED)     |

`VL` must be powered for proximity and gestures to work: tie it to 3.3 V if
the board has no solder jumper for it.

## Architecture

| Module        | Role                                                          |
|---------------|---------------------------------------------------------------|
| `register`    | Register map, bit masks and known device identifiers          |
| `config`      | Driver timing and safety options (`Config`)                   |
| `settings`    | `CONTROL` / `GCONF2` registers, `IntegrationTime`             |
| `status`      | Decoded `STATUS` register                                     |
| `color`       | `ColorData`: clear, red, green, blue                          |
| `gesture`     | FIFO datasets and direction detection                         |
| `error`       | `Error<E>`                                                    |
| `driver`      | `Apds9960`: init, color, proximity, gestures, interrupts      |
| `delay`       | `TimerDelay` for the selected backend                         |

## API overview

| Item                                   | Description                                      |
|----------------------------------------|--------------------------------------------------|
| `Apds9960::new_with_timer`             | Driver using the selected time backend           |
| `Apds9960::new`                        | Driver with your own `DelayNs`                   |
| `Apds9960::init`                       | Probe, apply defaults, power on                  |
| `Apds9960::enable_light` / `disable_light` | Color / ambient light engine                 |
| `Apds9960::enable_proximity` / `disable_proximity` | Proximity engine                     |
| `Apds9960::enable_gesture` / `disable_gesture` | Gesture engine                           |
| `Apds9960::color`                      | Read clear, red, green, blue                     |
| `Apds9960::proximity`                  | Read the proximity                               |
| `Apds9960::read_gesture`               | Classify one FIFO read                           |
| `Apds9960::wait_gesture`               | Poll until a motion ends or times out            |
| `Apds9960::settings` / `set_settings`  | LED drive, proximity and color gains             |
| `Apds9960::gesture_settings` / `set_gesture_settings` | Gesture gain, LED, wait           |
| `Apds9960::set_integration_time`       | Color integration time                           |
| `Apds9960::set_led_boost`              | LED boost for proximity and gestures             |
| `Apds9960::set_proximity_thresholds`   | Proximity interrupt thresholds                   |
| `Apds9960::set_light_interrupt` / `set_proximity_interrupt` | `INT` enables               |
| `Apds9960::clear_interrupts`           | Clear pending interrupts                         |
| `Apds9960::shutdown` / `wake`          | Lowest power / power back on                     |
| `Apds9960::status`                     | Decoded `STATUS` register                        |
| `Apds9960::release`                    | Give back the I²C bus and the delay              |

## Minimum Supported Rust Version

Rust 1.85 or newer (edition 2024, like the other Hasard crates).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
