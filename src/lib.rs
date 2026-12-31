#![doc = include_str!("../README.md")]
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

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

pub use cells::{BalancingError, CellMap, CellVoltages, InvalidCellMap};
pub use channel::{TemperatureInput, Ts1, Ts2, Ts3};
pub use config::{
    Config, ConfigError, EffectiveThresholds, OvercurrentDelay, OvervoltageDelay,
    ShortCircuitDelay, TemperatureSource, UndervoltageDelay,
};
pub use convert::Temperature;
pub use driver::{Bq769x0, Bq769x0Async, InitReport, Start};
pub use error::Error;
pub use part::*;
pub use status::{FaultFlags, Fets, Status};
pub use units::{MicroOhms, MilliAmps, MilliCelsius, MilliVolts, Ohms};
