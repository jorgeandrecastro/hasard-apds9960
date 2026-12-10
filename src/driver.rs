//! I²C driver: color, proximity, gestures and configuration.

use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::I2c;

use crate::color::ColorData;
use crate::config::Config;
use crate::error::Error;
use crate::gesture::{self, Gesture, GestureSample};
use crate::register::{
    self, GCONF3_VALID_MASK, GCONF4_GFIFO_CLR, GCONF4_GMODE, GCONF4_VALID_MASK,
    GESTURE_FIFO_DATASETS,
};
use crate::settings::{GestureSettings, IntegrationTime, LedBoost, Settings};
use crate::status::Status;

/// Time the proximity engine needs for its first measurement, in µs.
const PROXIMITY_WARMUP_US: u32 = 10_000;

/// Async APDS-9960 driver.
///
/// Generic over an [`I2c`] bus and a [`DelayNs`] provider. With a time
/// backend feature enabled, `Apds9960::new_with_timer` needs no delay
/// argument. The sensor has a fixed I²C address (`0x39`).
#[derive(Debug)]
pub struct Apds9960<I2C, D> {
    i2c: I2C,
    delay: D,
    config: Config,
    integration: IntegrationTime,
}

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
impl<I2C: I2c> Apds9960<I2C, crate::delay::TimerDelay> {
    /// Creates a driver that waits with the selected time backend
    /// (`hasard-time` or `embassy-time`).
    pub fn new_with_timer(i2c: I2C) -> Self {
        Self::new(i2c, crate::delay::TimerDelay)
    }
}

