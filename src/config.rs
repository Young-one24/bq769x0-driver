//! Protection settings and their encoding into registers.

use crate::convert::Calibration;
use crate::registers::*;
use crate::units::{MicroOhms, MilliAmps, MilliVolts, div_nearest};

/// How long a cell must be above the threshold before OV trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum OvervoltageDelay {
    /// 1 second.
    S1 = 0,
    /// 2 seconds.
    S2 = 1,
    /// 4 seconds.
    S4 = 2,
    /// 8 seconds.
    S8 = 3,
}

/// How long a cell must be below the threshold before UV trips. The steps
/// differ from those of [`OvervoltageDelay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum UndervoltageDelay {
    /// 1 second.
    S1 = 0,
    /// 4 seconds.
    S4 = 1,
    /// 8 seconds.
    S8 = 2,
    /// 16 seconds.
    S16 = 3,
}

/// How long the discharge current must be too high before OCD trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum OvercurrentDelay {
    /// 8 milliseconds.
    Ms8 = 0,
    /// 20 milliseconds.
    Ms20 = 1,
    /// 40 milliseconds.
    Ms40 = 2,
    /// 80 milliseconds.
    Ms80 = 3,
    /// 160 milliseconds.
    Ms160 = 4,
    /// 320 milliseconds.
    Ms320 = 5,
    /// 640 milliseconds.
    Ms640 = 6,
    /// 1280 milliseconds.
    Ms1280 = 7,
}

/// How long a short circuit must last before SCD trips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ShortCircuitDelay {
    /// 70 microseconds.
    Us70 = 0,
    /// 100 microseconds.
    Us100 = 1,
    /// 200 microseconds.
    Us200 = 2,
    /// 400 microseconds. The datasheet recommends this only with 1 kΩ cell
    /// input resistors.
    Us400 = 3,
}

/// What the TS1 to TS3 inputs measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum TemperatureSource {
    /// The die temperature of the AFE.
    Die,
    /// External 10 kΩ thermistors.
    Thermistor,
}

/// The settings written by `init`.
///
/// The AFE only supports certain thresholds. The driver picks the nearest one
/// that trips **no later** than requested and reports it in
/// [`EffectiveThresholds`]. There is no `Default`, because no protection
/// setting is safe for every pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// Cell voltage above which charging stops. Roughly 3.15 V to 4.7 V.
    pub overvoltage: MilliVolts,
    /// Delay for `overvoltage`.
    pub overvoltage_delay: OvervoltageDelay,
    /// Cell voltage below which discharging stops. Roughly 1.58 V to 3.1 V.
    pub undervoltage: MilliVolts,
    /// Delay for `undervoltage`.
    pub undervoltage_delay: UndervoltageDelay,
    /// Discharge current, as a positive number, at which OCD trips. 8 mV to
    /// 100 mV across the sense resistor.
    pub overcurrent: MilliAmps,
    /// Delay for `overcurrent`.
    pub overcurrent_delay: OvercurrentDelay,
    /// Discharge current, as a positive number, at which SCD trips. 22 mV to
    /// 200 mV across the sense resistor.
    pub short_circuit: MilliAmps,
    /// Delay for `short_circuit`.
    pub short_circuit_delay: ShortCircuitDelay,
    /// What to measure on the temperature inputs. After a change the AFE may
    /// take two seconds to deliver the new measurement.
    pub temperature_source: TemperatureSource,
}

/// The protection thresholds the AFE actually uses, rounded to the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct EffectiveThresholds {
    /// At most the requested voltage.
    pub overvoltage: MilliVolts,
    /// At least the requested voltage.
    pub undervoltage: MilliVolts,
    /// At most the requested current.
    pub overcurrent: MilliAmps,
    /// At most the requested current.
    pub short_circuit: MilliAmps,
}

