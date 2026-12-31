mod common;

use bq769x0_driver::*;
use common::{Afe, Bus, NACK, block_on};

const SHUNT: MicroOhms = MicroOhms::new(5_000).unwrap();

/// The design example of the datasheet, section 9.2.
const CONFIG: Config = Config {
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
const CONFIG_REGISTERS: [u8; 8] = [0x18, 0x40, 0x8B, 0x5A, 0x50, 0xBF, 0x9A, 0x19];

type Driver<M> = Bq769x0<Bus, M>;

fn driver<M: Model>(bus: &Bus, part: PartNumber<M>, cells: usize) -> Driver<M> {
    Bq769x0::new(bus.clone(), part, CellMap::standard(cells).unwrap(), SHUNT)
}

/// A simulated AFE and a driver that has initialized it.
fn ready<M: Model>(part: PartNumber<M>, cells: usize) -> (Bus, Driver<M>) {
    let bus = Bus::new(part);
    let mut bq = driver(&bus, part, cells);
    bq.init(&CONFIG).unwrap();
    bus.afe().writes.clear();
    (bus, bq)
}

#[test]
fn init_configures_every_part() {
    fn check<M: Model>(part: PartNumber<M>) {
        let bus = Bus::new(part);
        let report = driver(&bus, part, M::MIN_CELLS).init(&CONFIG).unwrap();
        assert_eq!(bus.afe().registers[0x04..=0x0B], CONFIG_REGISTERS);
        assert_eq!(report.start, Start::Cold);
        assert_eq!(report.faults, FaultFlags::NONE);
        assert_eq!(report.thresholds.overcurrent, MilliAmps(14_400));
    }
    check(BQ7692000);
    check(BQ7692001);
    check(BQ7692002);
    check(BQ7692003);
    check(BQ7692006);
    check(BQ7693000);
    check(BQ7693001);
    check(BQ7693002);
    check(BQ7693003);
    check(BQ7693006);
    check(BQ7693007);
    check(BQ7694000);
    check(BQ7694001);
    check(BQ7694002);
    check(BQ7694003);
    check(BQ7694006);
}

#[test]
fn wrong_crc_setting_is_detected() {
    // The host expects CRCs that the part does not send.
    let bus = Bus::new(BQ7694000);
    bus.afe().strict = false;
    let result = driver(&bus, BQ7694003, 15).init(&CONFIG);
    assert_eq!(result, Err(Error::Crc));
    assert!(bus.afe().writes.is_empty());
}

#[test]
fn init_reports_faults_without_clearing_them() {
    let bus = Bus::new(BQ7694003);
    bus.afe().trip(0x20);
    let mut bq = driver(&bus, BQ7694003, 15);
    let report = bq.init(&CONFIG).unwrap();
    assert_eq!(report.start, Start::Cold);
    assert_eq!(report.faults, FaultFlags::DEVICE_NOT_READY);
    let status = bq.read_status().unwrap();
    assert_eq!(status.faults, FaultFlags::DEVICE_NOT_READY);
    assert!(bus.afe().writes.iter().all(|&(reg, _)| reg != 0x00));
}

#[test]
fn host_restart_is_a_warm_start_and_turns_the_fets_off_first() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    bq.set_fets(Fets::ON).unwrap();
    bus.afe().trip(0x02);
    assert_eq!(bus.afe().registers[0x05], 0x41);
    bus.afe().writes.clear();

    let report = driver(&bus, BQ7694003, 15).init(&CONFIG).unwrap();
    assert_eq!(report.start, Start::Warm);
    assert_eq!(report.faults, FaultFlags::SHORT_CIRCUIT);
    assert_eq!(bus.afe().writes[0], (0x05, 0x40));
    assert_eq!(bus.afe().registers[0x05], 0x40);
}

#[test]
fn impossible_config_changes_nothing() {
    let (bus, mut bq) = ready(BQ7692003, 5);
    bq.set_fets(Fets::ON).unwrap();
    bus.afe().writes.clear();
    let impossible = Config {
        overvoltage: MilliVolts(5000),
        ..CONFIG
    };
    assert!(matches!(
        bq.init(&impossible),
        Err(Error::Config(ConfigError::Overvoltage { .. }))
    ));
    assert!(bus.afe().writes.is_empty());
    // The driver keeps working with the previous configuration.
    bq.verify_config().unwrap();
    assert_eq!(bq.read_fets().unwrap(), Fets::ON);
}

