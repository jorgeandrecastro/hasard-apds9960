//! Shared mocks for unit tests.

use core::future::Future;
use core::task::{Context, Poll, Waker};
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::{ErrorKind, ErrorType, I2c, Operation};

use crate::register;

pub fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = core::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Delay that records the total time requested.
#[derive(Default)]
pub struct RecDelay {
    total_ns: u64,
}

impl RecDelay {
    pub fn total_ms(&self) -> u64 {
        self.total_ns / 1_000_000
    }
}

impl DelayNs for RecDelay {
    async fn delay_ns(&mut self, ns: u32) {
        self.total_ns += ns as u64;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusError;

impl embedded_hal_async::i2c::Error for BusError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

/// Simulated APDS-9960 register file with a pointer register, a gesture
/// FIFO and the special-function commands.
pub struct MockApds9960 {
    pub regs: [u8; 256],
    /// Flat gesture FIFO bytes (4 per dataset), drained by reads of `GFIFO_U`.
    pub fifo: Vec<u8>,
    /// Reported through `GSTATUS`; cleared by the FIFO clear bit.
    pub fifo_overflow: bool,
    /// When set, register writes are silently dropped.
    pub ignore_writes: bool,
    /// Every write that carried data (not just a pointer), in order.
    pub writes: Vec<Vec<u8>>,
    /// Number of special-function commands received.
    pub commands: usize,
    pointer: u8,
    ops: usize,
    fail_on_op: Option<usize>,
}

impl Default for MockApds9960 {
    /// Power-on state: genuine ID, color and proximity data valid.
    fn default() -> Self {
        let mut regs = [0u8; 256];
        regs[register::ID as usize] = register::ID_APDS9960;
        regs[register::STATUS as usize] = 0x03;
        regs[register::ATIME as usize] = 0xFF;
        regs[register::WTIME as usize] = 0xFF;
        regs[register::CONFIG1 as usize] = 0x40;
        Self {
            regs,
            fifo: Vec::new(),
            fifo_overflow: false,
            ignore_writes: false,
            writes: Vec::new(),
            commands: 0,
            pointer: 0,
            ops: 0,
            fail_on_op: None,
        }
    }
}

impl MockApds9960 {
    /// Makes the n-th bus operation (1-based) fail.
    pub fn fail_on_op(mut self, n: usize) -> Self {
        self.fail_on_op = Some(n);
        self
    }

    pub fn reg(&self, r: u8) -> u8 {
        self.regs[r as usize]
    }

    fn read_at(&self, addr: u8) -> u8 {
        match addr {
            register::GFLVL => (self.fifo.len() / 4).min(255) as u8,
            register::GSTATUS => (!self.fifo.is_empty() as u8) | ((self.fifo_overflow as u8) << 1),
            _ => self.regs[addr as usize],
        }
    }
}

impl ErrorType for MockApds9960 {
    type Error = BusError;
}

impl I2c for MockApds9960 {
    async fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        for op in operations {
            self.ops += 1;
            if self.fail_on_op == Some(self.ops) {
                return Err(BusError);
            }
            match op {
                Operation::Write(data) => {
                    self.pointer = data[0];
                    if data.len() == 1 && (0xE4..=0xE7).contains(&self.pointer) {
                        self.commands += 1;
                        if self.pointer == register::AICLEAR {
                            self.regs[register::STATUS as usize] &= !0x34;
                        }
                    } else if data.len() > 1 {
                        self.writes.push(data.to_vec());
                        if !self.ignore_writes {
                            for (i, &b) in data[1..].iter().enumerate() {
                                let addr = self.pointer.wrapping_add(i as u8);
                                if addr == register::GCONF4 {
                                    if b & register::GCONF4_GFIFO_CLR != 0 {
                                        self.fifo.clear();
                                        self.fifo_overflow = false;
                                    }
                                    self.regs[addr as usize] = b & !register::GCONF4_GFIFO_CLR;
                                } else {
                                    self.regs[addr as usize] = b;
                                }
                            }
                        }
                    }
                }
                Operation::Read(buf) => {
                    if self.pointer == register::GFIFO_U {
                        for b in buf.iter_mut() {
                            *b = if self.fifo.is_empty() {
                                0
                            } else {
                                self.fifo.remove(0)
                            };
                        }
                    } else {
                        for (i, b) in buf.iter_mut().enumerate() {
                            *b = self.read_at(self.pointer.wrapping_add(i as u8));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
