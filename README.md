# sensirion-core

This Rust library offers a standardized set of functionalities for developing device drivers for Sensirion I<sup>2</sup>C devices. Built on top of [sensirion-i2c-rs](https://github.com/Sensirion/sensirion-i2c-rs), it simplifies implementation by providing a higher-level interface. By defining specific traits, developers can minimize boilerplate code while enhancing usability.

The crate is `no_std` and does not allocate: commands and their arguments are encoded into a fixed stack buffer (up to [`MAX_ARGS`] arguments per command).

## Example Drivers

To see how other device drivers utilize this crate, refer to the following examples:

- [sensirion-sgp4x](https://github.com/swigg/sensirion-sgp4x)
- [sensirion-sht3x](https://github.com/swigg/sensirion-sht3x)

## Example Code

This crate provides two traits that can be implemented:

- For blocking functionality, implement `sensirion_core::blocking::SensirionI2c<I2C, D>`.
- For asynchronous functionality, implement `sensirion_core::asynchronous::SensirionI2c<I2C, D>` (feature `embedded-hal-async`).

Both traits only require getters for three fields. Commands implement `SensirionCommand`, which gives the 16-bit command code and the execution time; the trait waits for that time after every command before returning.

```rust,no_run
use core::time::Duration;
use embedded_hal::i2c::SevenBitAddress;
use sensirion_core::{blocking::SensirionI2c, Error, SensirionCommand};

pub struct MyDevice<I2C, D> {
    i2c: I2C,
    address: SevenBitAddress,
    delay: D,
}

impl<I2C, D> SensirionI2c<I2C, D> for MyDevice<I2C, D>
where
    I2C: embedded_hal::i2c::I2c,
    D: embedded_hal::delay::DelayNs,
{
    fn i2c(&mut self) -> &mut I2C {
        &mut self.i2c
    }

    fn address(&self) -> SevenBitAddress {
        self.address
    }

    fn delay(&mut self) -> &mut D {
        &mut self.delay
    }
}

#[derive(Debug, Clone, Copy)]
enum Command {
    ReadSerialNumber,
}

impl SensirionCommand for Command {
    fn code(&self) -> u16 {
        match self {
            Command::ReadSerialNumber => 0x3682,
        }
    }

    fn execution_time(&self) -> Duration {
        match self {
            Command::ReadSerialNumber => Duration::from_millis(1),
        }
    }
}

impl<I2C, D> MyDevice<I2C, D>
where
    I2C: embedded_hal::i2c::I2c,
    D: embedded_hal::delay::DelayNs,
{
    /// Reads the 48-bit serial number (three words, each followed by a CRC).
    pub fn serial_number(&mut self) -> Result<u64, Error<I2C::Error>> {
        let mut buffer = [0u8; 9];
        self.read_command(Command::ReadSerialNumber, &mut buffer)?;
        Ok(u64::from_be_bytes([
            0, 0, buffer[0], buffer[1], buffer[3], buffer[4], buffer[6], buffer[7],
        ]))
    }
}
```

<!-- Rustdoc resolves `[`MAX_ARGS`]` as an intra-doc link, but GitHub and the
crates.io landing page render bare brackets, so point them at docs.rs. -->

[`MAX_ARGS`]: https://docs.rs/sensirion-core/latest/sensirion_core/constant.MAX_ARGS.html
