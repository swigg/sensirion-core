// Enabled only on docs.rs (see `[package.metadata.docs.rs]`), where rustdoc
// runs on nightly; `doc_cfg` is what renders the "Available on crate feature"
// badges on feature-gated items.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]
#![no_std]
#![deny(unsafe_code, missing_docs)]

#[cfg(test)]
extern crate std;

use core::time::Duration;

/// Provides blocking implementation
pub mod blocking;

/// Provides asynchronous implementation with feature `embedded-hal-async`
#[cfg(feature = "embedded-hal-async")]
#[cfg_attr(docsrs, doc(cfg(feature = "embedded-hal-async")))]
pub mod asynchronous;

mod error;
pub use error::Error;

/// A command understood by a Sensirion sensor.
///
/// Implement this for a driver's command type (usually a `Copy` enum). The
/// traits send [`code`](Self::code) and then wait for
/// [`execution_time`](Self::execution_time) before reading the response or
/// returning, so the sensor is ready for the next transaction.
pub trait SensirionCommand: Copy + core::fmt::Debug {
    /// The 16-bit command code sent on the bus.
    fn code(&self) -> u16;

    /// How long the sensor needs to execute the command before the response
    /// can be read or another command sent.
    fn execution_time(&self) -> Duration;
}

/// Maximum number of 16-bit arguments that can accompany a single command.
///
/// Each argument is sent as two bytes plus a CRC byte, so the stack buffer
/// used for a write is `2 + MAX_ARGS * 3` bytes.
pub const MAX_ARGS: usize = 8;

/// Size of the stack buffer that holds a command and its arguments.
const MAX_WRITE_LEN: usize = 2 + MAX_ARGS * 3;

/// Encodes `command` followed by each argument and its CRC into `buffer`.
///
/// Returns the number of bytes written, or `None` if there are more than
/// [`MAX_ARGS`] arguments.
fn encode_command(command: u16, args: &[u16], buffer: &mut [u8; MAX_WRITE_LEN]) -> Option<usize> {
    if args.len() > MAX_ARGS {
        return None;
    }

    buffer[..2].copy_from_slice(&command.to_be_bytes());
    for (chunk, arg) in buffer[2..].chunks_exact_mut(3).zip(args) {
        let word = arg.to_be_bytes();
        chunk[..2].copy_from_slice(&word);
        chunk[2] = sensirion_i2c::crc8::calculate(&word);
    }

    Some(2 + args.len() * 3)
}

/// Converts a command's execution time to whole microseconds, rounding up so
/// the sensor is never polled early and saturating instead of wrapping for
/// very long waits.
fn wait_micros(duration: Duration) -> u32 {
    u32::try_from(duration.as_nanos().div_ceil(1_000)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_without_args() {
        let mut buffer = [0u8; MAX_WRITE_LEN];
        let len = encode_command(0x2c06, &[], &mut buffer).unwrap();
        assert_eq!(&buffer[..len], &[0x2c, 0x06]);
    }

    #[test]
    fn encode_with_args() {
        // CRC of 0xbeef is 0x92 per the Sensirion datasheet example.
        let mut buffer = [0u8; MAX_WRITE_LEN];
        let len = encode_command(0x6100, &[0xbeef, 0x0000], &mut buffer).unwrap();
        assert_eq!(
            &buffer[..len],
            &[0x61, 0x00, 0xbe, 0xef, 0x92, 0x00, 0x00, 0x81]
        );
    }

    #[test]
    fn encode_max_args() {
        let mut buffer = [0u8; MAX_WRITE_LEN];
        assert_eq!(
            encode_command(0x0001, &[0; MAX_ARGS], &mut buffer),
            Some(MAX_WRITE_LEN)
        );
        assert_eq!(
            encode_command(0x0001, &[0; MAX_ARGS + 1], &mut buffer),
            None
        );
    }

    #[test]
    fn wait_rounds_up_and_saturates() {
        assert_eq!(wait_micros(Duration::from_micros(1500)), 1500);
        assert_eq!(wait_micros(Duration::from_nanos(1)), 1);
        assert_eq!(wait_micros(Duration::ZERO), 0);
        // Longer than u32::MAX nanoseconds (~4.29 s) must not wrap.
        assert_eq!(wait_micros(Duration::from_secs(10)), 10_000_000);
        assert_eq!(wait_micros(Duration::from_secs(u64::MAX)), u32::MAX);
    }
}
