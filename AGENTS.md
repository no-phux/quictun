# Agent instructions

quictun is one Rust crate: a library and the `quictun` binary. It names no
application; a deployment's identity is its `Protocol` (ALPNs and
connection-ID tag). The README is the map, and its example is compiled as a
doctest.

## Build and test

The toolchain is pinned in `rust-toolchain.toml`. Every task is a `just`
recipe (`just` lists them):

```sh
just check            # everything CI runs
just test             # tests only; `just test relay` filters
just lint             # clippy, warnings denied
just features         # clippy each feature on its own
just fmt              # format
just deny             # advisories, licenses, sources (cargo-deny)
just update           # refresh Cargo.lock, then `just check`
```

`just check` must pass before a change lands. A change to a feature gate or a
`cfg` needs `just features`: the library must build with any one feature, and
with none.

## Conventions

- Commits follow [Conventional Commits](https://www.conventionalcommits.org/).
  The release tooling reads them: `feat:` bumps the minor version, `fix:` the
  patch, and `feat!:` or a `BREAKING CHANGE:` footer the minor while the
  version is below 1.0.
- `unsafe` is forbidden, public items are documented, and tests use real
  loopback sockets rather than mocks of the transport.
- The relay never reads what it forwards. A change that makes it parse a
  consumer's bytes beyond the TLS ClientHello's server name breaks the
  security model in the README.
- The wire (`src/tunnel.rs`) is stable within a major version.

## Release

Do not edit the version or `CHANGELOG.md` by hand. `release.yml` keeps a
release pull request open against `main`. Merging it is the release:

```sh
just release          # merges the open release pull request
```

CI then tags `vX.Y.Z`, publishes the GitHub release, and attaches the
binaries. Publishing to crates.io is separate and manual: check out the tag
and run `just publish`.

Dependabot opens grouped dependency pull requests weekly; merge them when CI
is green.
