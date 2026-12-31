//! Integer newtypes that keep physical units from being mixed up.

use core::num::NonZeroU32;

/// A voltage in millivolts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MilliVolts(pub i32);

/// A current in milliamps. Positive is charging, negative is discharging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MilliAmps(pub i32);

/// A temperature in thousandths of a degree Celsius.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MilliCelsius(pub i32);

/// A thermistor resistance in ohms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Ohms(pub u32);

/// The resistance of the current sense resistor in micro-ohms. Never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MicroOhms(NonZeroU32);

impl MicroOhms {
    /// Returns `None` if `micro_ohms` is zero.
    ///
    /// ```
    /// use bq769x0_driver::MicroOhms;
    ///
    /// const SHUNT: MicroOhms = MicroOhms::new(5_000).unwrap(); // 5 mΩ
    /// ```
    pub const fn new(micro_ohms: u32) -> Option<Self> {
        match NonZeroU32::new(micro_ohms) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The resistance in micro-ohms.
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

#[cfg(feature = "defmt")]
impl defmt::Format for MicroOhms {
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(f, "MicroOhms({=u32})", self.get());
    }
}

/// Divides rounding to the nearest integer. `divisor` must be positive.
pub(crate) const fn div_nearest(dividend: i64, divisor: i64) -> i64 {
    (dividend + divisor / 2).div_euclid(divisor)
}
