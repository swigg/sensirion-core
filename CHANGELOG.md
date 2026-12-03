# Changelog

## 0.2.0 - 2026-12-03

### Breaking

- Commands now implement the new `SensirionCommand` trait instead of the
  `Copy + Into<Duration> + Into<u16> + Debug` bound. Migrate an existing
  command type by replacing its two `From` impls:

  ```rust,ignore
  // before
  impl From<Command> for u16 { fn from(c: Command) -> u16 { /* code */ } }
  impl From<Command> for Duration { fn from(c: Command) -> Duration { /* time */ } }

  // after
  impl SensirionCommand for Command {
      fn code(&self) -> u16 { /* code */ }
      fn execution_time(&self) -> Duration { /* time */ }
  }
  ```

- `SensirionI2c::address` takes `&self` instead of `&mut self`. Update the
  signature in each implementation; the body is unchanged.

- `read_command_with_args`/`write_command_with_args` take `args: &[u16]`
  instead of `Option<&[u16]>`, since an empty slice already means "no
  arguments". Drop the wrapper at the call site: `Some(&args)` becomes
  `&args`.

- `Error<E>` no longer requires `E: embedded_hal::i2c::Error` on the type
  itself, only on the impls that need it. This is a relaxation, so existing
  code keeps compiling; signatures naming `Error<_>` can now drop the bound.

### Other

- `rust-version` now declares 1.85, which is what the crate has always
  required: the async tests use `async` closures and `AsyncFnOnce`, and those
  are gated before `#[cfg(test)]` is stripped, so 0.1.0's claim of 1.81 would
  not build for a downstream on an older compiler. CI checks the declared
  MSRV from now on.
- The published docs now cover the `embedded-hal-async` half of the API;
  docs.rs previously built default features only. Both modules gained
  documentation of their own, and `asynchronous` a worked example, so the
  README's blocking driver is no longer the only one.

## 0.1.0 - 2026-12-03

First tagged release.

- No heap allocation: commands and arguments are encoded into a fixed stack
  buffer (`MAX_ARGS` = 8), and the `log` feature formats without `alloc`.
- `write_command`/`write_command_with_args` wait for the command's execution
  time, like the read path.
- Waits longer than ~4.29 s no longer overflow.
- `Error` implements `Display` and `core::error::Error`, derives
  `Clone`/`Copy`/`PartialEq`/`Eq`, and is `#[non_exhaustive]`; new
  `Error::TooManyArguments`.
