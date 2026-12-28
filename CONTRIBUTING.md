# Contributing

Thanks for helping out. Bug reports, ideas and pull requests are all welcome.

## Reporting a bug

Open an issue with the bug report form. Your version of Windows or Linux, display scaling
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

5. Try the app itself. If you changed how something looks, refresh the pictures
   with `cargo run --example previews -- docs`.
6. Add a line under *Unreleased* in [CHANGELOG.md](CHANGELOG.md) if users will
   notice the change, and open a pull request.

## Guidelines

- **Stay light.** Avoid new dependencies and background work. The island should
  use next to no CPU while nothing is happening.
- **Keep logic testable.** `anim`, `layout` and `model` make no system calls.
  Put decisions there, with a test, and keep the other modules thin.
- **Respect the user.** No telemetry, and no system changes that were not asked
  for. [SECURITY.md](SECURITY.md) lists everything that uses the network. Keep that
  list short and true.

## Releasing (maintainers)

1. Set the new version in `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
2. Rename *Unreleased* in `CHANGELOG.md` to the version and date.
3. Commit, then push a matching tag, for example `v0.2.0`.

GitHub Actions then builds and tests everything. When it is done, publish the files
under your own account, with the part of the changelog about this version in `notes.md`:

```sh
gh run download <run id> -n release -D release
gh release create v0.2.0 --verify-tag --notes-file notes.md release/*
```

The files include `mochipill-third-party-source.zip`. The license of the PawnIO driver
asks for its source next to the installer, so always publish it too.

If you change the service in `src/windows/helper/`, raise `$heat` in
`installer/build.ps1`. Updates only replace the service when that number is new.

Every push also builds a test installer. Download `mochipill-test-build` from the
run on the Actions page to try it before releasing.
