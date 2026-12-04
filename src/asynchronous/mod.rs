// The provided methods are `async fn`, which means a caller cannot add a
// `Send` bound to the returned futures. That is the same trade
// `embedded-hal-async` makes for its own traits (it sets this allow at the
// crate root), and for the same reason: embedded executors are
// single-threaded. The alternative, hand-written `-> impl Future + 'a`,
// would let a `Send` bound be declared but not relaxed, and would make these
// signatures diverge from `crate::blocking` for no benefit here.
#![allow(async_fn_in_trait)]

//! Asynchronous command/response plumbing, available with the
//! `embedded-hal-async` feature.
//!
//! The mirror of [`crate::blocking`]: implement [`SensirionI2c`]'s three
//! getters and its provided methods handle command encoding, CRC validation
//! and the post-command wait.
//!
//! ```rust,no_run
//! use core::time::Duration;
//! use embedded_hal_async::i2c::{Operation, SevenBitAddress};
//! use sensirion_core::{asynchronous::SensirionI2c, Error, SensirionCommand};
//!
//! pub struct MyDevice<I2C, D> {
//!     i2c: I2C,
//!     address: SevenBitAddress,
//!     delay: D,
//! }
//!
//! impl<I2C, D> SensirionI2c<I2C, D> for MyDevice<I2C, D>
//! where
//!     I2C: embedded_hal_async::i2c::I2c,
//!     D: embedded_hal_async::delay::DelayNs,
//! {
//!     fn i2c(&mut self) -> &mut I2C {
//!         &mut self.i2c
//!     }
//!
//!     fn address(&self) -> SevenBitAddress {
//!         self.address
//!     }
//!
//!     fn delay(&mut self) -> &mut D {
//!         &mut self.delay
//!     }
//! }
//!
//! #[derive(Debug, Clone, Copy)]
//! enum Command {
//!     SetTemperatureOffset,
//!     ReadMeasurement,
//! }
//!
//! impl SensirionCommand for Command {
//!     fn code(&self) -> u16 {
//!         match self {
//!             Command::SetTemperatureOffset => 0x241d,
//!             Command::ReadMeasurement => 0xec05,
//!         }
//!     }
//!
//!     fn execution_time(&self) -> Duration {
//!         match self {
//!             Command::SetTemperatureOffset => Duration::from_millis(1),
//!             Command::ReadMeasurement => Duration::from_millis(1),
//!         }
//!     }
//! }
//!
//! impl<I2C, D> MyDevice<I2C, D>
//! where
//!     I2C: embedded_hal_async::i2c::I2c,
//!     D: embedded_hal_async::delay::DelayNs,
//! {
//!     /// Sends one 16-bit argument, which the trait encodes with its CRC.
//!     pub async fn set_temperature_offset(
//!         &mut self,
//!         ticks: u16,
//!     ) -> Result<(), Error<I2C::Error>> {
//!         self.write_command_with_args(Command::SetTemperatureOffset, &[ticks])
//!             .await
//!     }
//!
//!     /// Reads three words, each followed by a CRC the trait validates.
//!     pub async fn measurement(&mut self) -> Result<[u16; 3], Error<I2C::Error>> {
//!         let mut buffer = [0u8; 9];
//!         self.read_command(Command::ReadMeasurement, &mut buffer)
//!             .await?;
//!         Ok([
//!             u16::from_be_bytes([buffer[0], buffer[1]]),
//!             u16::from_be_bytes([buffer[3], buffer[4]]),
//!             u16::from_be_bytes([buffer[6], buffer[7]]),
//!         ])
//!     }
//! }
//! ```

use embedded_hal_async::i2c::{Operation, SevenBitAddress};

use crate::{encode_command, wait_micros, Error, SensirionCommand, MAX_WRITE_LEN};