/// The AFE cannot provide the requested protection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ConfigError {
    /// The overvoltage threshold is outside the range of this device.
    Overvoltage {
        /// Lowest possible threshold.
        min: MilliVolts,
        /// Highest possible threshold.
        max: MilliVolts,
    },
    /// The undervoltage threshold is outside the range of this device.
    Undervoltage {
        /// Lowest possible threshold.
        min: MilliVolts,
        /// Highest possible threshold.
        max: MilliVolts,
    },
    /// The overcurrent threshold is not between 8 mV and 100 mV across the
    /// sense resistor.
    Overcurrent,
    /// The short circuit threshold is not between 22 mV and 200 mV across the
    /// sense resistor.
    ShortCircuit,
    /// Each current threshold is possible, but not both at once. They share one
    /// range setting: OCD 8 to 50 mV with SCD 22 to 100 mV, or OCD 17 to 100 mV
    /// with SCD 44 to 200 mV.
    IncompatibleCurrentThresholds,
}

pub(crate) const CONFIG_START: u8 = SYS_CTRL1;
pub(crate) const CONFIG_LEN: usize = 8;

/// The values of SYS_CTRL1 (0x04) up to and including CC_CFG (0x0B).
pub(crate) type ConfigRegisters = [u8; CONFIG_LEN];

/// The bits of [`ConfigRegisters`] that keep the value written to them. Leaves
/// out reserved bits, LOAD_PRESENT and the FET bits.
const CONFIG_MASK: ConfigRegisters = [0x1B, 0xE0, 0x9F, 0x7F, 0xF0, 0xFF, 0xFF, CC_CFG_MASK];

/// Returns the address of the first register that differs from `expected`.
pub(crate) fn find_mismatch(expected: &ConfigRegisters, actual: &ConfigRegisters) -> Option<u8> {
    (0..CONFIG_LEN)
        .find(|&i| (expected[i] ^ actual[i]) & CONFIG_MASK[i] != 0)
        .map(|i| CONFIG_START + i as u8)
}

impl Config {
    pub(crate) fn encode(
        &self,
        calibration: Calibration,
        shunt: MicroOhms,
    ) -> Result<(ConfigRegisters, EffectiveThresholds), ConfigError> {
        let (ov_trip, overvoltage) = encode_overvoltage(self.overvoltage, calibration)?;
        let (uv_trip, undervoltage) = encode_undervoltage(self.undervoltage, calibration)?;
        let currents = CurrentThresholds::select(self.overcurrent, self.short_circuit, shunt)?;

        let temp_sel = match self.temperature_source {
            TemperatureSource::Die => 0,
            TemperatureSource::Thermistor => SYS_CTRL1_TEMP_SEL,
        };
        let registers = [
            SYS_CTRL1_ADC_EN | temp_sel,
            SYS_CTRL2_CC_EN, // both FETs off
            currents.rsns | (self.short_circuit_delay as u8) << 3 | currents.scd_code,
            (self.overcurrent_delay as u8) << 4 | currents.ocd_code,
            (self.undervoltage_delay as u8) << 6 | (self.overvoltage_delay as u8) << 4,
            ov_trip,
            uv_trip,
            CC_CFG_REQUIRED,
        ];
        let effective = EffectiveThresholds {
            overvoltage,
            undervoltage,
            overcurrent: currents.overcurrent,
            short_circuit: currents.short_circuit,
        };
        Ok((registers, effective))
    }
}

// The AFE compares 14-bit ADC readings with 10xx_xxxx_xx1000 for OV and
// 01xx_xxxx_xx0000 for UV, where the x bits come from the trip register.
const OV_BASE: i64 = 0x2008;
const UV_BASE: i64 = 0x1000;
const TRIP_STEP: i64 = 16;
const TRIP_MAX: i64 = 0xFF;

/// The attainable range, rounded inwards so that both ends are valid requests.
fn trip_range(base: i64, calibration: Calibration) -> (MilliVolts, MilliVolts) {
    let min = calibration.adc_to_microvolts(base);
    let max = calibration.adc_to_microvolts(base + TRIP_MAX * TRIP_STEP);
    (
        MilliVolts((min + 999).div_euclid(1000) as i32),
        MilliVolts(max.div_euclid(1000) as i32),
    )
}

fn encode_overvoltage(
    requested: MilliVolts,
    calibration: Calibration,
) -> Result<(u8, MilliVolts), ConfigError> {
    // Round down, taking the fixed low bits of the threshold into account.
    let highest_adc = calibration.millivolts_to_adc_floor(requested);
    let code = (highest_adc - OV_BASE).div_euclid(TRIP_STEP);
    if !(0..=TRIP_MAX).contains(&code) {
        let (min, max) = trip_range(OV_BASE, calibration);
        return Err(ConfigError::Overvoltage { min, max });
    }
    let effective = calibration.adc_to_millivolts(OV_BASE + code * TRIP_STEP);
    Ok((code as u8, effective))
}

