//! A simulated BQ769x0 on an I2C bus, written from the datasheet and sharing
//! no code with the driver.

// Each test file is a crate of its own and uses a part of this.
#![allow(dead_code)]

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use bq769x0_driver::{Model, PartNumber};
use embedded_hal::i2c::{ErrorKind, ErrorType, NoAcknowledgeSource, Operation};

pub const NACK: ErrorKind = ErrorKind::NoAcknowledge(NoAcknowledgeSource::Unknown);

pub struct Afe {
    pub registers: [u8; 0x60],
    /// Every register write that was accepted, in order.
    pub writes: Vec<(u8, u8)>,
    /// The bytes sent and the number of bytes read in every transaction.
    pub transfers: Vec<(Vec<u8>, usize)>,
    /// The number of transactions so far.
    pub transactions: usize,
    /// Do not acknowledge the transaction with this number.
    pub fail_at: Option<usize>,
    /// Lose the configuration before the transaction with this number.
    pub reset_at: Option<usize>,
    /// Flip this bit of the next frame that is read.
    pub flip_read_bit: Option<usize>,
    /// Ignore writes to this register.
    pub stuck_register: Option<u8>,
    pub ship_mode: bool,
    /// Panic when a register is accessed that this model does not have.
    pub strict: bool,
    address: u8,
    crc: bool,
    cell_inputs: usize,
}

impl Afe {
    /// A device that just booted, with a gain of 382 µV and no offset.
    pub fn new<M: Model>(part: PartNumber<M>) -> Self {
        let mut registers = [0; 0x60];
        registers[0x04] = 0x10; // ADC_EN is set when entering NORMAL mode
        registers[0x09] = 0xAC;
        registers[0x0A] = 0x97;
        // ADCGAIN = 0b10001 = 17, 365 + 17 = 382
        registers[0x50] = 0b0000_1000;
        registers[0x59] = 0b0010_0000;
        Self {
            registers,
            writes: Vec::new(),
            transfers: Vec::new(),
            transactions: 0,
            fail_at: None,
            reset_at: None,
            flip_read_bit: None,
            stuck_register: None,
            ship_mode: false,
            strict: true,
            address: part.address(),
            crc: part.has_crc(),
            cell_inputs: M::CELL_INPUTS,
        }
    }

    /// Latches faults and turns off FETs like table 8-1 says.
    pub fn trip(&mut self, sys_stat: u8) {
        self.registers[0x00] |= sys_stat;
        if sys_stat & 0b11_1011 != 0 {
            self.registers[0x05] &= !0b10;
        }
        if sys_stat & 0b11_0100 != 0 {
            self.registers[0x05] &= !0b01;
        }
    }

    pub fn set_word(&mut self, register: u8, value: u16) {
        self.registers[usize::from(register)..][..2].copy_from_slice(&value.to_be_bytes());
    }

    fn assert_exists(&self, register: u8) {
        let exists = match register {
            0x00 | 0x01 | 0x04..=0x15 | 0x2A..=0x2D | 0x32 | 0x33 | 0x50 | 0x51 | 0x59 => true,
            0x02 | 0x16..=0x1F | 0x2E | 0x2F => self.cell_inputs >= 10,
            0x03 | 0x20..=0x29 | 0x30 | 0x31 => self.cell_inputs >= 15,
            _ => false,
        };
        assert!(
            exists || !self.strict,
            "register {register:#04x} does not exist"
        );
    }

    fn write_register(&mut self, register: u8, value: u8) {
        self.assert_exists(register);
        self.writes.push((register, value));
        if self.stuck_register == Some(register) {
            return;
        }
        let stored = &mut self.registers[usize::from(register)];
        match register {
            0x00 => *stored &= !value,
            0x04 => {
                self.ship_mode = *stored & 0b11 == 0b01 && value & 0b11 == 0b10;
                *stored = value;
            }
            _ => *stored = value,
        }
    }

    fn write_frame(&mut self, frame: &[u8]) -> Result<(), ErrorKind> {
        let start = frame[0];
        let mut covered = vec![self.address << 1, start];
        let step = if self.crc { 2 } else { 1 };
        assert_eq!((frame.len() - 1) % step, 0, "incomplete frame");
        for (register, unit) in (start..).zip(frame[1..].chunks(step)) {
            covered.push(unit[0]);
            if self.crc && remainder(&covered) != unit[1] {
                return Err(NACK);
            }
            covered.clear();
            self.write_register(register, unit[0]);
        }
        Ok(())
    }

    fn read_frame(&mut self, mut register: u8, frame: &mut [u8]) {
        let mut covered = vec![self.address << 1 | 1];
        for unit in frame.chunks_mut(if self.crc { 2 } else { 1 }) {
            self.assert_exists(register);
            unit[0] = self.registers[usize::from(register)];
            covered.push(unit[0]);
            if self.crc {
                unit[1] = remainder(&covered);
            }
            covered.clear();
            register += 1;
        }
        if let Some(bit) = self.flip_read_bit.take() {
            frame[bit / 8] ^= 1 << (bit % 8);
        }
    }
}

/// CRC as the remainder of a polynomial division by 0x107.
fn remainder(bytes: &[u8]) -> u8 {
    let bits = bytes
        .iter()
        .chain(&[0])
        .flat_map(|byte| (0..8).rev().map(move |i| byte >> i & 1));
    let remainder = bits.fold(0u16, |acc, bit| {
        let acc = acc << 1 | u16::from(bit);
        if acc & 0x100 != 0 { acc ^ 0x107 } else { acc }
    });
    remainder as u8
}

/// A handle to the bus, so that tests can reach the AFE while a driver uses it.
#[derive(Clone)]
pub struct Bus(Rc<RefCell<Afe>>);

impl Bus {
    pub fn new<M: Model>(part: PartNumber<M>) -> Self {
        Self(Rc::new(RefCell::new(Afe::new(part))))
    }

    pub fn afe(&self) -> RefMut<'_, Afe> {
        self.0.borrow_mut()
    }
}

impl ErrorType for Bus {
    type Error = ErrorKind;
}

impl embedded_hal::i2c::I2c for Bus {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        let mut afe = self.afe();
        match operations {
            [Operation::Write(sent)] => afe.transfers.push((sent.to_vec(), 0)),
            [Operation::Write(sent), Operation::Read(frame)] => {
                afe.transfers.push((sent.to_vec(), frame.len()));
            }
            other => panic!("unexpected transaction {other:?}"),
        }
        let transaction = afe.transactions;
        afe.transactions += 1;
        if afe.reset_at == Some(transaction) {
            afe.registers[0x04..=0x0B].fill(0);
        }
        if address != afe.address || afe.ship_mode || afe.fail_at == Some(transaction) {
            return Err(NACK);
        }
        match operations {
            [Operation::Write(frame)] => afe.write_frame(frame),
            [Operation::Write([register]), Operation::Read(frame)] => {
                afe.read_frame(*register, frame);
                Ok(())
            }
            other => panic!("unexpected transaction {other:?}"),
        }
    }
}

#[cfg(feature = "async")]
impl embedded_hal_async::i2c::I2c for Bus {
    async fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        embedded_hal::i2c::I2c::transaction(self, address, operations)
    }
}

/// Runs a future that never has to wait.
#[cfg(feature = "async")]
pub fn block_on<T>(future: impl Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the simulated bus never waits"),
    }
}
