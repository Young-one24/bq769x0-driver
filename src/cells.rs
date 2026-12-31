//! Mapping between the cells of a pack and the cell inputs of the AFE.

use core::marker::PhantomData;

use crate::part::Model;
use crate::units::MilliVolts;

/// Cell inputs are measured, and balanced, in independent groups of five.
const GROUP: usize = 5;
pub(crate) const MAX_CELLS: usize = 15;

/// The wiring is not possible with this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct InvalidCellMap;

impl core::fmt::Display for InvalidCellMap {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("cell wiring not supported by this device")
    }
}

impl core::error::Error for InvalidCellMap {}

/// Which cell inputs (VC1, VC2, ...) have a cell connected.
///
/// Packs with fewer cells than the device has inputs short the unused inputs.
/// With this map the driver only reports real cells, numbered from 1 at the
/// bottom of the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMap<M> {
    inputs: u16,
    model: PhantomData<M>,
}

impl<M: Model> CellMap<M> {
    /// The wiring the datasheet recommends for `cells` cells (tables 9-2 to 9-4).
    pub const fn standard(cells: usize) -> Result<Self, InvalidCellMap> {
        if cells < M::MIN_CELLS || cells > M::CELL_INPUTS {
            return Err(InvalidCellMap);
        }
        // Cells are spread evenly over the groups, lower groups first.
        let groups = M::CELL_INPUTS / GROUP;
        let mut inputs = 0;
        let mut group = 0;
        while group < groups {
            let in_group = cells / groups + (group < cells % groups) as usize;
            let mask = match in_group {
                3 => 0b10011,
                4 => 0b10111,
                _ => 0b11111,
            };
            inputs |= mask << (group * GROUP);
            group += 1;
        }
        Ok(Self {
            inputs,
            model: PhantomData,
        })
    }

    /// A board with other wiring than the datasheet recommends. Bit 0 of
    /// `inputs` stands for VC1, bit 1 for VC2 and so on; a set bit means a cell
    /// is connected.
    pub const fn custom(inputs: u16) -> Result<Self, InvalidCellMap> {
        let cells = inputs.count_ones() as usize;
        if inputs >> M::CELL_INPUTS != 0 || cells < M::MIN_CELLS {
            return Err(InvalidCellMap);
        }
        Ok(Self {
            inputs,
            model: PhantomData,
        })
    }

    /// The number of cells in the pack.
    pub const fn cells(self) -> usize {
        self.inputs.count_ones() as usize
    }

    /// The zero-based inputs with a cell, from the bottom of the stack up.
    pub(crate) fn inputs(self) -> impl Iterator<Item = usize> {
        (0..M::CELL_INPUTS).filter(move |input| self.inputs & (1 << input) != 0)
    }

    /// The CELLBAL1 to CELLBAL3 values that balance `cells`, numbered from 1.
    pub(crate) fn encode_balancing(self, cells: &[u8]) -> Result<[u8; 3], BalancingError> {
        let mut registers = [0; 3];
        for &cell in cells {
            let input = usize::from(cell)
                .checked_sub(1)
                .and_then(|index| self.inputs().nth(index))
                .ok_or(BalancingError::NoSuchCell(cell))?;
            registers[input / GROUP] |= 1 << (input % GROUP);
        }
        // Cells either side of a shorted input share a node, so neighbours are
        // found by cell number and not by input number.
        let mut previous: Option<usize> = None;
        for (index, input) in self.inputs().enumerate() {
            if registers[input / GROUP] & (1 << (input % GROUP)) == 0 {
                previous = None;
                continue;
            }
            if previous.is_some_and(|below| below / GROUP == input / GROUP) {
                return Err(BalancingError::AdjacentCells(index as u8, index as u8 + 1));
            }
            previous = Some(input);
        }
        Ok(registers)
    }
}

/// The requested cells cannot be balanced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum BalancingError {
    /// The pack has no cell with this number.
    NoSuchCell(u8),
    /// These neighbouring cells share a group of cell inputs. Balancing both
    /// may drive the cell pins beyond their absolute maximum ratings.
    AdjacentCells(u8, u8),
}

/// The voltages of all cells in the pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CellVoltages {
    pub(crate) voltages: [MilliVolts; MAX_CELLS],
    pub(crate) cells: usize,
}

impl CellVoltages {
    /// The voltages from the bottom of the stack up: cell 1 is at index 0.
    pub fn as_slice(&self) -> &[MilliVolts] {
        &self.voltages[..self.cells]
    }