fn encode_undervoltage(
    requested: MilliVolts,
    calibration: Calibration,
) -> Result<(u8, MilliVolts), ConfigError> {
    // Round up.
    let lowest_adc = calibration.millivolts_to_adc_ceil(requested);
    let code = (lowest_adc - UV_BASE + TRIP_STEP - 1).div_euclid(TRIP_STEP);
    if !(0..=TRIP_MAX).contains(&code) {
        let (min, max) = trip_range(UV_BASE, calibration);
        return Err(ConfigError::Undervoltage { min, max });
    }
    let effective = calibration.adc_to_millivolts(UV_BASE + code * TRIP_STEP);
    Ok((code as u8, effective))
}

// Thresholds across the sense resistor in mV, tables 8-9 and 8-10.
const OCD_LOW: [u8; 16] = [
    8, 11, 14, 17, 19, 22, 25, 28, 31, 33, 36, 39, 42, 44, 47, 50,
];
const OCD_HIGH: [u8; 16] = [
    17, 22, 28, 33, 39, 44, 50, 56, 61, 67, 72, 78, 83, 89, 94, 100,
];
const SCD_LOW: [u8; 8] = [22, 33, 44, 56, 67, 78, 89, 100];
const SCD_HIGH: [u8; 8] = [44, 67, 89, 111, 133, 155, 178, 200];

const NANOVOLTS_PER_MILLIVOLT: i64 = 1_000_000;

struct CurrentThresholds {
    rsns: u8,
    ocd_code: u8,
    scd_code: u8,
    overcurrent: MilliAmps,
    short_circuit: MilliAmps,
}

