# bq769x0-driver

[中文](README.zh-CN.md)

A `no_std` driver for the TI BQ76920, BQ76930 and BQ76940 battery monitors,
written from the [datasheet](https://www.ti.com/lit/ds/symlink/bq76940.pdf)
(SLUSBK2I). It works with [`embedded-hal`](https://docs.rs/embedded-hal) 1.0,
both blocking (`Bq769x0`) and async (`Bq769x0Async`).

> **Not verified on hardware yet.** So far this driver has only been tested
> against the numbers in the datasheet and a simulated device. Do not rely on it
> to protect a battery. Lithium cells can catch fire if protection fails.

## What it does

- **Protection that is never looser than you asked for.** The device only
  supports certain thresholds. The driver picks the nearest one that trips no
  later than requested and reports it. If there is none, you get an error.
- **Configuration that is checked.** `init` reads back what it wrote, and
  `verify_config` tells you if the device lost it later.
- **No surprises with FETs.** They only turn on when you call `set_fets`. The
  driver never clears a fault by itself.
- **Real cells only.** Cells are numbered from 1 to the size of your pack, even
  if some inputs of the device are shorted.
- CRC support, balancing, thermistor and die temperature, SHIP mode.

It does not schedule measurements, retry transfers, recover from faults or
estimate the state of charge. Those are decisions for your application.

## Example

```rust
use bq769x0_driver::*;
use embedded_hal::{delay::DelayNs, i2c::I2c};

const SHUNT: MicroOhms = MicroOhms::new(5_000).unwrap(); // 5 mΩ

fn run<I: I2c>(i2c: I, delay: &mut impl DelayNs) -> Result<(), Error<I::Error>> {
    // The marking on the chip selects the model, I2C address and CRC.
    let cells = CellMap::standard(13).unwrap();
    let mut bq = Bq769x0::new(i2c, BQ7694003, cells, SHUNT);

    // Turns both FETs off and configures the device.
    let report = bq.init(&Config {
        overvoltage: MilliVolts(4_200),
        overvoltage_delay: OvervoltageDelay::S2,
        undervoltage: MilliVolts(2_800),
        undervoltage_delay: UndervoltageDelay::S4,
        overcurrent: MilliAmps(15_000),
        overcurrent_delay: OvercurrentDelay::Ms320,
        short_circuit: MilliAmps(25_000),
        short_circuit_delay: ShortCircuitDelay::Us100,
        temperature_source: TemperatureSource::Thermistor,
    })?;
    // 14.4 A: the highest step that does not exceed 15 A.
    assert_eq!(report.thresholds.overcurrent, MilliAmps(14_400));

    if report.start == Start::Cold {
        // Powering up may cause faults that are not real, even some time after
        // `init`. Clear them once; both FETs are still off.
        delay.delay_ms(3_000);
        let faults = bq.read_status()?.faults;
        bq.clear_faults(faults)?;
        // Real faults come back, but only after the delays configured above.
        delay.delay_ms(5_000);
    }
    if bq.read_status()?.faults.is_empty() {
        bq.set_fets(Fets::ON)?;
    }

    loop {
        let status = bq.read_status()?;
        if status.current_ready {
            bq.clear_current_ready()?;
            let current = bq.read_current()?; // positive is charging
            let voltages = bq.read_cell_voltages()?;
            let lowest = voltages.as_slice().iter().min();
            // ...
#           let _ = (current, lowest);
        }
        delay.delay_ms(50);
    }
}
```

For async, enable the `async` feature, use `Bq769x0Async` and add `.await`.

## Waking the device

The device starts in SHIP mode and does not respond on the bus. To wake it,
drive TS1 above 1 V for more than 2 ms. It needs a rising edge, so make sure TS1
was low before. Then release TS1, so that the thermistor can be measured, and
wait 10 ms before calling `init`. The driver does not do this for you, because
`embedded-hal` cannot switch a pin to high impedance.

## Features

- `blocking` (default): the blocking driver, `Bq769x0`.
- `async`: the async driver, `Bq769x0Async`.
- `defmt`: implements `defmt::Format` for the public types.

You can enable both drivers. If you only need the async one, turn off the
default features.

The minimum supported Rust version is 1.85.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
