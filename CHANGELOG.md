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

- `read_command`/`read_command_with_args` return `Result<(), Error<_>>`
  instead of `Result<&mut [u8], Error<_>>`. The response was always written
  into the caller's own `buffer`, so the returned slice carried no new
  information while tying its lifetime to the result. Read from `buffer`
  after the call; `self.read_command(cmd, &mut buffer)?;` is unchanged.

- The `asynchronous` trait methods are declared as `async fn` rather than
  `fn(..) -> impl Future + 'a`. Callers are unaffected — `.await` is
  identical — and the signatures now match `blocking` and the `async fn`
  style of `embedded-hal-async` itself. Only an implementation that
  overrode a provided method needs updating.

- `Error<E>` no longer requires `E: embedded_hal::i2c::Error` on the type
  itself, only on the impls that need it. This is a relaxation, so existing
  code keeps compiling; signatures naming `Error<_>` can now drop the bound.

### Added

- `read_command_clock_stretching` on both the `blocking` and `asynchronous`
  traits, for sensors that answer under clock stretching: the command and the
  read-out go out as one I2C transaction and nothing waits for the execution
  time, because the sensor holds SCL until the result is ready. The response's
  CRC is validated as for `read_command`. The SHT3x/STS3x/SHT85 and SHTC3
  families all offer clock-stretching variants of their measurement commands.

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
- Release tooling: a `cargo-deny` policy in `deny.toml` checked by CI, and a
  release checklist in `RELEASING.md` covering the core-before-drivers order.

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