impl<I2C, D> Apds9960<I2C, D>
where
    I2C: I2c,
    D: DelayNs,
{
    /// Creates a driver with the default [`Config`]. No bus traffic happens
    /// here; call [`init`](Self::init).
    pub fn new(i2c: I2C, delay: D) -> Self {
        Self {
            i2c,
            delay,
            config: Config::DEFAULT,
            integration: IntegrationTime::DEFAULT,
        }
    }

    /// Uses another [`Config`].
    #[must_use]
    pub fn with_config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Active driver configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Integration time currently applied to the color engine.
    pub fn integration_time(&self) -> IntegrationTime {
        self.integration
    }

    /// Reads the raw `ID` register.
    pub async fn read_id(&mut self) -> Result<u8, Error<I2C::Error>> {
        Ok(self.read_reg::<1>(register::ID).await?[0])
    }

    /// Probes the device, switches every engine off, applies the driver
    /// defaults (integration time, [`Settings::DEFAULT`],
    /// [`GestureSettings::DEFAULT`], gesture thresholds) and powers the
    /// sensor on. Engines are then started with
    /// [`enable_light`](Self::enable_light),
    /// [`enable_proximity`](Self::enable_proximity) and
    /// [`enable_gesture`](Self::enable_gesture).
    ///
    /// # Errors
    ///
    /// [`Error::DeviceNotFound`] if probing is enabled and the `ID` register
    /// does not hold a known APDS-9960 identifier.
    pub async fn init(&mut self) -> Result<(), Error<I2C::Error>> {
        if self.config.probe_on_init && !register::is_known_id(self.read_id().await?) {
            return Err(Error::DeviceNotFound);
        }

        self.write_checked(register::ENABLE, 0x00, register::ENABLE_VALID_MASK)
            .await?;

        self.integration = IntegrationTime::DEFAULT;
        self.write_checked(register::ATIME, self.integration.to_register(), 0xFF)
            .await?;
        self.write_checked(register::WTIME, register::WTIME_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::PPULSE, register::PPULSE_PROXIMITY, 0xFF)
            .await?;
        // Reserved bits that must be written as 1 are not read back.
        self.write_raw(register::CONFIG1, 0x60).await?;
        self.write_raw(register::CONFIG2, 0x01).await?;
        self.write_raw(register::CONFIG3, 0x00).await?;
        self.set_settings(Settings::DEFAULT).await?;

        self.write_checked(register::GPENTH, register::GPENTH_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::GEXTH, register::GEXTH_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::GCONF1, register::GCONF1_DEFAULT, 0xFF)
            .await?;
        self.set_gesture_settings(GestureSettings::DEFAULT).await?;
        self.write_checked(register::GPULSE, register::GPULSE_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::GCONF3, 0x00, GCONF3_VALID_MASK)
            .await?;
        self.write_raw(register::GCONF4, GCONF4_GFIFO_CLR).await?;

        self.modify_enable(register::EN_PON, 0).await?;
        self.delay.delay_ms(self.config.wakeup_delay_ms).await;
        Ok(())
    }

    // --- Engines ---

    /// Starts the color / ambient light engine and waits for the first
    /// integration to complete.
    pub async fn enable_light(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON | register::EN_AEN, 0)
            .await?;
        self.delay.delay_us(self.integration.micros()).await;
        Ok(())
    }

    /// Stops the color / ambient light engine.
    pub async fn disable_light(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(0, register::EN_AEN).await
    }

    /// Starts the proximity engine and waits for the first measurement.
    pub async fn enable_proximity(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON | register::EN_PEN, 0)
            .await?;
        self.delay.delay_us(PROXIMITY_WARMUP_US).await;
        Ok(())
    }

    /// Stops the proximity engine.
    pub async fn disable_proximity(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(0, register::EN_PEN).await
    }

    /// Starts the gesture engine (this also runs the proximity engine and
    /// the wait timer, as the datasheet requires).
    pub async fn enable_gesture(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::WTIME, register::WTIME_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::PPULSE, register::PPULSE_GESTURE, 0xFF)
            .await?;
        self.modify_gconf4(GCONF4_GMODE | GCONF4_GFIFO_CLR, 0)
            .await?;
        self.modify_enable(
            register::EN_PON | register::EN_WEN | register::EN_PEN | register::EN_GEN,
            0,
        )
        .await
    }

    /// Stops the gesture engine and restores the proximity pulse settings.
    pub async fn disable_gesture(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_gconf4(0, GCONF4_GMODE).await?;
        self.modify_enable(0, register::EN_GEN | register::EN_WEN)
            .await?;
        self.write_checked(register::PPULSE, register::PPULSE_PROXIMITY, 0xFF)
            .await
    }

    /// Switches every engine and the oscillator off (lowest power).
    pub async fn shutdown(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::ENABLE, 0x00, register::ENABLE_VALID_MASK)
            .await
    }

    /// Powers the sensor back on and waits for the wake-up time. Engines
    /// must be started again.
    pub async fn wake(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON, 0).await?;
        self.delay.delay_ms(self.config.wakeup_delay_ms).await;
        Ok(())
    }

    // --- Settings ---

    /// Reads the `CONTROL` register.
    pub async fn settings(&mut self) -> Result<Settings, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::CONTROL).await?[0];
        Ok(Settings::from_byte(raw))
    }

    /// Writes the `CONTROL` register (verified if enabled in [`Config`]).
    pub async fn set_settings(&mut self, settings: Settings) -> Result<(), Error<I2C::Error>> {
        self.write_checked(
            register::CONTROL,
            settings.to_byte(),
            Settings::masked(0xFF),
        )
        .await
    }

    /// Reads the gesture settings (`GCONF2`).
    pub async fn gesture_settings(&mut self) -> Result<GestureSettings, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::GCONF2).await?[0];
        Ok(GestureSettings::from_byte(raw))
    }

    /// Writes the gesture settings (`GCONF2`).
    pub async fn set_gesture_settings(
        &mut self,
        settings: GestureSettings,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_checked(
            register::GCONF2,
            settings.to_byte(),
            GestureSettings::masked(0xFF),
        )
        .await
    }

    /// Sets the color integration time.
    pub async fn set_integration_time(
        &mut self,
        time: IntegrationTime,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::ATIME, time.to_register(), 0xFF)
            .await?;
        self.integration = time;
        Ok(())
    }

    /// Sets the LED boost used by proximity and gesture pulses.
    ///
    /// This rewrites `CONFIG2` entirely: the saturation interrupt enables
    /// it also holds are cleared.
    pub async fn set_led_boost(&mut self, boost: LedBoost) -> Result<(), Error<I2C::Error>> {
        self.write_raw(register::CONFIG2, 0x01 | ((boost as u8) << 4))
            .await
    }

    // --- Measurements ---

    /// Reads and decodes the `STATUS` register.
    pub async fn status(&mut self) -> Result<Status, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::STATUS).await?[0];
        Ok(Status::from_byte(raw))
    }

    /// Reads the clear, red, green and blue channels in one transaction.
    ///
    /// # Errors
    ///
    /// [`Error::NotReady`] if no new color measurement is available.
    pub async fn color(&mut self) -> Result<ColorData, Error<I2C::Error>> {
        if !self.status().await?.color_valid {
            return Err(Error::NotReady);
        }
        let raw = self.read_reg::<8>(register::CDATAL).await?;
        Ok(ColorData::from_registers(raw))
    }

    /// Reads the proximity (0 = far, 255 = very close).
    ///
    /// # Errors
    ///
    /// [`Error::NotReady`] if no new proximity measurement is available.
    pub async fn proximity(&mut self) -> Result<u8, Error<I2C::Error>> {
        if !self.status().await?.proximity_valid {
            return Err(Error::NotReady);
        }
        Ok(self.read_reg::<1>(register::PDATA).await?[0])
    }

    // --- Proximity thresholds and interrupts ---

    /// Reads the proximity interrupt thresholds as `(low, high)`.
    pub async fn proximity_thresholds(&mut self) -> Result<(u8, u8), Error<I2C::Error>> {
        let low = self.read_reg::<1>(register::PILT).await?[0];
        let high = self.read_reg::<1>(register::PIHT).await?[0];
        Ok((low, high))
    }

    /// Sets the proximity interrupt thresholds.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidThresholds`] if `low >= high`.
    pub async fn set_proximity_thresholds(
        &mut self,
        low: u8,
        high: u8,
    ) -> Result<(), Error<I2C::Error>> {
        if low >= high {
            return Err(Error::InvalidThresholds);
        }
        self.write_checked(register::PILT, low, 0xFF).await?;
        self.write_checked(register::PIHT, high, 0xFF).await
    }

    /// Enables or disables the color interrupt on `INT`.
    pub async fn set_light_interrupt(&mut self, enabled: bool) -> Result<(), Error<I2C::Error>> {
        self.set_enable_bit(register::EN_AIEN, enabled).await
    }

    /// Enables or disables the proximity interrupt on `INT`.
    pub async fn set_proximity_interrupt(
        &mut self,
        enabled: bool,
    ) -> Result<(), Error<I2C::Error>> {
        self.set_enable_bit(register::EN_PIEN, enabled).await
    }

    /// Clears every pending non-gesture interrupt.
    pub async fn clear_interrupts(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_raw_command(register::AICLEAR).await
    }

    // --- Gestures ---

    /// Reads the gesture FIFO once and returns the detected direction, if
    /// the datasets it holds describe a complete motion.
    ///
    /// Call it regularly (or on `INT`) after
    /// [`enable_gesture`](Self::enable_gesture). For a motion split across
    /// several FIFO reads use [`wait_gesture`](Self::wait_gesture).
    ///
    /// # Errors
    ///
    /// [`Error::FifoOverflow`] if the FIFO overflowed (it is cleared).
    pub async fn read_gesture(&mut self) -> Result<Option<Gesture>, Error<I2C::Error>> {
        let mut buf = [GestureSample::default(); GESTURE_FIFO_DATASETS];
        let n = self.read_fifo(&mut buf).await?;
        Ok(gesture::classify(
            &buf[..n],
            self.config.gesture_threshold,
            self.config.gesture_sensitivity,
        ))
    }

    /// Polls the gesture FIFO every [`Config::gesture_poll_ms`] until a
    /// motion has been seen and has ended, or `timeout_ms` elapsed, then
    /// returns the detected direction.
    ///
    /// # Errors
    ///
    /// [`Error::FifoOverflow`] if the FIFO overflowed (it is cleared).
    pub async fn wait_gesture(
        &mut self,
        timeout_ms: u32,
    ) -> Result<Option<Gesture>, Error<I2C::Error>> {
        let threshold = self.config.gesture_threshold;
        let poll = self.config.gesture_poll_ms;
        let mut buf = [GestureSample::default(); GESTURE_FIFO_DATASETS];
        let mut first: Option<GestureSample> = None;
        let mut last: Option<GestureSample> = None;
        let mut elapsed = 0u32;

        loop {
            let n = self.read_fifo(&mut buf).await?;
            if n > 0 {
                for s in buf[..n].iter().filter(|s| s.is_valid(threshold)) {
                    first.get_or_insert(*s);
                    last = Some(*s);
                }
            } else if first.is_some() {
                break;
            }
            if elapsed >= timeout_ms {
                break;
            }
            self.delay.delay_ms(poll).await;
            elapsed = elapsed.saturating_add(poll);
        }

        Ok(match (first, last) {
            (Some(f), Some(l)) => gesture::detect(f, l, self.config.gesture_sensitivity),
            _ => None,
        })
    }

    /// Consumes the driver and gives back the I²C bus and the delay.
    pub fn release(self) -> (I2C, D) {
        (self.i2c, self.delay)
    }

    // --- Internals ---

    /// Drains the gesture FIFO into `out`; returns the number of datasets.
    async fn read_fifo(
        &mut self,
        out: &mut [GestureSample; GESTURE_FIFO_DATASETS],
    ) -> Result<usize, Error<I2C::Error>> {
        let gstatus = self.read_reg::<1>(register::GSTATUS).await?[0];
        if gstatus & register::GSTATUS_GFOV != 0 {
            let conf = self.read_reg::<1>(register::GCONF4).await?[0];
            self.write_raw(register::GCONF4, conf | GCONF4_GFIFO_CLR)
                .await?;
            return Err(Error::FifoOverflow);
        }
        if gstatus & register::GSTATUS_GVALID == 0 {
            return Ok(0);
        }
        let level =
            (self.read_reg::<1>(register::GFLVL).await?[0] as usize).min(GESTURE_FIFO_DATASETS);
        if level == 0 {
            return Ok(0);
        }
        let mut raw = [0u8; GESTURE_FIFO_DATASETS * 4];
        self.i2c
            .write_read(
                register::ADDRESS,
                &[register::GFIFO_U],
                &mut raw[..level * 4],
            )
            .await
            .map_err(Error::I2c)?;
        for (slot, chunk) in out.iter_mut().zip(raw[..level * 4].chunks_exact(4)) {
            *slot = GestureSample::from_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        Ok(level)
    }

    async fn read_reg<const N: usize>(&mut self, reg: u8) -> Result<[u8; N], Error<I2C::Error>> {
        let mut buf = [0u8; N];
        self.i2c
            .write_read(register::ADDRESS, &[reg], &mut buf)
            .await
            .map_err(Error::I2c)?;
        Ok(buf)
    }

    async fn write_raw(&mut self, reg: u8, value: u8) -> Result<(), Error<I2C::Error>> {
        self.i2c
            .write(register::ADDRESS, &[reg, value])
            .await
            .map_err(Error::I2c)
    }

    /// Sends a special-function command (a register address with no data).
    async fn write_raw_command(&mut self, command: u8) -> Result<(), Error<I2C::Error>> {
        self.i2c
            .write(register::ADDRESS, &[command])
            .await
            .map_err(Error::I2c)
    }

    /// Writes a register and, if enabled, reads it back and compares the
    /// bits selected by `mask`.
    async fn write_checked(
        &mut self,
        reg: u8,
        value: u8,
        mask: u8,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_raw(reg, value).await?;
        if self.config.verify_writes {
            let back = self.read_reg::<1>(reg).await?[0];
            if back & mask != value & mask {
                return Err(Error::VerifyFailed);
            }
        }
        Ok(())
    }

    /// Read-modify-write of `ENABLE`: sets the bits of `set`, then clears
    /// the bits of `clear`.
    async fn modify_enable(&mut self, set: u8, clear: u8) -> Result<(), Error<I2C::Error>> {
        let cur = self.read_reg::<1>(register::ENABLE).await?[0];
        let new = (cur | set) & !clear;
        self.write_checked(register::ENABLE, new, register::ENABLE_VALID_MASK)
            .await
    }

    async fn set_enable_bit(&mut self, bit: u8, on: bool) -> Result<(), Error<I2C::Error>> {
        if on {
            self.modify_enable(bit, 0).await
        } else {
            self.modify_enable(0, bit).await
        }
    }

    /// Read-modify-write of `GCONF4`; the self-clearing FIFO bit is not
    /// verified.
    async fn modify_gconf4(&mut self, set: u8, clear: u8) -> Result<(), Error<I2C::Error>> {
        let cur = self.read_reg::<1>(register::GCONF4).await?[0];
        let new = (cur | set) & !clear;
        self.write_checked(register::GCONF4, new, GCONF4_VALID_MASK)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::register::*;
    use crate::settings::{AlsGain, LedDrive, ProxGain};
    use crate::test_util::{BusError, MockApds9960, RecDelay, block_on};

    fn driver(mock: MockApds9960) -> Apds9960<MockApds9960, RecDelay> {
        Apds9960::new(mock, RecDelay::default())
    }

    fn fifo(samples: &[[u8; 4]]) -> Vec<u8> {
        samples.iter().flatten().copied().collect()
    }

    #[test]
    fn init_applies_defaults_and_waits() {
        let mut s = driver(MockApds9960::default());
        block_on(s.init()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON);
        assert_eq!(i2c.reg(ATIME), 0xDB);
        assert_eq!(i2c.reg(PPULSE), PPULSE_PROXIMITY);
        assert_eq!(i2c.reg(CONFIG1), 0x60);
        assert_eq!(i2c.reg(CONFIG2), 0x01);
        assert_eq!(i2c.reg(CONTROL), 0x00);
        assert_eq!(i2c.reg(GCONF2), 0x41);
        assert_eq!(i2c.reg(GPULSE), GPULSE_DEFAULT);
        assert_eq!(i2c.reg(GPENTH), 40);
        assert_eq!(i2c.reg(GEXTH), 30);
        assert_eq!(d.total_ms(), 10);
    }

    #[test]
    fn init_detects_missing_device() {
        let mut m = MockApds9960::default();
        m.regs[ID as usize] = 0x00;
        let mut s = driver(m);
        assert_eq!(block_on(s.init()), Err(Error::DeviceNotFound));
        let (i2c, _) = s.release();
        assert!(i2c.writes.is_empty());
    }

    #[test]
    fn init_accepts_clone_ids() {
        for id in [ID_APDS9960_ALT_9C, ID_APDS9960_ALT_A8] {
            let mut m = MockApds9960::default();
            m.regs[ID as usize] = id;
            let mut s = driver(m);
            assert!(block_on(s.init()).is_ok());
        }
    }

    #[test]
    fn probe_can_be_disabled() {
        let mut m = MockApds9960::default();
        m.regs[ID as usize] = 0x00;
        let mut s = driver(m).with_config(Config::DEFAULT.with_probe_on_init(false));
        assert!(block_on(s.init()).is_ok());
    }

    #[test]
    fn read_id_returns_raw_value() {
        let mut s = driver(MockApds9960::default());
        assert_eq!(block_on(s.read_id()), Ok(0xAB));
    }

    #[test]
    fn write_verification_catches_ignored_writes() {
        let mut m = MockApds9960::default();
        m.ignore_writes = true;
        let mut s = driver(m);
        assert_eq!(block_on(s.enable_light()), Err(Error::VerifyFailed));

        let mut m = MockApds9960::default();
        m.ignore_writes = true;
        let mut s = driver(m).with_config(Config::DEFAULT.with_verify_writes(false));
        assert!(block_on(s.enable_light()).is_ok());
    }

    #[test]
    fn enable_light_waits_for_integration() {
        let mut s = driver(MockApds9960::default());
        block_on(s.enable_light()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON | EN_AEN);
        assert_eq!(d.total_ms(), 102);
    }

    #[test]
    fn integration_time_changes_the_wait() {
        let mut s = driver(MockApds9960::default());
        let t = IntegrationTime::from_cycles(10).unwrap();
        block_on(s.set_integration_time(t)).unwrap();
        assert_eq!(s.integration_time(), t);
        block_on(s.enable_light()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ATIME), 246);
        assert_eq!(d.total_ms(), 27);
    }

    #[test]
    fn engines_preserve_other_enable_bits() {
        let mut m = MockApds9960::default();
        m.regs[ENABLE as usize] = EN_PON | EN_PIEN;
        let mut s = driver(m);
        block_on(s.enable_proximity()).unwrap();
        block_on(s.enable_light()).unwrap();
        block_on(s.disable_proximity()).unwrap();
        block_on(s.disable_light()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON | EN_PIEN);
    }

    #[test]
    fn shutdown_and_wake() {
        let mut m = MockApds9960::default();
        m.regs[ENABLE as usize] = EN_PON | EN_AEN | EN_PEN;
        let mut s = driver(m);
        block_on(s.shutdown()).unwrap();
        block_on(s.wake()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON);
        assert_eq!(d.total_ms(), 10);
    }

    #[test]
    fn color_reads_all_channels() {
        let mut m = MockApds9960::default();
        m.regs[CDATAL as usize..CDATAL as usize + 8]
            .copy_from_slice(&[0xE8, 0x03, 0x10, 0x00, 0x20, 0x00, 0x30, 0x00]);
        let mut s = driver(m);
        let c = block_on(s.color()).unwrap();
        assert_eq!((c.clear, c.red, c.green, c.blue), (1000, 16, 32, 48));
    }

    #[test]
    fn color_and_proximity_report_not_ready() {
        let mut m = MockApds9960::default();
        m.regs[STATUS as usize] = 0x00;
        let mut s = driver(m);
        assert_eq!(block_on(s.color()), Err(Error::NotReady));
        assert_eq!(block_on(s.proximity()), Err(Error::NotReady));
    }

    #[test]
    fn proximity_reads_pdata() {
        let mut m = MockApds9960::default();
        m.regs[PDATA as usize] = 123;
        let mut s = driver(m);
        assert_eq!(block_on(s.proximity()), Ok(123));
    }

    #[test]
    fn status_is_decoded() {
        let mut m = MockApds9960::default();
        m.regs[STATUS as usize] = STATUS_AVALID | STATUS_PINT | STATUS_CPSAT;
        let mut s = driver(m);
        let st = block_on(s.status()).unwrap();
        assert!(st.color_valid && st.proximity_interrupt && st.clear_saturated);
        assert!(!st.proximity_valid);
    }

    #[test]
    fn settings_roundtrip() {
        let mut s = driver(MockApds9960::default());
        let cfg = Settings::DEFAULT
            .with_als_gain(AlsGain::X16)
            .with_led_drive(LedDrive::Ma50);
        block_on(s.set_settings(cfg)).unwrap();
        assert_eq!(block_on(s.settings()), Ok(cfg));
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(CONTROL), 0x42);
    }

    #[test]
    fn gesture_settings_roundtrip() {
        let mut s = driver(MockApds9960::default());
        let g = GestureSettings::DEFAULT.with_gain(ProxGain::X8);
        block_on(s.set_gesture_settings(g)).unwrap();
        assert_eq!(block_on(s.gesture_settings()), Ok(g));
    }

    #[test]
    fn led_boost_writes_config2() {
        let mut s = driver(MockApds9960::default());
        block_on(s.set_led_boost(LedBoost::Pct200)).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(CONFIG2), 0x21);
    }

    #[test]
    fn proximity_thresholds_roundtrip_and_validation() {
        let mut s = driver(MockApds9960::default());
        block_on(s.set_proximity_thresholds(10, 200)).unwrap();
        assert_eq!(block_on(s.proximity_thresholds()), Ok((10, 200)));
        assert_eq!(
            block_on(s.set_proximity_thresholds(50, 50)),
            Err(Error::InvalidThresholds)
        );
        assert_eq!(
            block_on(s.set_proximity_thresholds(80, 20)),
            Err(Error::InvalidThresholds)
        );
        let (i2c, _) = s.release();
        assert_eq!((i2c.reg(PILT), i2c.reg(PIHT)), (10, 200));
    }

    #[test]
    fn interrupts_toggle_and_clear() {
        let mut m = MockApds9960::default();
        m.regs[STATUS as usize] = STATUS_AINT | STATUS_PINT | STATUS_AVALID;
        let mut s = driver(m);
        block_on(s.set_proximity_interrupt(true)).unwrap();
        block_on(s.set_light_interrupt(true)).unwrap();
        block_on(s.set_light_interrupt(false)).unwrap();
        block_on(s.clear_interrupts()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PIEN);
        assert_eq!(i2c.commands, 1);
        assert_eq!(i2c.reg(STATUS), STATUS_AVALID);
    }

    #[test]
    fn gesture_engine_on_and_off() {
        let mut s = driver(MockApds9960::default());
        block_on(s.enable_gesture()).unwrap();
        assert_eq!(s.release().0.reg(ENABLE), EN_PON | EN_WEN | EN_PEN | EN_GEN);

        let mut s = driver(MockApds9960::default());
        block_on(s.enable_gesture()).unwrap();
        let g = s.i2c.reg(GCONF4);
        assert_eq!(g & GCONF4_GMODE, GCONF4_GMODE);
        assert_eq!(s.i2c.reg(PPULSE), PPULSE_GESTURE);
        block_on(s.disable_gesture()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(GCONF4) & GCONF4_GMODE, 0);
        assert_eq!(i2c.reg(ENABLE) & (EN_GEN | EN_WEN), 0);
        assert_eq!(i2c.reg(PPULSE), PPULSE_PROXIMITY);
    }

    #[test]
    fn read_gesture_reports_every_direction() {
        let cases: [(&[[u8; 4]], Gesture); 4] = [
            (&[[100, 20, 50, 50], [20, 100, 50, 50]], Gesture::Up),
            (&[[20, 100, 50, 50], [100, 20, 50, 50]], Gesture::Down),
            (&[[50, 50, 100, 20], [50, 50, 20, 100]], Gesture::Left),
            (&[[50, 50, 20, 100], [50, 50, 100, 20]], Gesture::Right),
        ];
        for (samples, expected) in cases {
            let mut m = MockApds9960::default();
            m.fifo = fifo(samples);
            let mut s = driver(m);
            assert_eq!(block_on(s.read_gesture()), Ok(Some(expected)));
            // The FIFO has been drained.
            assert!(s.release().0.fifo.is_empty());
        }
    }

    #[test]
    fn read_gesture_returns_none_when_idle() {
        let mut s = driver(MockApds9960::default());
        assert_eq!(block_on(s.read_gesture()), Ok(None));
    }

    #[test]
    fn fifo_overflow_clears_and_reports() {
        let mut m = MockApds9960::default();
        m.fifo = fifo(&[[100, 20, 50, 50]]);
        m.fifo_overflow = true;
        let mut s = driver(m);
        assert_eq!(block_on(s.read_gesture()), Err(Error::FifoOverflow));
        let (i2c, _) = s.release();
        assert!(i2c.fifo.is_empty());
        assert!(!i2c.fifo_overflow);
    }

    #[test]
    fn wait_gesture_stops_once_the_motion_ended() {
        let mut m = MockApds9960::default();
        m.fifo = fifo(&[[100, 20, 50, 50], [60, 60, 50, 50], [20, 100, 50, 50]]);
        let mut s = driver(m);
        assert_eq!(block_on(s.wait_gesture(500)), Ok(Some(Gesture::Up)));
        let (_, d) = s.release();
        assert_eq!(d.total_ms(), 30);
    }

    #[test]
    fn wait_gesture_times_out() {
        let mut s = driver(MockApds9960::default());
        assert_eq!(block_on(s.wait_gesture(100)), Ok(None));
        let (_, d) = s.release();
        assert_eq!(d.total_ms(), 120);
    }

    #[test]
    fn bus_errors_are_propagated() {
        let mut s = driver(MockApds9960::default().fail_on_op(1));
        assert_eq!(block_on(s.status()), Err(Error::I2c(BusError)));
    }

    #[test]
    fn custom_config_is_kept() {
        let s =
            driver(MockApds9960::default()).with_config(Config::DEFAULT.with_gesture_threshold(42));
        assert_eq!(s.config().gesture_threshold, 42);
    }
}