/// Defines an asynchronous interface for communication with Sensirion I2C sensors.
///
/// This trait encapsulates the necessary methods for interacting with Sensirion
/// sensors over an I2C bus using asynchronous operations. It provides a standardized
/// way to read from and write to these sensors, handling low-level communication details
/// and error management.
///
/// Commands implement [`SensirionCommand`]. Every method waits for the
/// command's execution time after sending it, so the sensor is ready for the
/// next transaction when it returns.
pub trait SensirionI2c<I2C, D>
where
    I2C: embedded_hal_async::i2c::I2c,
    D: embedded_hal_async::delay::DelayNs,
{
    /// Returns a mutable reference to the I2C controller.
    ///
    /// This method provides access to the underlying I2C interface,
    /// allowing for low-level communication with the device.
    fn i2c(&mut self) -> &mut I2C;

    /// Retrieves the 7-bit I2C address of the device.
    ///
    /// This method returns the unique address used to communicate
    /// with the Sensirion sensor on the I2C bus.
    fn address(&self) -> SevenBitAddress;

    /// Returns a mutable reference to the delay implementation.
    ///
    /// This method provides access to the delay mechanism used for
    /// timing operations in communication with the sensor.
    fn delay(&mut self) -> &mut D;

    /// Reads data from the sensor using a specified command.
    ///
    /// Sends the command, waits for its execution time, then reads the
    /// response into `buffer` and validates every word's CRC.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to send to the sensor.
    /// * `buffer` - Receives the response, including CRC bytes (a multiple of 3 bytes).
    ///
    /// # Returns
    ///
    /// A result indicating success, with the response left in `buffer`,
    /// or an error.
    async fn read_command<T: SensirionCommand>(
        &mut self,
        command: T,
        buffer: &mut [u8],
    ) -> Result<(), Error<I2C::Error>> {
        self.read_command_with_args(command, &[], buffer).await
    }

    /// Reads data from the sensor using a specified command and arguments.
    ///
    /// Sends the command and arguments, waits for the command's execution
    /// time, then reads the response into `buffer` and validates every word's CRC.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to send to the sensor.
    /// * `args` - Arguments to send with the command, empty for none (at most
    ///   [`MAX_ARGS`](crate::MAX_ARGS)).
    /// * `buffer` - Receives the response, including CRC bytes (a multiple of 3 bytes).
    ///
    /// # Returns
    ///
    /// A result indicating success, with the response left in `buffer`,
    /// or an error.
    async fn read_command_with_args<T: SensirionCommand>(
        &mut self,
        command: T,
        args: &[u16],
        buffer: &mut [u8],
    ) -> Result<(), Error<I2C::Error>> {
        let address = self.address();
        write_raw(self.i2c(), address, command, args).await?;
        self.delay()
            .delay_us(wait_micros(command.execution_time()))
            .await;

        sensirion_i2c::i2c_async::read_words_with_crc(self.i2c(), address, buffer)
            .await
            .map_err(Error::from)?;

        #[cfg(feature = "log")]
        log::trace!(
            "Read from bus {{address: {:#04x}, command: {:?}, response: {:02x?}}}",
            address,
            command,
            &buffer[..],
        );

        Ok(())
    }

    /// Reads data from the sensor using a command that answers under clock
    /// stretching.
    ///
    /// Unlike [`read_command`](Self::read_command), the command and the
    /// read-out are one I2C transaction and nothing waits for the execution
    /// time: the sensor holds SCL low until the result is ready. The bus
    /// controller must support clock stretching, and `command` must be the
    /// variant whose code enables it — which code that is, is the driver's
    /// business.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to send to the sensor. Its
    ///   [`execution_time`](SensirionCommand::execution_time) is unused.
    /// * `buffer` - Receives the response, including CRC bytes (a multiple of 3 bytes).
    ///
    /// # Returns
    ///
    /// A result indicating success, with the response left in `buffer`,
    /// or an error.
    async fn read_command_clock_stretching<T: SensirionCommand>(
        &mut self,
        command: T,
        buffer: &mut [u8],
    ) -> Result<(), Error<I2C::Error>> {
        let address = self.address();
        let code = command.code().to_be_bytes();

        self.i2c()
            .transaction(
                address,
                &mut [Operation::Write(&code), Operation::Read(buffer)],
            )
            .await
            .map_err(Error::I2c)?;

        sensirion_i2c::crc8::validate(buffer).map_err(|_| Error::Crc)?;

        #[cfg(feature = "log")]
        log::trace!(
            "Read from bus under clock stretching {{address: {:#04x}, command: {:?}, response: {:02x?}}}",
            address,
            command,
            &buffer[..],
        );

        Ok(())
    }

    /// Writes a command to the sensor.
    ///
    /// Sends the command, then waits for its execution time.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to send to the sensor.
    ///
    /// # Returns
    ///
    /// A result indicating success or an error if the write operation failed.
    async fn write_command<T: SensirionCommand>(
        &mut self,
        command: T,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_command_with_args(command, &[]).await
    }

    /// Writes a command with arguments to the sensor.
    ///
    /// Sends the command and arguments, then waits for the command's execution time.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to send to the sensor.
    /// * `args` - Arguments to send with the command, empty for none (at most
    ///   [`MAX_ARGS`](crate::MAX_ARGS)).
    ///
    /// # Returns
    ///
    /// A result indicating success or an error if the write operation failed.
    async fn write_command_with_args<T: SensirionCommand>(
        &mut self,
        command: T,
        args: &[u16],
    ) -> Result<(), Error<I2C::Error>> {
        let address = self.address();
        write_raw(self.i2c(), address, command, args).await?;
        self.delay()
            .delay_us(wait_micros(command.execution_time()))
            .await;
        Ok(())
    }
}