#[test]
fn init_detects_a_register_that_does_not_take_its_value() {
    for register in [0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B] {
        let bus = Bus::new(BQ7693003);
        bus.afe().stuck_register = Some(register);
        let mut bq = driver(&bus, BQ7693003, 10);
        assert_eq!(bq.init(&CONFIG), Err(Error::ConfigMismatch { register }));
        assert_eq!(bq.set_fets(Fets::ON), Err(Error::NotInitialized));
    }
}

#[test]
fn init_fails_cleanly_whichever_transfer_fails() {
    let (bus, _) = ready(BQ7694003, 15);
    let transfers = bus.afe().transactions;
    assert!(transfers > 5);

    for failing in 0..transfers {
        let bus = Bus::new(BQ7694003);
        bus.afe().fail_at = Some(failing);
        let mut bq = driver(&bus, BQ7694003, 15);
        assert_eq!(bq.init(&CONFIG), Err(Error::I2c(NACK)));
        assert_eq!(bq.read_cell_voltages(), Err(Error::NotInitialized));
        bq.init(&CONFIG).unwrap();
        bq.read_cell_voltages().unwrap();
    }
}

#[test]
fn an_interrupted_second_init_invalidates_the_first() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    let transfers = bus.afe().transactions;
    for failing in 0..transfers {
        bq.init(&CONFIG).unwrap();
        let writes = bus.afe().writes.len();
        let next = bus.afe().transactions;
        bus.afe().fail_at = Some(next + failing);
        assert_eq!(bq.init(&CONFIG), Err(Error::I2c(NACK)));

        // Only failures before the first write leave the old configuration.
        // A failed first write may have reached the AFE.
        let reads_before_first_write = 4;
        let usable = bq.set_fets(Fets::ON).is_ok();
        assert_eq!(usable, failing < reads_before_first_write);
        if usable {
            assert_eq!(bus.afe().writes.len(), writes + 1);
        }
    }
}

#[test]
fn only_status_and_fets_off_work_before_init() {
    let bus = Bus::new(BQ7694003);
    let mut bq = driver(&bus, BQ7694003, 15);
    assert_eq!(bq.read_cell_voltages(), Err(Error::NotInitialized));
    assert_eq!(bq.read_pack_voltage(), Err(Error::NotInitialized));
    assert_eq!(bq.read_current(), Err(Error::NotInitialized));
    assert_eq!(bq.read_temperature(Ts1), Err(Error::NotInitialized));
    assert_eq!(bq.set_balancing(&[]), Err(Error::NotInitialized));
    assert_eq!(bq.verify_config(), Err(Error::NotInitialized));
    let discharge = Fets {
        charge: false,
        discharge: true,
    };
    assert_eq!(bq.set_fets(discharge), Err(Error::NotInitialized));
    assert_eq!(bus.afe().transactions, 0);

    bq.set_fets(Fets::OFF).unwrap();
    bq.read_status().unwrap();
    bq.read_fets().unwrap();
    bus.afe().writes.clear();
    bq.clear_faults(FaultFlags::ALL).unwrap();
    // Bit 6 is reserved, and bit 7 is not a fault.
    assert_eq!(bus.afe().writes, [(0x00, 0x3F)]);
}

#[test]
fn losing_the_configuration_requires_init() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    bq.verify_config().unwrap();

    // The AFE lost power and was booted again.
    *bus.afe() = Afe::new(BQ7694003);
    assert_eq!(
        bq.verify_config(),
        Err(Error::ConfigMismatch { register: 0x04 })
    );
    assert_eq!(bq.set_fets(Fets::ON), Err(Error::NotInitialized));

    assert_eq!(bq.init(&CONFIG).unwrap().start, Start::Cold);
    bq.set_fets(Fets::ON).unwrap();
}

#[test]
fn a_failed_verify_transfer_does_not_require_init() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    let next = bus.afe().transactions;
    bus.afe().fail_at = Some(next);
    assert_eq!(bq.verify_config(), Err(Error::I2c(NACK)));
    bq.verify_config().unwrap();
}

