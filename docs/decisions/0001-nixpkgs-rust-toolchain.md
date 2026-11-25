# D-0001: Use the nixpkgs Rust 1.99.1 toolchain in the dev shell

- Status: accepted
- Date: 2026-11-25
- Task: M0-001

## Context

This machine is NixOS 26.11 (pre-release, no `nixos-26.11` branch yet) with no Rust
installed. The plan originally suggested rust-overlay so the toolchain could be read
from `rust-toolchain.toml`, but nixpkgs unstable already provides rustc, cargo, rustfmt
and clippy 1.99.1, the current stable. Adding another flake input and a separate
toolchain download buys nothing here. nixpkgs ships cargo 1.99.0 with rustc 1.99.1;
the one-patch cargo difference is harmless and recorded in the M0-001 log.

## Decision

Use nixpkgs' rustc, cargo, rustfmt and clippy in the dev shell. Keep
`rust-toolchain.toml` pinned at 1.99.1 for rustup users and CI. `flake.lock` records
the nixpkgs revision, so the dev shell is reproducible.

## Consequences

Fewer inputs and a faster shell entry. The toolchain moves only when nixpkgs and
`rust-toolchain.toml` are bumped together, as a deliberate upgrade task. Non-Nix
contributors use rustup and follow the toolchain file.
