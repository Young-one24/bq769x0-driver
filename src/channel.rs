//! Temperature inputs, limited at compile time to those the device has.

use crate::part::{Bq76930, Bq76940, Model};
use crate::registers::{TS1_HI, TS2_HI, TS3_HI};

mod sealed {
    pub trait Sealed {}
}

/// A temperature input that exists on model `M`.
///
/// Reading an input the device does not have is a compile error:
///
/// ```compile_fail,E0277
/// # use bq769x0_driver::*;
/// fn read<I: embedded_hal::i2c::I2c>(bq: &mut Bq769x0<I, Bq76920>) {
///     let _ = bq.read_temperature(Ts3);
/// }
/// ```
pub trait TemperatureInput<M: Model>: sealed::Sealed {
    #[doc(hidden)]
    const REGISTER: u8;
}

/// Temperature input 1, on every model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ts1;

/// Temperature input 2, on the BQ76930 and BQ76940.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ts2;

/// Temperature input 3, on the BQ76940.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ts3;

impl sealed::Sealed for Ts1 {}
impl sealed::Sealed for Ts2 {}
impl sealed::Sealed for Ts3 {}

impl<M: Model> TemperatureInput<M> for Ts1 {
    const REGISTER: u8 = TS1_HI;
}
impl TemperatureInput<Bq76930> for Ts2 {
    const REGISTER: u8 = TS2_HI;
}
impl TemperatureInput<Bq76940> for Ts2 {
    const REGISTER: u8 = TS2_HI;
}
impl TemperatureInput<Bq76940> for Ts3 {
    const REGISTER: u8 = TS3_HI;
}