#[test]
fn clearing_faults_writes_only_those_bits() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    bus.afe().trip(0x8A);
    let status = bq.read_status().unwrap();
    assert!(status.current_ready);
    assert_eq!(
        status.faults,
        FaultFlags::SHORT_CIRCUIT | FaultFlags::UNDERVOLTAGE
    );

    bq.clear_faults(FaultFlags::UNDERVOLTAGE).unwrap();
    let status = bq.read_status().unwrap();
    assert!(status.current_ready);
    assert_eq!(status.faults, FaultFlags::SHORT_CIRCUIT);

    bq.clear_current_ready().unwrap();
    let status = bq.read_status().unwrap();
    assert!(!status.current_ready);
    assert_eq!(status.faults, FaultFlags::SHORT_CIRCUIT);
    assert_eq!(bus.afe().writes, [(0x00, 0x08), (0x00, 0x80)]);
}

#[test]
fn fets_are_written_without_reading_first() {
    for (charge, discharge, register) in [
        (false, false, 0x40),
        (true, false, 0x41),
        (false, true, 0x42),
        (true, true, 0x43),
    ] {
        let (bus, mut bq) = ready(BQ7692003, 5);
        let before = bus.afe().transactions;
        let fets = Fets { charge, discharge };
        bq.set_fets(fets).unwrap();
        assert_eq!(bus.afe().transactions, before + 1);
        assert_eq!(bus.afe().writes, [(0x05, register)]);
        assert_eq!(bq.read_fets().unwrap(), fets);
        // The FET bits are not part of the configuration.
        bq.verify_config().unwrap();
    }
}

#[test]
fn measurements_of_a_partly_populated_pack() {
    let (bus, mut bq) = ready(BQ7694003, 13);
    for input in 0..15u8 {
        // The datasheet shorts VC9 and VC14 for 13 cells.
        let shorted = input == 8 || input == 13;
        let adc = if shorted {
            0
        } else {
            10_000 + 10 * u16::from(input)
        };
        bus.afe().set_word(0x0C + 2 * input, adc);
    }
    bus.afe().set_word(0x2A, 32_500);
    bus.afe().set_word(0x2C, 4319);
    bus.afe().set_word(0x30, 0x3FFF);
    bus.afe().set_word(0x32, (-1000i16) as u16);

    let cells = bq.read_cell_voltages().unwrap();
    assert_eq!(cells.as_slice().len(), 13);
    assert_eq!(cells.cell(8), Some(MilliVolts(3847))); // VC8
    assert_eq!(cells.cell(9), Some(MilliVolts(3854))); // VC10
    assert_eq!(cells.cell(13), Some(MilliVolts(3873))); // VC15
    assert_eq!(bq.read_pack_voltage().unwrap(), MilliVolts(49_660));
    // -1000 * 8.44 µV / 5 mΩ
    assert_eq!(bq.read_current().unwrap(), MilliAmps(-1688));
    assert!(matches!(
        bq.read_temperature(Ts1).unwrap(),
        Temperature::Thermistor(Ohms(9_990..=10_010))
    ));
    assert_eq!(
        bq.read_temperature(Ts2).unwrap(),
        Temperature::Thermistor(Ohms(0))
    );
    assert_eq!(
        bq.read_temperature(Ts3).unwrap(),
        Temperature::ThermistorOpen
    );
}

#[test]
fn die_temperature_follows_the_configured_source() {
    let bus = Bus::new(BQ7692000);
    bus.afe().set_word(0x2C, 3141); // 1.2 V
    let mut bq = driver(&bus, BQ7692000, 4);
    let config = Config {
        temperature_source: TemperatureSource::Die,
        ..CONFIG
    };
    bq.init(&config).unwrap();
    assert_eq!(bus.afe().registers[0x04], 0x10);
    let Temperature::Die(MilliCelsius(temperature)) = bq.read_temperature(Ts1).unwrap() else {
        panic!("not a die temperature");
    };
    assert!((24_900..25_100).contains(&temperature));
}