impl CurrentThresholds {
    fn select(
        overcurrent: MilliAmps,
        short_circuit: MilliAmps,
        shunt: MicroOhms,
    ) -> Result<Self, ConfigError> {
        // mA times µΩ is nV.
        let ocd_nv = i64::from(overcurrent.0) * i64::from(shunt.get());
        let scd_nv = i64::from(short_circuit.0) * i64::from(shunt.get());

        let ocd = [
            highest_step(&OCD_LOW, ocd_nv),
            highest_step(&OCD_HIGH, ocd_nv),
        ];
        let scd = [
            highest_step(&SCD_LOW, scd_nv),
            highest_step(&SCD_HIGH, scd_nv),
        ];
        if ocd == [None, None] {
            return Err(ConfigError::Overcurrent);
        }
        if scd == [None, None] {
            return Err(ConfigError::ShortCircuit);
        }

        let low = ocd[0].zip(scd[0]);
        let high = ocd[1].zip(scd[1]);
        // If both ranges work, take the one that comes closest to the request.
        let use_high = match (low, high) {
            (None, None) => return Err(ConfigError::IncompatibleCurrentThresholds),
            (Some(_), None) => false,
            (None, Some(_)) => true,
            (Some((ocd_low, scd_low)), Some((ocd_high, scd_high))) => {
                (ocd_high.millivolts, scd_high.millivolts)
                    > (ocd_low.millivolts, scd_low.millivolts)
            }
        };
        let (rsns, chosen) = if use_high {
            (PROTECT1_RSNS, high)
        } else {
            (0, low)
        };
        let (ocd, scd) = chosen.ok_or(ConfigError::IncompatibleCurrentThresholds)?;
        Ok(Self {
            rsns,
            ocd_code: ocd.code,
            scd_code: scd.code,
            overcurrent: ocd.current(shunt),
            short_circuit: scd.current(shunt),
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Step {
    code: u8,
    millivolts: u8,
}

impl Step {
    fn current(self, shunt: MicroOhms) -> MilliAmps {
        let nanovolts = i64::from(self.millivolts) * NANOVOLTS_PER_MILLIVOLT;
        MilliAmps(div_nearest(nanovolts, i64::from(shunt.get())) as i32)
    }
}

/// The highest step that is not above the request, if the request is within the
/// range of the table.
fn highest_step(steps: &[u8], requested_nv: i64) -> Option<Step> {
    let nanovolts = |step: u8| i64::from(step) * NANOVOLTS_PER_MILLIVOLT;
    if requested_nv > nanovolts(*steps.last()?) {
        return None;
    }
    let code = steps
        .iter()
        .rposition(|&step| nanovolts(step) <= requested_nv)?;
    Some(Step {
        code: code as u8,
        millivolts: steps[code],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calibration(gain: u16, offset: i8) -> Calibration {
        Calibration::from_parts(gain, offset)
    }

    fn shunt(micro_ohms: u32) -> MicroOhms {
        MicroOhms::new(micro_ohms).unwrap()
    }

    /// The design example of SLUSBK2I section 9.2.
    const EXAMPLE: Config = Config {
        overvoltage: MilliVolts(4300),
        overvoltage_delay: OvervoltageDelay::S2,
        undervoltage: MilliVolts(2500),
        undervoltage_delay: UndervoltageDelay::S4,
        overcurrent: MilliAmps(15_000),
        overcurrent_delay: OvercurrentDelay::Ms320,
        short_circuit: MilliAmps(25_000),
        short_circuit_delay: ShortCircuitDelay::Us100,
        temperature_source: TemperatureSource::Thermistor,
    };

    #[test]
    fn datasheet_design_example() {
        let (registers, effective) = EXAMPLE.encode(calibration(382, 0), shunt(5_000)).unwrap();
        // Two values differ from the datasheet, which would trip later than
        // requested. It truncates UV to 0x99, or 2499.5 mV. And it selects OCD
        // code 0xA (72 mV) in the text but then writes 0xB (78 mV).
        assert_eq!(registers, [0x18, 0x40, 0x8B, 0x5A, 0x50, 0xBF, 0x9A, 0x19]);
        assert_eq!(effective.overcurrent, MilliAmps(14_400));
        assert_eq!(effective.short_circuit, MilliAmps(22_200));
        assert_eq!(effective.overvoltage, MilliVolts(4300));
        assert_eq!(effective.undervoltage, MilliVolts(2506));
    }

    #[test]
    fn delay_codes_match_datasheet_tables() {
        use {OvercurrentDelay as Ocd, OvervoltageDelay as Ov};
        use {ShortCircuitDelay as Scd, UndervoltageDelay as Uv};
        let encode = |config: Config| config.encode(calibration(382, 0), shunt(5_000)).unwrap().0;

        for (code, delay) in (0..).zip([Uv::S1, Uv::S4, Uv::S8, Uv::S16]) {
            let undervoltage_delay = delay;
            let registers = encode(Config {
                undervoltage_delay,
                ..EXAMPLE
            });
            assert_eq!(registers[4], code << 6 | 0x10);
        }
        for (code, delay) in (0..).zip([Ov::S1, Ov::S2, Ov::S4, Ov::S8]) {
            let overvoltage_delay = delay;
            let registers = encode(Config {
                overvoltage_delay,
                ..EXAMPLE
            });
            assert_eq!(registers[4], 0x40 | code << 4);
        }
        for (code, delay) in (0..).zip([Scd::Us70, Scd::Us100, Scd::Us200, Scd::Us400]) {
            let short_circuit_delay = delay;
            let registers = encode(Config {
                short_circuit_delay,
                ..EXAMPLE
            });
            assert_eq!(registers[2], 0x83 | code << 3);
        }
        let ocd = [
            Ocd::Ms8,
            Ocd::Ms20,
            Ocd::Ms40,
            Ocd::Ms80,
            Ocd::Ms160,
            Ocd::Ms320,
            Ocd::Ms640,
            Ocd::Ms1280,
        ];
        for (code, delay) in (0..).zip(ocd) {
            let overcurrent_delay = delay;
            let registers = encode(Config {
                overcurrent_delay,
                ..EXAMPLE
            });
            assert_eq!(registers[3], code << 4 | 0x0A);
        }
    }

    #[test]
    fn overvoltage_accounts_for_the_fixed_low_bits() {
        // Plain truncation gives 0xAF, which trips at 4180 mV.
        let (code, effective) = encode_overvoltage(MilliVolts(4178), calibration(380, 0)).unwrap();
        assert_eq!((code, effective), (0xAE, MilliVolts(4174)));
    }

    #[test]
    fn voltage_thresholds_never_trip_late_nor_a_step_early() {
        for gain in 365..=396 {
            for offset in [-128, -1, 0, 30, 127] {
                let cal = calibration(gain, offset);
                let step = i64::from(gain) * TRIP_STEP;
                let (min, max) = trip_range(OV_BASE, cal);
                for mv in min.0..=max.0 {
                    let (code, effective) = encode_overvoltage(MilliVolts(mv), cal).unwrap();
                    let actual = cal.adc_to_microvolts(OV_BASE + i64::from(code) * TRIP_STEP);
                    let early = i64::from(mv) * 1000 - actual;
                    assert!((0..step).contains(&early), "OV {mv} gain {gain}");
                    assert!(effective.0 <= mv);
                }
                let (min, max) = trip_range(UV_BASE, cal);
                for mv in min.0..=max.0 {
                    let (code, effective) = encode_undervoltage(MilliVolts(mv), cal).unwrap();
                    let actual = cal.adc_to_microvolts(UV_BASE + i64::from(code) * TRIP_STEP);
                    let early = actual - i64::from(mv) * 1000;
                    assert!((0..step).contains(&early), "UV {mv} gain {gain}");
                    assert!(effective.0 >= mv);
                }
            }
        }
    }

    #[test]
    fn voltage_thresholds_out_of_range_are_errors() {
        let cal = calibration(380, 0);
        for mv in [i32::MIN, -1, 0, 3000, 4800, i32::MAX] {
            assert!(matches!(
                encode_overvoltage(MilliVolts(mv), cal),
                Err(ConfigError::Overvoltage { .. })
            ));
        }
        for mv in [i32::MIN, -1, 0, 1500, 3200, i32::MAX] {
            assert!(matches!(
                encode_undervoltage(MilliVolts(mv), cal),
                Err(ConfigError::Undervoltage { .. })
            ));
        }
    }

    fn select(ocd: i32, scd: i32) -> Result<(u8, i32, i32), ConfigError> {
        // With 1 mΩ, amps are millivolts.
        CurrentThresholds::select(MilliAmps(ocd * 1000), MilliAmps(scd * 1000), shunt(1_000))
            .map(|t| (t.rsns, t.overcurrent.0 / 1000, t.short_circuit.0 / 1000))
    }

    #[test]
    fn current_thresholds_round_down() {
        assert_eq!(select(21, 50), Ok((0, 19, 44)));
        assert_eq!(select(8, 22), Ok((0, 8, 22)));
        assert_eq!(select(100, 200), Ok((PROTECT1_RSNS, 100, 200)));
        // Only the high range reaches 150 mV.
        assert_eq!(select(20, 150), Ok((PROTECT1_RSNS, 17, 133)));
    }

    #[test]
    fn closest_range_wins_when_both_fit() {
        // Low range: 28 and 56. High range: 28 and 44.
        assert_eq!(select(29, 60), Ok((0, 28, 56)));
        // Low range: 50 and 89. High range: 50 and 89.
        assert_eq!(select(50, 90), Ok((0, 50, 89)));
    }

    #[test]
    fn unattainable_current_thresholds_are_errors() {
        assert_eq!(select(7, 50), Err(ConfigError::Overcurrent));
        assert_eq!(select(101, 200), Err(ConfigError::Overcurrent));
        assert_eq!(select(-20, 50), Err(ConfigError::Overcurrent));
        assert_eq!(select(20, 21), Err(ConfigError::ShortCircuit));
        assert_eq!(select(20, 201), Err(ConfigError::ShortCircuit));
        assert_eq!(
            select(10, 150),
            Err(ConfigError::IncompatibleCurrentThresholds)
        );
        assert_eq!(
            select(60, 30),
            Err(ConfigError::IncompatibleCurrentThresholds)
        );
    }

    #[test]
    fn verification_ignores_bits_the_afe_changes() {
        let expected = [0x18, 0x40, 0x8B, 0x5A, 0x50, 0xBF, 0x9A, 0x19];
        let mut actual = expected;
        actual[0] |= 0x80; // LOAD_PRESENT
        actual[1] |= 0x03; // FETs on
        assert_eq!(find_mismatch(&expected, &actual), None);
        actual[5] = 0xAC;
        assert_eq!(find_mismatch(&expected, &actual), Some(0x09));
        assert_eq!(find_mismatch(&expected, &[0; 8]), Some(0x04));
    }
}
