# One command per maintenance task. `just` lists them; `just check` is the bar
# CI holds every push and pull request to.

# The optional features checked one at a time, plus the bare library ("").
feature_sets := '"" provision relay forward acme testing'

[doc('List the recipes.')]
default:
    @just --list --unsorted

[doc('Everything CI runs: format, lints, feature matrix, tests, docs, dependency policy.')]
check: fmt-check lint features test doc deny

[doc('Format the source.')]
fmt:
    cargo fmt

[doc('Fail if the source is not formatted.')]
fmt-check:
    cargo fmt --check

[doc('Clippy over every feature and target, warnings denied.')]
lint:
    cargo clippy --locked --all-features --all-targets -- -D warnings

[doc('Clippy each feature on its own, so no module leans on a feature it does not name.')]
features:
    #!/usr/bin/env bash
    set -euo pipefail
    for features in {{ feature_sets }}; do
        echo "== --no-default-features --features '$features'"
        cargo clippy --locked --no-default-features --features "$features" --all-targets -- -D warnings
    done

[doc('Every test, the README example included.')]
test *args:
    cargo test --locked --all-features {{ args }}

[doc('Build the API docs as docs.rs does, warnings denied.')]
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --all-features --no-deps

[doc('Advisories, licenses, bans and sources (cargo-deny).')]
deny:
    cargo deny --locked check

[doc('Build the release binary at target/release/quictun.')]
build:
    cargo build --locked --release

[doc('Update Cargo.lock to the newest compatible dependencies, then run the bar.')]
update:
    cargo update
    just check

[doc('Cut a release: merge the open release pull request. CI tags it and attaches binaries.')]
release:
    gh pr merge --squash "$(gh pr list --label 'autorelease: pending' --json number --jq '.[0].number')"

[doc('Package the crate exactly as crates.io would receive it, without uploading.')]
publish-dry-run:
    cargo publish --locked --dry-run

[doc('Publish the checked-out release to crates.io (needs `cargo login`).')]
publish:
    cargo publish --locked
