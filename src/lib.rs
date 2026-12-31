#![doc = include_str!("../README.md")]
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(not(any(feature = "blocking", feature = "async")))]
compile_error!("enable the `blocking` feature, the `async` feature or both");

#[cfg(feature = "async")]
mod asynch;
#[cfg(feature = "blocking")]
mod blocking;
mod cells;
mod channel;
mod config;
mod convert;
mod driver;
mod error;
mod frame;
mod part;
mod registers;
mod status;
mod units;

#[cfg(feature = "async")]
pub use asynch::Bq769x0Async;
#[cfg(feature = "blocking")]
pub use blocking::Bq769x0;
pub use cells::{BalancingError, CellMap, CellVoltages, InvalidCellMap};
pub use channel::{TemperatureInput, Ts1, Ts2, Ts3};
pub use config::{
    Config, ConfigError, EffectiveThresholds, OvercurrentDelay, OvervoltageDelay,
    ShortCircuitDelay, TemperatureSource, UndervoltageDelay,
};
pub use convert::Temperature;
pub use driver::{InitReport, Start};
pub use error::Error;
pub use part::*;
pub use status::{FaultFlags, Fets, Status};
pub use units::{MicroOhms, MilliAmps, MilliCelsius, MilliVolts, Ohms};
