//! Conversion of raw readings into physical units.

use crate::cells::{CellMap, CellVoltages, MAX_CELLS};
use crate::config::TemperatureSource;
use crate::part::Model;
use crate::units::{MicroOhms, MilliAmps, MilliCelsius, MilliVolts, Ohms, div_nearest};

/// The factory trimmed gain and offset of the ADC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Calibration {
    gain_uv: i64,
    offset_uv: i64,
}

impl Calibration {
    pub fn from_parts(gain_uv: u16, offset_mv: i8) -> Self {
        Self {
            gain_uv: i64::from(gain_uv),
            offset_uv: i64::from(offset_mv) * 1000,
        }
    }

    /// Decodes ADCGAIN1 (0x50), ADCOFFSET (0x51) and ADCGAIN2 (0x59).
    pub fn from_registers(gain1: u8, offset: u8, gain2: u8) -> Self {
        let code = (gain1 & 0x0C) << 1 | gain2 >> 5;
        Self::from_parts(365 + u16::from(code), offset as i8)
    }

    pub fn adc_to_microvolts(self, adc: i64) -> i64 {
        adc * self.gain_uv + self.offset_uv
    }

    pub fn adc_to_millivolts(self, adc: i64) -> MilliVolts {
        MilliVolts(div_nearest(self.adc_to_microvolts(adc), 1000) as i32)
    }

    /// The highest ADC reading that is not above `voltage`.
    pub fn millivolts_to_adc_floor(self, voltage: MilliVolts) -> i64 {
        (i64::from(voltage.0) * 1000 - self.offset_uv).div_euclid(self.gain_uv)
    }

    /// The lowest ADC reading that is not below `voltage`.
    pub fn millivolts_to_adc_ceil(self, voltage: MilliVolts) -> i64 {
        (i64::from(voltage.0) * 1000 - self.offset_uv + self.gain_uv - 1).div_euclid(self.gain_uv)
    }

    /// `raw` holds VC1_HI, VC1_LO, VC2_HI and so on for all inputs.
    pub fn cell_voltages<M: Model>(self, raw: &[u8], map: CellMap<M>) -> CellVoltages {
        let mut voltages = [MilliVolts(0); MAX_CELLS];
        for (voltage, input) in voltages.iter_mut().zip(map.inputs()) {
            let adc = adc14([raw[2 * input], raw[2 * input + 1]]);
            *voltage = self.adc_to_millivolts(adc);
        }
        CellVoltages {
            voltages,
            cells: map.cells(),
        }
    }

    pub fn pack_voltage(self, raw: [u8; 2], cells: usize) -> MilliVolts {
        let sum = 4 * i64::from(u16::from_be_bytes(raw));
        let microvolts = sum * self.gain_uv + cells as i64 * self.offset_uv;
        MilliVolts(div_nearest(microvolts, 1000) as i32)
    }
}

fn adc14(raw: [u8; 2]) -> i64 {
    i64::from(u16::from_be_bytes(raw) & 0x3FFF)
}

pub(crate) fn current(raw: [u8; 2], shunt: MicroOhms) -> MilliAmps {
    // 8.44 µV per LSB; nV divided by µΩ is mA.
    let nanovolts = i64::from(i16::from_be_bytes(raw)) * 8440;
    MilliAmps(div_nearest(nanovolts, i64::from(shunt.get())) as i32)
}

/// A measurement on one of the temperature inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Temperature {
    /// The die temperature, from the nominal characteristic in the datasheet.
    Die(MilliCelsius),
    /// The resistance of the thermistor. Use the data of its manufacturer to
    /// get a temperature. Close to zero if it is shorted.
    Thermistor(Ohms),
    /// The voltage is at or above the pull-up supply: no thermistor connected.
    ThermistorOpen,
}

