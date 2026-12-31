//! The latched flags in SYS_STAT and the state of the FETs.

use core::ops::{BitAnd, BitOr, BitOrAssign, Sub};

use crate::registers::*;

/// A set of latched fault flags.
///
/// A flag stays set until the host clears it. Clearing it does not mean that
/// the cause is gone.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct FaultFlags(u8);

impl FaultFlags {
    /// No fault.
    pub const NONE: Self = Self(0);
    /// OCD: overcurrent in discharge. The AFE turned the discharge FET off.
    pub const OVERCURRENT: Self = Self(1 << 0);
    /// SCD: short circuit in discharge. The AFE turned the discharge FET off.
    pub const SHORT_CIRCUIT: Self = Self(1 << 1);
    /// OV: a cell is overcharged. The AFE turned the charge FET off.
    pub const OVERVOLTAGE: Self = Self(1 << 2);
    /// UV: a cell is empty. The AFE turned the discharge FET off.
    pub const UNDERVOLTAGE: Self = Self(1 << 3);
    /// OVRD_ALERT: something else drove the ALERT pin high. The AFE turned both
    /// FETs off.
    pub const ALERT_OVERRIDE: Self = Self(1 << 4);
    /// DEVICE_XREADY: internal fault. The AFE turned both FETs and all
    /// balancing off, and voltage readings cannot be trusted. The datasheet
    /// recommends to wait a few seconds before clearing it.
    pub const DEVICE_NOT_READY: Self = Self(1 << 5);
    /// Every fault.
    pub const ALL: Self = Self(0x3F);

    const NAMES: [(Self, &'static str); 6] = [
        (Self::OVERCURRENT, "OVERCURRENT"),
        (Self::SHORT_CIRCUIT, "SHORT_CIRCUIT"),
        (Self::OVERVOLTAGE, "OVERVOLTAGE"),
        (Self::UNDERVOLTAGE, "UNDERVOLTAGE"),
        (Self::ALERT_OVERRIDE, "ALERT_OVERRIDE"),
        (Self::DEVICE_NOT_READY, "DEVICE_NOT_READY"),
    ];

    /// Whether no flag is set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether all flags in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether any flag in `other` is set.
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) const fn bits(self) -> u8 {
        self.0
    }
}

impl BitOr for FaultFlags {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for FaultFlags {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl BitAnd for FaultFlags {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

/// Removes the flags on the right from those on the left.
impl Sub for FaultFlags {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl core::fmt::Debug for FaultFlags {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut set = f.debug_set();
        for (flag, name) in Self::NAMES {
            if self.contains(flag) {
                set.entry(&format_args!("{name}"));
            }
        }
        set.finish()
    }
}

#[cfg(feature = "defmt")]
impl defmt::Format for FaultFlags {
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(f, "FaultFlags(");
        let mut separator = "";
        for (flag, name) in Self::NAMES {
            if self.contains(flag) {
                defmt::write!(f, "{=str}{=str}", separator, name);
                separator = " | ";
            }
        }
        defmt::write!(f, ")");
    }
}

/// The contents of the status register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Status {
    /// The latched faults.
    pub faults: FaultFlags,
    /// CC_READY: a new current reading is available, once every 250 ms. Stays
    /// set until cleared with `clear_current_ready`.
    pub current_ready: bool,
}

impl Status {
    pub(crate) fn from_register(sys_stat: u8) -> Self {
        Self {
            faults: FaultFlags(sys_stat & FaultFlags::ALL.0),
            current_ready: sys_stat & SYS_STAT_CC_READY != 0,
        }
    }
}

/// The state of the charge and discharge FET drivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Fets {
    /// The CHG output.
    pub charge: bool,
    /// The DSG output.
    pub discharge: bool,
}

impl Fets {
    /// Both FETs off.
    pub const OFF: Self = Self {
        charge: false,
        discharge: false,
    };
    /// Both FETs on.
    pub const ON: Self = Self {
        charge: true,
        discharge: true,
    };

    /// The full SYS_CTRL2 value, see docs/adr/0002.
    pub(crate) fn to_register(self) -> u8 {
        let mut value = SYS_CTRL2_CC_EN;
        if self.charge {
            value |= SYS_CTRL2_CHG_ON;
        }
        if self.discharge {
            value |= SYS_CTRL2_DSG_ON;
        }
        value
    }

    pub(crate) fn from_register(sys_ctrl2: u8) -> Self {
        Self {
            charge: sys_ctrl2 & SYS_CTRL2_CHG_ON != 0,
            discharge: sys_ctrl2 & SYS_CTRL2_DSG_ON != 0,
        }
    }
}
