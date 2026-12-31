//! What the blocking and the async driver have in common.

use crate::config::{ConfigRegisters, EffectiveThresholds, TemperatureSource};
use crate::convert::Calibration;
use crate::registers::{CC_CFG_MASK, CC_CFG_REQUIRED};
use crate::status::FaultFlags;

/// Whether the AFE kept running while the host restarted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Start {
    /// The AFE was not configured since it booted. Faults may be artifacts of
    /// powering up.
    Cold,
    /// The AFE was already configured and kept running. Faults are real events
    /// from before `init`.
    Warm,
}

impl Start {
    /// CC_CFG is 0 after booting and must be set to another value, so it shows
    /// whether the AFE has been configured.
    pub(crate) fn from_cc_cfg(cc_cfg: u8) -> Self {
        if cc_cfg & CC_CFG_MASK == CC_CFG_REQUIRED {
            Self::Warm
        } else {
            Self::Cold
        }
    }
}

/// What `init` found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct InitReport {
    /// Whether the AFE had been configured before.
    pub start: Start,
    /// The faults that were latched before `init`. They still are.
    pub faults: FaultFlags,
    /// The protection thresholds now in use.
    pub thresholds: EffectiveThresholds,
}

/// What the driver knows after `init`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    pub(crate) calibration: Calibration,
    pub(crate) registers: ConfigRegisters,
    pub(crate) temperature_source: TemperatureSource,
}
