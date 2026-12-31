//! The blocking and the async driver are written separately. These tests check
//! that they access the bus in the same way and return the same results.

#![cfg(all(feature = "blocking", feature = "async"))]

mod common;

use bq769x0_driver::*;
use common::{Bus, block_on};

const SHUNT: MicroOhms = MicroOhms::new(5_000).unwrap();
const CONFIG: Config = Config {
    overvoltage: MilliVolts(4200),
    overvoltage_delay: OvervoltageDelay::S2,
    undervoltage: MilliVolts(2800),
    undervoltage_delay: UndervoltageDelay::S4,
    overcurrent: MilliAmps(15_000),
    overcurrent_delay: OvercurrentDelay::Ms320,
    short_circuit: MilliAmps(25_000),
    short_circuit_delay: ShortCircuitDelay::Us100,
    temperature_source: TemperatureSource::Thermistor,
};
const IMPOSSIBLE: Config = Config {
    overvoltage: MilliVolts(5000),
    ..CONFIG
};

/// Calls every method, before and after `init`, and returns all results. Keep in
/// step with [`run_async`].
fn run_blocking<M: Model>(bus: &Bus, part: PartNumber<M>) -> Vec<String>
where
    Ts3: TemperatureInput<M>,
{
    let cells = CellMap::standard(M::MIN_CELLS).unwrap();
    let mut bq = Bq769x0::new(bus.clone(), part, cells, SHUNT);
    let mut log = Vec::new();
    log.push(format!("{:?}", bq.read_cell_voltages()));
    log.push(format!("{:?}", bq.read_pack_voltage()));
    log.push(format!("{:?}", bq.read_current()));
    log.push(format!("{:?}", bq.read_temperature(Ts1)));
    log.push(format!("{:?}", bq.set_balancing(&[1])));
    log.push(format!("{:?}", bq.verify_config()));
    log.push(format!("{:?}", bq.set_fets(Fets::ON)));
    log.push(format!("{:?}", bq.set_fets(Fets::OFF)));
    log.push(format!("{:?}", bq.read_status()));
    log.push(format!("{:?}", bq.init(&CONFIG)));
    log.push(format!("{:?}", bq.clear_faults(FaultFlags::UNDERVOLTAGE)));
    log.push(format!("{:?}", bq.set_fets(Fets::ON)));
    log.push(format!("{:?}", bq.read_fets()));
    log.push(format!("{:?}", bq.read_cell_voltages()));
    log.push(format!("{:?}", bq.read_pack_voltage()));
    log.push(format!("{:?}", bq.read_current()));
    log.push(format!("{:?}", bq.clear_current_ready()));
    log.push(format!("{:?}", bq.read_status()));
    log.push(format!("{:?}", bq.read_temperature(Ts1)));
    log.push(format!("{:?}", bq.read_temperature(Ts3)));
    log.push(format!("{:?}", bq.set_balancing(&[2, 4])));
    log.push(format!("{:?}", bq.set_balancing(&[2, 3])));
    log.push(format!("{:?}", bq.verify_config()));
    log.push(format!("{:?}", bq.set_fets(Fets::ON)));
    log.push(format!("{:?}", bq.init(&IMPOSSIBLE)));
    log.push(format!("{:?}", bq.read_current()));
    log.push(format!("{:?}", bq.init(&CONFIG)));
    log.push(format!("{:?}", bq.set_fets(Fets::ON)));
    log.push(format!("{:?}", bq.enter_ship_mode()));
    log.push(format!("{:?}", bq.verify_config()));
    log.push(format!("{:?}", bq.set_fets(Fets::OFF)));
    log.push(format!("{:?}", bq.set_fets(Fets::ON)));
    log
}