    /// The voltage of a cell, numbered from 1.
    pub fn cell(&self, number: usize) -> Option<MilliVolts> {
        self.as_slice().get(number.checked_sub(1)?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{Bq76920, Bq76930, Bq76940};

    /// Checks one column of the datasheet tables, listing VC1 first with 0 for
    /// a shorted input.
    fn check<M: Model>(cells: usize, column: &[u8]) {
        let map = CellMap::<M>::standard(cells).unwrap();
        assert_eq!(column.len(), M::CELL_INPUTS);
        let mut expected = [0u8; MAX_CELLS];
        for (index, input) in map.inputs().enumerate() {
            expected[input] = index as u8 + 1;
        }
        assert_eq!(&expected[..M::CELL_INPUTS], column, "{cells} cells");
        assert_eq!(map.cells(), cells);
    }

    #[test]
    fn standard_wiring_matches_datasheet_tables() {
        check::<Bq76920>(3, &[1, 2, 0, 0, 3]);
        check::<Bq76920>(4, &[1, 2, 3, 0, 4]);
        check::<Bq76920>(5, &[1, 2, 3, 4, 5]);

        check::<Bq76930>(6, &[1, 2, 0, 0, 3, 4, 5, 0, 0, 6]);
        check::<Bq76930>(7, &[1, 2, 3, 0, 4, 5, 6, 0, 0, 7]);
        check::<Bq76930>(8, &[1, 2, 3, 0, 4, 5, 6, 7, 0, 8]);
        check::<Bq76930>(9, &[1, 2, 3, 4, 5, 6, 7, 8, 0, 9]);
        check::<Bq76930>(10, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

        check::<Bq76940>(9, &[1, 2, 0, 0, 3, 4, 5, 0, 0, 6, 7, 8, 0, 0, 9]);
        check::<Bq76940>(10, &[1, 2, 3, 0, 4, 5, 6, 0, 0, 7, 8, 9, 0, 0, 10]);
        check::<Bq76940>(11, &[1, 2, 3, 0, 4, 5, 6, 7, 0, 8, 9, 10, 0, 0, 11]);
        check::<Bq76940>(12, &[1, 2, 3, 0, 4, 5, 6, 7, 0, 8, 9, 10, 11, 0, 12]);
        check::<Bq76940>(13, &[1, 2, 3, 4, 5, 6, 7, 8, 0, 9, 10, 11, 12, 0, 13]);
        check::<Bq76940>(14, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 0, 14]);
        check::<Bq76940>(15, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    }

    #[test]
    fn impossible_wiring_is_rejected() {
        assert!(CellMap::<Bq76920>::standard(2).is_err());
        assert!(CellMap::<Bq76920>::standard(6).is_err());
        assert!(CellMap::<Bq76940>::standard(8).is_err());
        assert!(CellMap::<Bq76920>::custom(0b10_0111).is_err());
        assert!(CellMap::<Bq76920>::custom(0b00011).is_err());
        assert_eq!(CellMap::<Bq76920>::custom(0b11110).unwrap().cells(), 4);
    }

    #[test]
    fn balancing_uses_cell_numbers() {
        // With 4 cells, cell 4 sits on VC5.
        let map = CellMap::<Bq76920>::standard(4).unwrap();
        assert_eq!(map.encode_balancing(&[4, 1]), Ok([0b10001, 0, 0]));
        assert_eq!(map.encode_balancing(&[]), Ok([0, 0, 0]));
        assert_eq!(
            map.encode_balancing(&[5]),
            Err(BalancingError::NoSuchCell(5))
        );
        assert_eq!(
            map.encode_balancing(&[0]),
            Err(BalancingError::NoSuchCell(0))
        );
    }

    #[test]
    fn neighbours_in_one_group_are_rejected() {
        let full = CellMap::<Bq76940>::standard(15).unwrap();
        assert_eq!(
            full.encode_balancing(&[7, 3, 6]),
            Err(BalancingError::AdjacentCells(6, 7))
        );
        // Cells 5 and 6 are neighbours, but in different groups.
        assert_eq!(full.encode_balancing(&[5, 6]), Ok([0b10000, 0b00001, 0]));
        assert_eq!(
            full.encode_balancing(&[1, 3, 5, 7, 9, 11, 13, 15]),
            Ok([0b10101, 0b01010, 0b10101])
        );
    }

    #[test]
    fn cells_across_a_shorted_input_are_neighbours() {
        // Cell 3 on VC3 and cell 4 on VC5, with VC4 shorted.
        let map = CellMap::<Bq76920>::standard(4).unwrap();
        assert_eq!(
            map.encode_balancing(&[3, 4]),
            Err(BalancingError::AdjacentCells(3, 4))
        );
    }
}
