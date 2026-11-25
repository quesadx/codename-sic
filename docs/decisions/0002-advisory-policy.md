# D-0002: Advisory policy under cargo-deny 0.21

- Status: accepted
- Date: 2026-11-25
- Task: M0-004

## Context

Stack §1 rule 7 and §12 require vulnerabilities and yanked crates to fail, while
unmaintained advisories only warn with justified, expiring ignores. cargo-deny 0.21
(2025-11) removed the `warn` level for `unmaintained`; its values are now `all`,
`workspace`, `transitive` or `none`, and the selected class fails the check.

## Decision

Keep cargo-deny as the licence and vulnerability gate, with `yanked = "deny"` and
`unmaintained = "none"`. Run `cargo audit` in `scripts/check.sh` as the warning-only
unmaintained check; it exits non-zero on vulnerabilities but not on unmaintained
warnings. Known unmaintained crates still get time-boxed ignores in `deny.toml` if they
must be accepted, so the decision stays visible.

## Consequences

The intended policy is preserved: vulnerabilities and yanked versions block a merge,
unmaintained crates are visible but do not. Two advisory tools read the same RustSec
database, which costs a little time but no extra configuration. Revisit when cargo-deny
restores a warn level or cargo-audit is dropped upstream.