fn run_async<M: Model>(bus: &Bus, part: PartNumber<M>) -> Vec<String>
where
    Ts3: TemperatureInput<M>,
{
    let cells = CellMap::standard(M::MIN_CELLS).unwrap();
    let mut bq = Bq769x0Async::new(bus.clone(), part, cells, SHUNT);
    let mut log = Vec::new();
    block_on(async {
        log.push(format!("{:?}", bq.read_cell_voltages().await));
        log.push(format!("{:?}", bq.read_pack_voltage().await));
        log.push(format!("{:?}", bq.read_current().await));
        log.push(format!("{:?}", bq.read_temperature(Ts1).await));
        log.push(format!("{:?}", bq.set_balancing(&[1]).await));
        log.push(format!("{:?}", bq.verify_config().await));
        log.push(format!("{:?}", bq.set_fets(Fets::ON).await));
        log.push(format!("{:?}", bq.set_fets(Fets::OFF).await));
        log.push(format!("{:?}", bq.read_status().await));
        log.push(format!("{:?}", bq.init(&CONFIG).await));
        log.push(format!(
            "{:?}",
            bq.clear_faults(FaultFlags::UNDERVOLTAGE).await
        ));
        log.push(format!("{:?}", bq.set_fets(Fets::ON).await));
        log.push(format!("{:?}", bq.read_fets().await));
        log.push(format!("{:?}", bq.read_cell_voltages().await));
        log.push(format!("{:?}", bq.read_pack_voltage().await));
        log.push(format!("{:?}", bq.read_current().await));
        log.push(format!("{:?}", bq.clear_current_ready().await));
        log.push(format!("{:?}", bq.read_status().await));
        log.push(format!("{:?}", bq.read_temperature(Ts1).await));
        log.push(format!("{:?}", bq.read_temperature(Ts3).await));
        log.push(format!("{:?}", bq.set_balancing(&[2, 4]).await));
        log.push(format!("{:?}", bq.set_balancing(&[2, 3]).await));
        log.push(format!("{:?}", bq.verify_config().await));
        log.push(format!("{:?}", bq.set_fets(Fets::ON).await));
        log.push(format!("{:?}", bq.init(&IMPOSSIBLE).await));
        log.push(format!("{:?}", bq.read_current().await));
        log.push(format!("{:?}", bq.init(&CONFIG).await));
        log.push(format!("{:?}", bq.set_fets(Fets::ON).await));
        log.push(format!("{:?}", bq.enter_ship_mode().await));
        log.push(format!("{:?}", bq.verify_config().await));
        log.push(format!("{:?}", bq.set_fets(Fets::OFF).await));
        log.push(format!("{:?}", bq.set_fets(Fets::ON).await));
    });
    log
}

/// Runs both drivers on identical devices, compares them and returns the number
/// of transactions.
fn compare<M: Model>(part: PartNumber<M>, prepare: impl Fn(&Bus)) -> usize
where
    Ts3: TemperatureInput<M>,
{
    let [blocking, asynchronous] = [Bus::new(part), Bus::new(part)];
    for bus in [&blocking, &asynchronous] {
        bus.afe().trip(0x88);
        bus.afe().set_word(0x0C, 9000);
        bus.afe().set_word(0x2A, 32_500);
        bus.afe().set_word(0x2C, 4319);
        bus.afe().set_word(0x32, 500);
        prepare(bus);
    }
    assert_eq!(
        run_blocking(&blocking, part),
        run_async(&asynchronous, part)
    );
    let (blocking, asynchronous) = (blocking.afe(), asynchronous.afe());
    assert_eq!(blocking.transfers, asynchronous.transfers);
    blocking.transactions
}

#[test]
fn same_without_errors() {
    compare(BQ7694003, |_| {});
    compare(BQ7694002, |_| {});
    compare(BQ7694006, |_| {});
}

#[test]
fn same_whichever_transfer_fails() {
    let transactions = compare(BQ7694003, |_| {});
    assert!(transactions > 30);
    for failing in 0..transactions {
        compare(BQ7694003, |bus| bus.afe().fail_at = Some(failing));
    }
}

#[test]
fn same_whenever_the_afe_loses_its_configuration() {
    let transactions = compare(BQ7694003, |_| {});
    for reset in 0..transactions {
        compare(BQ7694003, |bus| bus.afe().reset_at = Some(reset));
    }
}

#[test]
fn same_if_a_read_is_corrupted() {
    compare(BQ7694003, |bus| bus.afe().flip_read_bit = Some(0));
}

#[test]
fn same_if_a_register_does_not_take_its_value() {
    for register in 0x04..=0x0B {
        compare(BQ7694003, |bus| bus.afe().stuck_register = Some(register));
    }
}
