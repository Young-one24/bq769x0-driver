//! The two driver types. Everything that does not touch the bus lives in the
//! other modules; the macro only exists to write each transfer once.

use crate::cells::{CellMap, CellVoltages};
use crate::channel::TemperatureInput;
use crate::config::{
    CONFIG_LEN, CONFIG_START, Config, ConfigRegisters, EffectiveThresholds, TemperatureSource,
    find_mismatch,
};
use crate::convert::{self, Calibration, Temperature};
use crate::error::Error;
use crate::frame::{self, MAX_DATA, MAX_READ_FRAME};
use crate::part::{Model, PartNumber};
use crate::registers::*;
use crate::status::{FaultFlags, Fets, Status};
use crate::units::{MicroOhms, MilliAmps, MilliVolts};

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
struct State {
    calibration: Calibration,
    registers: ConfigRegisters,
    temperature_source: TemperatureSource,
}

macro_rules! driver {
    (
        $(#[$meta:meta])*
        $name:ident, $i2c:path, [$($async:tt)?], [$($await:tt)*]
    ) => {
        $(#[$meta])*
        #[derive(Debug)]
        pub struct $name<I2C, M> {
            i2c: I2C,
            part: PartNumber<M>,
            cells: CellMap<M>,
            shunt: MicroOhms,
            state: Option<State>,
        }

        impl<I2C: $i2c, M: Model> $name<I2C, M> {
            /// Creates a driver without accessing the bus. Call
            /// [`init`](Self::init) before anything else.
            pub fn new(
                i2c: I2C,
                part: PartNumber<M>,
                cells: CellMap<M>,
                shunt: MicroOhms,
            ) -> Self {
                Self { i2c, part, cells, shunt, state: None }
            }

            /// Returns the bus.
            pub fn release(self) -> I2C {
                self.i2c
            }

            /// Turns both FETs off, writes the configuration and reads it back.
            ///
            /// Also call this whenever the AFE lost its configuration, because
            /// it was in SHIP mode or without power. After waking the AFE, wait
            /// 10 ms before calling this.
            ///
            /// Latched faults are reported but **not cleared**. On a
            /// [cold start](Start::Cold) they may be artifacts, and more may
            /// appear shortly after. Wait a few seconds, clear the faults that
            /// are set by then, and wait again for longer than the configured
            /// delays. Faults that return are real.
            ///
            /// If `config` cannot be met, this returns [`Error::Config`] before
            /// writing anything, and the previous configuration stays in use.
            pub $($async)? fn init(
                &mut self,
                config: &Config,
            ) -> Result<InitReport, Error<I2C::Error>> {
                let [gain1, offset] = self.read(ADCGAIN1)$($await)*?;
                let [gain2] = self.read(ADCGAIN2)$($await)*?;
                let calibration = Calibration::from_registers(gain1, offset, gain2);
                let (registers, thresholds) =
                    config.encode(calibration, self.shunt).map_err(Error::Config)?;

                let [cc_cfg] = self.read(CC_CFG)$($await)*?;
                let start = if cc_cfg & CC_CFG_MASK == CC_CFG_REQUIRED {
                    Start::Warm
                } else {
                    Start::Cold
                };
                let faults = self.read_status()$($await)*?.faults;

                // From here on the old configuration is gone, even if a
                // transfer fails or the future is dropped.
                self.state = None;
                // The FETs go off before any protection setting changes. CC_CFG
                // comes last, so an interrupted write still counts as cold.
                self.write(SYS_CTRL2, &[Fets::OFF.to_register()])$($await)*?;
                self.write(CONFIG_START, &registers)$($await)*?;
                let actual: [u8; CONFIG_LEN] = self.read(CONFIG_START)$($await)*?;
                if let Some(register) = find_mismatch(&registers, &actual) {
                    return Err(Error::ConfigMismatch { register });
                }

                self.state = Some(State {
                    calibration,
                    registers,
                    temperature_source: config.temperature_source,
                });
                Ok(InitReport { start, faults, thresholds })
            }

            /// Checks that the AFE still has the configuration from
            /// [`init`](Self::init).
            ///
            /// The AFE loses it when its supply drops, without any other sign.
            /// Then this returns [`Error::ConfigMismatch`], and the driver
            /// refuses to work until the next `init`.
            pub $($async)? fn verify_config(&mut self) -> Result<(), Error<I2C::Error>> {
                let expected = self.state()?.registers;
                let actual: [u8; CONFIG_LEN] = self.read(CONFIG_START)$($await)*?;
                match find_mismatch(&expected, &actual) {
                    None => Ok(()),
                    Some(register) => {
                        self.state = None;
                        Err(Error::ConfigMismatch { register })
                    }
                }
            }

            /// Reads the latched faults and whether a new current reading is
            /// available. Works without `init`.
            pub $($async)? fn read_status(&mut self) -> Result<Status, Error<I2C::Error>> {
                let [sys_stat] = self.read(SYS_STAT)$($await)*?;
                Ok(Status::from_register(sys_stat))
            }

            /// Clears exactly the given faults. Works without `init`.
            ///
            /// This does not turn a FET back on; do that afterwards with
            /// [`set_fets`](Self::set_fets). If the cause persists, the AFE sets
            /// the flag again.
            pub $($async)? fn clear_faults(
                &mut self,
                faults: FaultFlags,
            ) -> Result<(), Error<I2C::Error>> {
                self.write(SYS_STAT, &[faults.bits()])$($await)*
            }

            /// Clears [`Status::current_ready`]. Works without `init`.
            pub $($async)? fn clear_current_ready(&mut self) -> Result<(), Error<I2C::Error>> {
                self.write(SYS_STAT, &[SYS_STAT_CC_READY])$($await)*
            }

            /// Switches both FETs.
            ///
            /// The AFE turns FETs off by itself when a fault occurs, and never
            /// turns them on. To recover, clear the fault first and then call
            /// this. The driver does not check for faults: read the status
            /// before turning a FET on.
            ///
            /// Turning both off works without `init`.
            pub $($async)? fn set_fets(&mut self, fets: Fets) -> Result<(), Error<I2C::Error>> {
                if fets != Fets::OFF {
                    self.state()?;
                }
                self.write(SYS_CTRL2, &[fets.to_register()])$($await)*
            }

            /// Reads the actual state of the FETs. Works without `init`.
            pub $($async)? fn read_fets(&mut self) -> Result<Fets, Error<I2C::Error>> {
                let [sys_ctrl2] = self.read(SYS_CTRL2)$($await)*?;
                Ok(Fets::from_register(sys_ctrl2))
            }

            /// Reads the voltage of every cell.
            ///
            /// After waking the AFE, the first readings take 250 ms (BQ76920),
            /// 400 ms (BQ76930) or 800 ms (BQ76940).
            pub $($async)? fn read_cell_voltages(
                &mut self,
            ) -> Result<CellVoltages, Error<I2C::Error>> {
                let calibration = self.state()?.calibration;
                let mut raw = [0; MAX_DATA];
                let raw = &mut raw[..2 * M::CELL_INPUTS];
                self.read_into(VC1_HI, raw)$($await)*?;
                Ok(calibration.cell_voltages(raw, self.cells))
            }

            /// Reads the pack voltage, which the AFE adds up from its cell
            /// readings.
            pub $($async)? fn read_pack_voltage(
                &mut self,
            ) -> Result<MilliVolts, Error<I2C::Error>> {
                let calibration = self.state()?.calibration;
                let raw = self.read(BAT_HI)$($await)*?;
                Ok(calibration.pack_voltage(raw, self.cells.cells()))
            }

            /// Reads the average current of the last complete 250 ms period.
            /// Positive is charging.
            pub $($async)? fn read_current(&mut self) -> Result<MilliAmps, Error<I2C::Error>> {
                self.state()?;
                let raw = self.read(CC_HI)$($await)*?;
                Ok(convert::current(raw, self.shunt))
            }

            /// Reads a temperature input: [`Ts1`](crate::Ts1),
            /// [`Ts2`](crate::Ts2) or [`Ts3`](crate::Ts3).
            ///
            /// The AFE updates it every 2 seconds. For that long after `init`,
            /// the reading may still come from the other
            /// [`TemperatureSource`].
            pub $($async)? fn read_temperature<T: TemperatureInput<M>>(
                &mut self,
                _input: T,
            ) -> Result<Temperature, Error<I2C::Error>> {
                let source = self.state()?.temperature_source;
                let raw = self.read(T::REGISTER)$($await)*?;
                Ok(convert::temperature(raw, source))
            }

            /// Balances exactly these cells, numbered from 1, and stops
            /// balancing all others. An empty slice stops balancing.
            ///
            /// Adjacent cells are rejected, see
            /// [`BalancingError`](crate::BalancingError). The AFE keeps
            /// balancing until told otherwise, except that
            /// [`FaultFlags::DEVICE_NOT_READY`] stops it.
            pub $($async)? fn set_balancing(
                &mut self,
                cells: &[u8],
            ) -> Result<(), Error<I2C::Error>> {
                self.state()?;
                let registers = self.cells.encode_balancing(cells).map_err(Error::Balancing)?;
                self.write(CELLBAL1, &registers[..M::CELL_INPUTS / 5])$($await)*
            }

            /// Turns both FETs off and puts the AFE into SHIP mode, where it
            /// uses the least power and does not respond on the bus.
            ///
            /// To wake it, drive TS1 above 1 V for more than 2 ms, starting
            /// from a low level because the AFE needs a rising edge. Then
            /// release TS1, wait 10 ms and call [`init`](Self::init).
            pub $($async)? fn enter_ship_mode(&mut self) -> Result<(), Error<I2C::Error>> {
                self.state = None;
                self.write(SYS_CTRL2, &[Fets::OFF.to_register()])$($await)*?;
                // Keep the ADC on: if the sequence fails, OV and UV still work.
                self.write(SYS_CTRL1, &[SYS_CTRL1_ADC_EN])$($await)*?;
                self.write(SYS_CTRL1, &[SYS_CTRL1_ADC_EN | SYS_CTRL1_SHUT_B])$($await)*?;
                self.write(SYS_CTRL1, &[SYS_CTRL1_ADC_EN | SYS_CTRL1_SHUT_A])$($await)*
            }

            fn state(&self) -> Result<State, Error<I2C::Error>> {
                self.state.ok_or(Error::NotInitialized)
            }

            $($async)? fn read<const N: usize>(
                &mut self,
                register: u8,
            ) -> Result<[u8; N], Error<I2C::Error>> {
                let mut data = [0; N];
                self.read_into(register, &mut data)$($await)*?;
                Ok(data)
            }

            $($async)? fn read_into(
                &mut self,
                register: u8,
                data: &mut [u8],
            ) -> Result<(), Error<I2C::Error>> {
                let PartNumber { address, crc, .. } = self.part;
                let mut frame = [0; MAX_READ_FRAME];
                let frame = &mut frame[..frame::read_frame_len(crc, data.len())];
                self.i2c
                    .write_read(address, &[register], frame)$($await)*
                    .map_err(Error::I2c)?;
                frame::decode_read(address, crc, frame, data).map_err(|_| Error::Crc)
            }

            $($async)? fn write(
                &mut self,
                register: u8,
                data: &[u8],
            ) -> Result<(), Error<I2C::Error>> {
                let PartNumber { address, crc, .. } = self.part;
                let (frame, len) = frame::encode_write(address, crc, register, data);
                self.i2c.write(address, &frame[..len])$($await)*.map_err(Error::I2c)
            }
        }
    };
}

driver! {
    /// Blocking driver for the BQ76920, BQ76930 and BQ76940.
    Bq769x0, embedded_hal::i2c::I2c, [], []
}

driver! {
    /// Async driver for the BQ76920, BQ76930 and BQ76940.
    ///
    /// The methods are the same as those of the blocking
    /// [`Bq769x0`]. Do not drop a future before it completes: like after an
    /// error, the registers may or may not have been written.
    Bq769x0Async, embedded_hal_async::i2c::I2c, [async], [.await]
}