pub(crate) fn temperature(raw: [u8; 2], source: TemperatureSource) -> Temperature {
    const PULL_UP_OHMS: i64 = 10_000;
    const PULL_UP_UV: i64 = 3_300_000;
    const DIE_25C_UV: i64 = 1_200_000;
    const DIE_UV_PER_KELVIN: i64 = 4_200;

    let microvolts = adc14(raw) * 382;
    match source {
        TemperatureSource::Die => {
            let above_25c = div_nearest((DIE_25C_UV - microvolts) * 1000, DIE_UV_PER_KELVIN);
            Temperature::Die(MilliCelsius(25_000 + above_25c as i32))
        }
        TemperatureSource::Thermistor if microvolts >= PULL_UP_UV => Temperature::ThermistorOpen,
        TemperatureSource::Thermistor => {
            let ohms = div_nearest(PULL_UP_OHMS * microvolts, PULL_UP_UV - microvolts);
            Temperature::Thermistor(Ohms(ohms as u32))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{Bq76920, Bq76940};

    #[test]
    fn calibration_registers() {
        // ADCGAIN<4:0> = 0x0F: bits 4:3 in ADCGAIN1, bits 2:0 in ADCGAIN2.
        assert_eq!(
            Calibration::from_registers(0x04, 0x1E, 0xE0),
            Calibration::from_parts(380, 30)
        );
        assert_eq!(
            Calibration::from_registers(0xFF, 0x80, 0xFF),
            Calibration::from_parts(396, -128)
        );
        // Unused bits do not matter.
        assert_eq!(
            Calibration::from_registers(0xF3, 0xFF, 0x1F),
            Calibration::from_parts(365, -1)
        );
    }

    #[test]
    fn datasheet_cell_voltage_examples() {
        let calibration = Calibration::from_parts(380, 30);
        assert_eq!(calibration.adc_to_millivolts(0x1800), MilliVolts(2365));
        assert_eq!(calibration.adc_to_millivolts(0x1F10), MilliVolts(3052));
    }

    #[test]
    fn shorted_inputs_are_left_out() {
        let calibration = Calibration::from_parts(400, 0);
        let mut raw = [0; 10];
        for (input, adc) in [10_000u16, 10_010, 10_020, 0, 10_040].iter().enumerate() {
            raw[2 * input..][..2].copy_from_slice(&adc.to_be_bytes());
        }
        let map = CellMap::<Bq76920>::standard(4).unwrap();
        let cells = calibration.cell_voltages(&raw, map);
        assert_eq!(
            cells.as_slice(),
            [4000, 4004, 4008, 4016].map(MilliVolts).as_slice()
        );
        assert_eq!(cells.cell(4), Some(MilliVolts(4016)));
        assert_eq!(cells.cell(0), None);
        assert_eq!(cells.cell(5), None);
    }

    #[test]
    fn pack_voltage_includes_the_offset_of_every_cell() {
        let calibration = Calibration::from_parts(380, 30);
        // 15 cells reading 0x1F10, summed and divided by four.
        let raw = (15 * 0x1F10u32 / 4) as u16;
        let cells = CellMap::<Bq76940>::standard(15).unwrap().cells();
        let pack = calibration.pack_voltage(raw.to_be_bytes(), cells);
        assert_eq!(pack, MilliVolts(45_776));
        // Does not overflow at the end of the scale.
        assert_eq!(
            Calibration::from_parts(396, 127).pack_voltage([0xFF; 2], 15),
            MilliVolts(105_712)
        );
    }

    #[test]
    fn datasheet_current_examples() {
        // With 1000 µΩ, mA are µV.
        let shunt = MicroOhms::new(1000).unwrap();
        assert_eq!(current([0x00, 0x01], shunt), MilliAmps(8));
        assert_eq!(current([0x27, 0x10], shunt), MilliAmps(84_400));
        assert_eq!(current([0x7D, 0x00], shunt), MilliAmps(270_080));
        assert_eq!(current([0x83, 0x00], shunt), MilliAmps(-270_080));
        assert_eq!(current([0xC3, 0x50], shunt), MilliAmps(-131_124));
        assert_eq!(current([0xFF, 0xFF], shunt), MilliAmps(-8));
    }

    #[test]
    fn die_temperature() {
        let read = |microvolts: u32| {
            let adc = (microvolts / 382) as u16;
            match temperature(adc.to_be_bytes(), TemperatureSource::Die) {
                Temperature::Die(MilliCelsius(value)) => value,
                other => panic!("{other:?}"),
            }
        };
        assert!((read(1_200_000) - 25_000).abs() < 100);
        // The voltage falls by 4.2 mV per degree.
        assert!((read(1_200_000 - 60 * 4_200) - 85_000).abs() < 100);
        assert!((read(1_200_000 + 65 * 4_200) + 40_000).abs() < 100);
    }

    #[test]
    fn thermistor_resistance() {
        let read = |adc: u16| temperature(adc.to_be_bytes(), TemperatureSource::Thermistor);
        // Half of the 3.3 V supply is across a thermistor of 10 kΩ.
        match read(4319) {
            Temperature::Thermistor(Ohms(ohms)) => assert!(ohms.abs_diff(10_000) < 5, "{ohms}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(read(0), Temperature::Thermistor(Ohms(0)));
        assert!(matches!(read(8638), Temperature::Thermistor(_)));
        assert_eq!(read(8639), Temperature::ThermistorOpen);
        assert_eq!(read(0x3FFF), Temperature::ThermistorOpen);
    }
}