/// Encodes and writes a command and its arguments without waiting afterwards.
async fn write_raw<I2C, T>(
    i2c: &mut I2C,
    address: SevenBitAddress,
    command: T,
    args: &[u16],
) -> Result<(), Error<I2C::Error>>
where
    I2C: embedded_hal_async::i2c::I2c,
    T: SensirionCommand,
{
    let mut buffer = [0u8; MAX_WRITE_LEN];
    let len = encode_command(command.code(), args, &mut buffer).ok_or(Error::TooManyArguments)?;

    #[cfg(feature = "log")]
    log::trace!(
        "Writing to bus {{address: {:#04x}, command: {:?}, bytes: {:02x?}}}",
        address,
        command,
        &buffer[..len],
    );

    i2c.write(address, &buffer[..len]).await.map_err(Error::I2c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_ARGS;
    use assert_matches::assert_matches;
    use core::ops::AsyncFnOnce;
    use core::time::Duration;
    use embedded_hal_async::i2c::{ErrorKind, NoAcknowledgeSource};
    use embedded_hal_mock::eh1::{
        delay::{CheckedDelay, Transaction as DelayTransaction},
        i2c::{Mock as I2cMock, Transaction},
    };
    use std::{vec, vec::Vec};

    const ADDRESS: SevenBitAddress = 0x44;

    struct TestDriver<I2C, D> {
        i2c: I2C,
        address: SevenBitAddress,
        delay: D,
    }

    impl<I2C, D> SensirionI2c<I2C, D> for TestDriver<I2C, D>
    where
        I2C: embedded_hal_async::i2c::I2c,
        D: embedded_hal_async::delay::DelayNs,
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
        /// A command with a 1 ms execution time.
        Short,
        /// A command longer than u32::MAX nanoseconds (e.g. SCD4x self-test).
        Long,
    }

    impl SensirionCommand for Command {
        fn code(&self) -> u16 {
            match self {
                Command::Short => 0x3615,
                Command::Long => 0x3639,
            }
        }

        fn execution_time(&self) -> Duration {
            match self {
                Command::Short => Duration::from_millis(1),
                Command::Long => Duration::from_secs(10),
            }
        }
    }

    type Driver<'a> = TestDriver<&'a mut I2cMock, &'a mut CheckedDelay>;

    /// Run `action` against a driver backed by mocks that verify the bus
    /// traffic and every delay.
    fn run<T: AsyncFnOnce(Driver)>(
        i2c_expectations: &[Transaction],
        delay_expectations: &[DelayTransaction],
        action: T,
    ) {
        let mut i2c = I2cMock::new(i2c_expectations);
        let mut delay = CheckedDelay::new(delay_expectations);
        futures::executor::block_on(action(TestDriver {
            i2c: &mut i2c,
            address: ADDRESS,
            delay: &mut delay,
        }));
        i2c.done();
        delay.done();
    }

    fn word(value: u16) -> Vec<u8> {
        let bytes = value.to_be_bytes();
        vec![bytes[0], bytes[1], sensirion_i2c::crc8::calculate(&bytes)]
    }

    fn command_bytes(command: Command, args: &[u16]) -> Vec<u8> {
        let mut bytes = command.code().to_be_bytes().to_vec();
        args.iter().for_each(|&arg| bytes.extend(word(arg)));
        bytes
    }

    fn one_ms() -> DelayTransaction {
        DelayTransaction::delay_ms(1)
    }

    #[test]
    fn test_read_command_success() {
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &[])),
                Transaction::read(ADDRESS, word(0x1234)),
            ],
            &[one_ms()],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                driver
                    .read_command(Command::Short, &mut buffer)
                    .await
                    .unwrap();
                assert_eq!(&buffer[..], word(0x1234).as_slice());
            },
        );
    }

    #[test]
    fn test_read_command_fail_crc() {
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &[])),
                Transaction::read(ADDRESS, vec![0x12, 0x34, 0x00]),
            ],
            &[one_ms()],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                assert_matches!(
                    driver.read_command(Command::Short, &mut buffer).await,
                    Err(Error::Crc)
                );
            },
        );
    }

    #[test]
    fn test_read_command_fail_nack() {
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &[]))
                    .with_error(ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address)),
            ],
            // The write failed, so the driver must not wait.
            &[],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                assert_matches!(
                    driver.read_command(Command::Short, &mut buffer).await,
                    Err(Error::I2c(ErrorKind::NoAcknowledge(
                        NoAcknowledgeSource::Address
                    )))
                );
            },
        );
    }

    #[test]
    fn test_read_command_with_args_success() {
        let args = [0x8000, 0x6666];
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &args)),
                Transaction::read(ADDRESS, [word(0xbeef), word(0x0000)].concat()),
            ],
            &[one_ms()],
            async |mut driver| {
                let mut buffer = [0u8; 6];
                driver
                    .read_command_with_args(Command::Short, &args, &mut buffer)
                    .await
                    .unwrap();
                assert_eq!(buffer, [0xbe, 0xef, 0x92, 0x00, 0x00, 0x81]);
            },
        );
    }

    #[test]
    fn test_read_command_with_args_fail_crc() {
        let args = [0x0022];
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &args)),
                Transaction::read(ADDRESS, vec![0x00, 0x22, 0x00]),
            ],
            &[one_ms()],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                assert_matches!(
                    driver
                        .read_command_with_args(Command::Short, &args, &mut buffer)
                        .await,
                    Err(Error::Crc)
                );
            },
        );
    }

    #[test]
    fn test_read_command_with_too_many_args() {
        // Nothing reaches the bus and nothing waits.
        run(&[], &[], async |mut driver| {
            let mut buffer = [0u8; 3];
            assert_matches!(
                driver
                    .read_command_with_args(Command::Short, &[0; MAX_ARGS + 1], &mut buffer)
                    .await,
                Err(Error::TooManyArguments)
            );
        });
    }

    #[test]
    fn test_read_command_clock_stretching_success() {
        run(
            &[
                Transaction::transaction_start(ADDRESS),
                Transaction::write(ADDRESS, Command::Short.code().to_be_bytes().to_vec()),
                Transaction::read(ADDRESS, word(0x1234)),
                Transaction::transaction_end(ADDRESS),
            ],
            // The sensor holds SCL until the result is ready, so nothing waits.
            &[],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                driver
                    .read_command_clock_stretching(Command::Short, &mut buffer)
                    .await
                    .unwrap();
                assert_eq!(&buffer[..], word(0x1234).as_slice());
            },
        );
    }

    #[test]
    fn test_read_command_clock_stretching_fail_crc() {
        run(
            &[
                Transaction::transaction_start(ADDRESS),
                Transaction::write(ADDRESS, Command::Short.code().to_be_bytes().to_vec()),
                Transaction::read(ADDRESS, vec![0x12, 0x34, 0x00]),
                Transaction::transaction_end(ADDRESS),
            ],
            &[],
            async |mut driver| {
                let mut buffer = [0u8; 3];
                assert_matches!(
                    driver
                        .read_command_clock_stretching(Command::Short, &mut buffer)
                        .await,
                    Err(Error::Crc)
                );
            },
        );
    }

    // There is no clock-stretching equivalent of
    // `test_read_command_fail_nack`: embedded-hal-mock's `transaction`
    // unwraps the error of each inner operation rather than returning it, so
    // a bus failure inside a transaction panics the mock instead of reaching
    // the caller. The `Error::I2c` mapping is the same one `write_raw` uses.

    #[test]
    fn test_write_command_success() {
        run(
            &[Transaction::write(
                ADDRESS,
                command_bytes(Command::Short, &[]),
            )],
            &[one_ms()],
            async |mut driver| driver.write_command(Command::Short).await.unwrap(),
        );
    }

    #[test]
    fn test_write_command_long_duration_does_not_wrap() {
        // 10 s overflows u32 nanoseconds; it must still wait the full 10 s.
        run(
            &[Transaction::write(
                ADDRESS,
                command_bytes(Command::Long, &[]),
            )],
            &[DelayTransaction::delay_ms(10_000)],
            async |mut driver| driver.write_command(Command::Long).await.unwrap(),
        );
    }

    #[test]
    fn test_write_command_with_args_success() {
        let args = [0x0001, 0xbeef];
        run(
            &[Transaction::write(
                ADDRESS,
                command_bytes(Command::Short, &args),
            )],
            &[one_ms()],
            async |mut driver| {
                driver
                    .write_command_with_args(Command::Short, &args)
                    .await
                    .unwrap()
            },
        );
    }

    #[test]
    fn test_write_command_fail_nack() {
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &[]))
                    .with_error(ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address)),
            ],
            &[],
            async |mut driver| {
                assert_matches!(
                    driver.write_command(Command::Short).await,
                    Err(Error::I2c(ErrorKind::NoAcknowledge(
                        NoAcknowledgeSource::Address
                    )))
                );
            },
        );
    }

    #[test]
    fn test_write_command_fail_other() {
        run(
            &[
                Transaction::write(ADDRESS, command_bytes(Command::Short, &[]))
                    .with_error(ErrorKind::Other),
            ],
            &[],
            async |mut driver| {
                assert_matches!(
                    driver.write_command(Command::Short).await,
                    Err(Error::I2c(ErrorKind::Other))
                );
            },
        );
    }
}
