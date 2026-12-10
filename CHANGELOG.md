# Changelog

## [0.1.0] - 2026-12-10

### Added
- Initial release.
- Async driver on `embedded-hal-async` 1.0 (`I2c` + `DelayNs`).
- Layered modules: `register`, `config`, `settings`, `status`, `color`,
  `gesture`, `error`, `driver`.
- Backend features aligned with the Hasard ecosystem: `riscv` / `time-riscv`
  (`hasard-time`) and `arm` / `time-arm` (`embassy-time`), mutually exclusive.
- `TimerDelay` and `Apds9960::new_with_timer` for the selected backend.
- Color measurement (`ColorData`, integer-only `rgb888()`), proximity reading
  and interrupt thresholds with ordering validation.
- Gesture detection from the FIFO: `read_gesture` and `wait_gesture`.
- Typed `CONTROL` / `GCONF2` settings, LED boost and color integration time.
- Color and proximity interrupts, `clear_interrupts`.
- Shutdown / wake.
- Write verification (read-back), device probing at init and `NotReady`
  instead of stale measurements.
- `Error<E>` with `Display` and `core::error::Error`.
- Optional `defmt` feature.
