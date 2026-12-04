# Releasing

## Order matters

The three crates are one family and must go out in dependency order:

1. `sensirion-core` — this crate
2. `sensirion-sht3x` and `sensirion-sgp4x` (independent of each other)

This crate goes first and has no dependency on the others, so nothing blocks
it. Both drivers depend on core as `{ version = "0.2.0", git = ... }`: their
local builds use the git revision, but `cargo publish` rewrites the
dependency to the plain registry requirement, so neither can be published
until the matching core version is on crates.io. That is cargo's enforcement
of the ordering, not a convention to remember.

After releasing, the drivers should drop the `git` and `rev` keys and keep
only `version`, so their repos build against the registry like any downstream
would.

## Steps

1. Make sure `develop` is green and `CHANGELOG.md` describes the release.
2. Confirm the version in `Cargo.toml` matches what the changelog claims. The
   release workflow checks this against the tag and refuses a mismatch, since
   a crates.io release cannot be replaced.
3. Run the checks locally — `nix develop` gives you the toolchain:

   ```
   cargo fmt --all -- --check
   cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
   cargo test --locked --workspace --all-features
   cargo deny --all-features check
   cargo publish --dry-run --locked
   ```

4. Tag and push. The tag must be `v` plus the manifest version:

   ```
   git tag -a v0.2.0 -m 'sensirion-core 0.2.0'
   git push origin v0.2.0
   ```

5. `.github/workflows/release.yaml` runs the tests and publishes. It only
   fires on GitHub, deliberately: the Gitea mirror's Actions runner picks up
   the same workflow file, and both publishing would race for an upload that
   can only happen once. Pushing the tag to Gitea as well is harmless.

6. Once this crate is on crates.io, update each driver's core dependency and
   release them.

## Notes

- `cargo-semver-checks` has no baseline until the first release is on
  crates.io; the CI job skips itself until then.
- An API change here lands in every driver, so check that both still build
  against the new core before tagging it.
- The MSRV in `rust-version` is checked by CI. Raising it is a minor-version
  change for a 0.x crate, so it belongs in the changelog.
