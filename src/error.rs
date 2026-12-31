use core::fmt;

use crate::cells::BalancingError;
use crate::config::ConfigError;

/// An error from the driver, where `E` is the error of the I2C bus.
///
/// The driver never retries. After an error during a read no data is returned;
/// after an error during a write the registers of the AFE may or may not have
/// changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// The I2C transfer failed. The AFE also rejects a corrupted write this
    /// way, by not acknowledging its CRC.
    I2c(E),
    /// Received data did not match its CRC.
    Crc,
    /// The operation needs a successful `init` first.
    NotInitialized,
    /// The AFE cannot provide the requested protection. Nothing was written.
    Config(ConfigError),
    /// This register does not hold the configuration that was written to it.
    /// Call `init` again.
    ConfigMismatch {
        /// Address of the register.
        register: u8,
    },
    /// The requested cells cannot be balanced. Nothing was written.
    Balancing(BalancingError),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overvoltage { min, max } => {
                write!(
                    f,
                    "overvoltage threshold not within {} to {} mV",
                    min.0, max.0
                )
            }
            Self::Undervoltage { min, max } => {
                write!(
                    f,
                    "undervoltage threshold not within {} to {} mV",
                    min.0, max.0
                )
            }
            Self::Overcurrent => {
                f.write_str("overcurrent threshold not within 8 to 100 mV across the shunt")
            }
            Self::ShortCircuit => {
                f.write_str("short circuit threshold not within 22 to 200 mV across the shunt")
            }
            Self::IncompatibleCurrentThresholds => f.write_str(
                "overcurrent and short circuit thresholds are not available in the same range",
            ),
        }
    }
}

impl core::error::Error for ConfigError {}

impl fmt::Display for BalancingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchCell(cell) => write!(f, "no cell {cell} in this pack"),
            Self::AdjacentCells(a, b) => {
                write!(
                    f,
                    "cells {a} and {b} are adjacent and cannot be balanced together"
                )
            }
        }
    }
}

impl core::error::Error for BalancingError {}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I2c(error) => write!(f, "I2C error: {error:?}"),
            Self::Crc => f.write_str("CRC mismatch in received data"),
            Self::NotInitialized => f.write_str("driver is not initialized"),
            Self::Config(error) => error.fmt(f),
            Self::ConfigMismatch { register } => {
                write!(f, "register {register:#04x} lost its configuration")
            }
            Self::Balancing(error) => error.fmt(f),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for Error<E> {}
