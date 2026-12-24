# Contributing

Thanks for helping out. Bug reports, ideas and pull requests are all welcome.

## Reporting a bug

Open an issue with the bug report form. Your Windows version, display scaling
and the player you were using make most bugs much quicker to find.

For anything security related, follow [SECURITY.md](SECURITY.md) instead.

## Making a change

1. For a large change or new feature, open an issue first so we can agree on it.
2. Fork the repository and create a branch from `main`.
3. Set up the build as described in the [README](README.md#build).
4. Make the change, then run the same checks as CI:

   ```powershell
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

5. Try the app itself. This keeps it open and restarts it after every change:

   ```powershell
   powershell -ExecutionPolicy Bypass -File dev.ps1
   ```

   If you changed how something looks, refresh the pictures with
   `cargo run --example previews -- docs`.
6. Add a line under *Unreleased* in [CHANGELOG.md](CHANGELOG.md) if users will
   notice the change, and open a pull request.

## Guidelines

- **Stay light.** Avoid new dependencies and background work. The island should
  use next to no CPU while nothing is happening.
- **Keep logic testable.** `anim`, `layout` and `model` contain no Windows calls.
  Put decisions there, with a test, and keep the other modules thin.
- **Respect the user.** No telemetry, no network access, and no system changes
  that were not asked for.

## Releasing (maintainers)

1. Set the new version in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. Rename *Unreleased* in `CHANGELOG.md` to the version and date.
3. Commit, then push a matching tag, for example `v0.2.0`.

GitHub Actions builds the app and the installer, and publishes the release.

Every push also builds a test installer. Download `mochipill-test-build` from the
run on the Actions page to try it before releasing.