#[test]
fn any_corrupted_bit_in_a_block_read_is_an_error() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    for bit in 0..60 * 8 {
        bus.afe().flip_read_bit = Some(bit);
        assert_eq!(bq.read_cell_voltages(), Err(Error::Crc));
        bq.read_cell_voltages().unwrap();
    }
}

#[test]
fn balancing_writes_the_registers_the_model_has() {
    let (bus, mut bq) = ready(BQ7694003, 15);
    bq.set_balancing(&[1, 8, 15]).unwrap();
    assert_eq!(
        bq.set_balancing(&[1, 2]),
        Err(Error::Balancing(BalancingError::AdjacentCells(1, 2)))
    );
    assert_eq!(bus.afe().registers[0x01..=0x03], [1, 0b00100, 0b10000]);
    bq.set_balancing(&[]).unwrap();
    assert_eq!(bus.afe().registers[0x01..=0x03], [0, 0, 0]);

    // The simulated BQ76920 panics on access to CELLBAL2.
    let (bus, mut bq) = ready(BQ7692003, 4);
    bq.set_balancing(&[4]).unwrap();
    assert_eq!(
        bq.set_balancing(&[5]),
        Err(Error::Balancing(BalancingError::NoSuchCell(5)))
    );
    assert_eq!(bus.afe().registers[0x01], 0b10000);
}

#[test]
fn ship_mode_turns_the_fets_off_and_requires_init() {
    let (bus, mut bq) = ready(BQ7693003, 6);
    bq.set_fets(Fets::ON).unwrap();
    bus.afe().writes.clear();
    bq.enter_ship_mode().unwrap();
    assert!(bus.afe().ship_mode);
    assert_eq!(
        bus.afe().writes,
        [(0x05, 0x40), (0x04, 0x10), (0x04, 0x11), (0x04, 0x12)]
    );
    assert_eq!(bq.read_current(), Err(Error::NotInitialized));
    assert_eq!(bq.read_status(), Err(Error::I2c(NACK)));

    // Waking up resets the registers.
    *bus.afe() = Afe::new(BQ7693003);
    assert_eq!(bq.init(&CONFIG).unwrap().start, Start::Cold);
}

#[test]
fn blocking_and_async_drivers_do_the_same() {
    let cells = CellMap::standard(15).unwrap();
    let prepare = || {
        let bus = Bus::new(BQ7694003);
        bus.afe().trip(0x88);
        bus.afe().set_word(0x0C, 9000);
        bus.afe().set_word(0x32, 500);
        bus
    };

    let blocking = prepare();
    let mut bq = Bq769x0::new(blocking.clone(), BQ7694003, cells, SHUNT);
    let blocking_results = (
        bq.init(&CONFIG),
        bq.clear_faults(FaultFlags::UNDERVOLTAGE),
        bq.set_fets(Fets::ON),
        bq.read_cell_voltages(),
        bq.read_pack_voltage(),
        bq.read_current(),
        bq.clear_current_ready(),
        bq.read_temperature(Ts3),
        bq.set_balancing(&[2, 4]),
        (bq.verify_config(), bq.read_status(), bq.read_fets()),
        bq.enter_ship_mode(),
    );

    let asynchronous = prepare();
    let mut bq = Bq769x0Async::new(asynchronous.clone(), BQ7694003, cells, SHUNT);
    let async_results = block_on(async {
        (
            bq.init(&CONFIG).await,
            bq.clear_faults(FaultFlags::UNDERVOLTAGE).await,
            bq.set_fets(Fets::ON).await,
            bq.read_cell_voltages().await,
            bq.read_pack_voltage().await,
            bq.read_current().await,
            bq.clear_current_ready().await,
            bq.read_temperature(Ts3).await,
            bq.set_balancing(&[2, 4]).await,
            (
                bq.verify_config().await,
                bq.read_status().await,
                bq.read_fets().await,
            ),
            bq.enter_ship_mode().await,
        )
    });

    assert!(blocking_results.0.is_ok() && blocking_results.10.is_ok());
    assert_eq!(blocking_results, async_results);
    assert_eq!(blocking.afe().writes, asynchronous.afe().writes);
    assert_eq!(blocking.afe().transactions, asynchronous.afe().transactions);
}
