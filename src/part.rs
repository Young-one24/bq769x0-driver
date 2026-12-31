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

macro_rules! model {
    ($name:ident, $inputs:literal, $min:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $name;
        impl sealed::Sealed for $name {}
        impl Model for $name {
            const CELL_INPUTS: usize = $inputs;
            const MIN_CELLS: usize = $min;
        }
    };
}

model!(Bq76920, 5, 3, "BQ76920, for 3 to 5 cells.");
model!(Bq76930, 10, 6, "BQ76930, for 6 to 10 cells.");
model!(Bq76940, 15, 9, "BQ76940, for 9 to 15 cells.");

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

macro_rules! part_numbers {
    ($($name:ident: $model:ident, $address:literal, $crc:literal;)*) => {$(
        #[doc = concat!(stringify!($name), ": address ", stringify!($address), ", CRC ", stringify!($crc), ".")]
        pub const $name: PartNumber<$model> = PartNumber::new($address, $crc);
    )*};
}

// SLUSBK2I section 5, Device Comparison Table.
part_numbers! {
    BQ7692000: Bq76920, 0x08, false;
    BQ7692001: Bq76920, 0x08, true;
    BQ7692002: Bq76920, 0x08, false;
    BQ7692003: Bq76920, 0x08, true;
    BQ7692006: Bq76920, 0x18, false;
    BQ7693000: Bq76930, 0x08, false;
    BQ7693001: Bq76930, 0x08, true;
    BQ7693002: Bq76930, 0x08, false;
    BQ7693003: Bq76930, 0x08, true;
    BQ7693006: Bq76930, 0x18, false;
    BQ7693007: Bq76930, 0x18, true;
    BQ7694000: Bq76940, 0x08, false;
    BQ7694001: Bq76940, 0x08, true;
    BQ7694002: Bq76940, 0x08, false;
    BQ7694003: Bq76940, 0x08, true;
    BQ7694006: Bq76940, 0x18, false;
}
