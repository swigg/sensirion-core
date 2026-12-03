use core::fmt;

/// Errors produced when communicating with a Sensirion sensor.
///
/// `E` is the underlying bus error type. The definition is deliberately
/// unbounded so downstream signatures naming `Error<_>` do not have to repeat
/// an `E: embedded_hal::i2c::Error` bound; the impls below require it where
/// they actually need [`kind`](embedded_hal::i2c::Error::kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error<E> {
    /// Error occurring on the I²C bus.
    I2c(E),

    /// Failed CRC checksum validation.
    Crc,

    /// More command arguments were supplied than fit in the write buffer
    /// (see [`MAX_ARGS`](crate::MAX_ARGS)).
    TooManyArguments,
}

impl<E: embedded_hal::i2c::Error> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::I2c(e) => write!(f, "I2C bus error: {:?}", e.kind()),
            Error::Crc => f.write_str("CRC checksum mismatch"),
            Error::TooManyArguments => write!(
                f,
                "too many command arguments (maximum is {})",
                crate::MAX_ARGS
            ),
        }
    }
}

impl<E: embedded_hal::i2c::Error> core::error::Error for Error<E> {}

impl<I: embedded_hal::i2c::ErrorType> From<sensirion_i2c::i2c::Error<I>> for Error<I::Error> {
    fn from(value: sensirion_i2c::i2c::Error<I>) -> Self {
        match value {
            sensirion_i2c::i2c::Error::I2cWrite(e) => Error::I2c(e),
            sensirion_i2c::i2c::Error::I2cRead(e) => Error::I2c(e),
            sensirion_i2c::i2c::Error::Crc => Error::Crc,
        }
    }
}
