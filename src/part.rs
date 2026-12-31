//! Device models and orderable part numbers.

use core::fmt::Debug;
use core::marker::PhantomData;

mod sealed {
    pub trait Sealed {}
}

/// A member of the BQ769x0 family. Implemented by [`Bq76920`], [`Bq76930`] and
/// [`Bq76940`] only.
pub trait Model: sealed::Sealed + Debug + Copy + 'static {
    /// The number of cell inputs, VC1 up to this one.
    const CELL_INPUTS: usize;
    /// The fewest cells the device supports.
    const MIN_CELLS: usize;
}

/// BQ76920, for 3 to 5 cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bq76920;

impl sealed::Sealed for Bq76920 {}

impl Model for Bq76920 {
    const CELL_INPUTS: usize = 5;
    const MIN_CELLS: usize = 3;
}

/// BQ76930, for 6 to 10 cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bq76930;

impl sealed::Sealed for Bq76930 {}

impl Model for Bq76930 {
    const CELL_INPUTS: usize = 10;
    const MIN_CELLS: usize = 6;
}

/// BQ76940, for 9 to 15 cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bq76940;

impl sealed::Sealed for Bq76940 {}

impl Model for Bq76940 {
    const CELL_INPUTS: usize = 15;
    const MIN_CELLS: usize = 9;
}

/// An orderable part number, which fixes the model, the I2C address and whether
/// the device uses CRCs.
///
/// Use the constant that matches the marking on the chip, such as
/// [`BQ7694003`]. The device has no identification register. With the wrong
/// address or CRC setting `init` fails, but the driver cannot tell if the model
/// is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartNumber<M> {
    pub(crate) address: u8,
    pub(crate) crc: bool,
    model: PhantomData<M>,
}

impl<M: Model> PartNumber<M> {
    const fn new(address: u8, crc: bool) -> Self {
        Self {
            address,
            crc,
            model: PhantomData,
        }
    }

    /// The 7-bit I2C address.
    pub const fn address(self) -> u8 {
        self.address
    }

    /// Whether every byte on the bus is followed by a CRC.
    pub const fn has_crc(self) -> bool {
        self.crc
    }
}

// The part numbers in SLUSBK2I section 5, Device Comparison Table.

/// Address 0x08, without CRC.
pub const BQ7692000: PartNumber<Bq76920> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7692001: PartNumber<Bq76920> = PartNumber::new(0x08, true);
/// Address 0x08, without CRC.
pub const BQ7692002: PartNumber<Bq76920> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7692003: PartNumber<Bq76920> = PartNumber::new(0x08, true);
/// Address 0x18, without CRC.
pub const BQ7692006: PartNumber<Bq76920> = PartNumber::new(0x18, false);
/// Address 0x08, without CRC.
pub const BQ7693000: PartNumber<Bq76930> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7693001: PartNumber<Bq76930> = PartNumber::new(0x08, true);
/// Address 0x08, without CRC.
pub const BQ7693002: PartNumber<Bq76930> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7693003: PartNumber<Bq76930> = PartNumber::new(0x08, true);
/// Address 0x18, without CRC.
pub const BQ7693006: PartNumber<Bq76930> = PartNumber::new(0x18, false);
/// Address 0x18, with CRC.
pub const BQ7693007: PartNumber<Bq76930> = PartNumber::new(0x18, true);
/// Address 0x08, without CRC.
pub const BQ7694000: PartNumber<Bq76940> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7694001: PartNumber<Bq76940> = PartNumber::new(0x08, true);
/// Address 0x08, without CRC.
pub const BQ7694002: PartNumber<Bq76940> = PartNumber::new(0x08, false);
/// Address 0x08, with CRC.
pub const BQ7694003: PartNumber<Bq76940> = PartNumber::new(0x08, true);
/// Address 0x18, without CRC.
pub const BQ7694006: PartNumber<Bq76940> = PartNumber::new(0x18, false);
