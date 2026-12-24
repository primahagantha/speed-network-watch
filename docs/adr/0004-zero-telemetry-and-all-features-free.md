# ADR 0004: Zero Telemetry, Zero Ads, and All Features Free

- **Status**: Accepted
- **Date**: 2026-12-24

## Context

Commercial network speed monitors frequently bundle promotional redirects, recurring nag toasts, device fingerprinting telemetry, paywall gates around basic diagnostics, or dormant idle-bandwidth-sharing SDKs.

## Decision

**Speed Network Watch** ships strictly under an anti-gimmick contract:
- Zero license checks, trials, subscriptions, or locked tabs.
- Zero telemetry, crash reporting, hardware UUID hashing, or embedded API keys.
- Zero promotional URL launches, WebView2 hubs, or bandwidth-sharing SDKs.
- Outbound requests happen only when explicitly invoked by the user (speed test, ICMP ping, DNS/traceroute, opt-in public IP lookup).
- Windows limitations (such as per-process B/s requiring ETW + Admin) are disclosed honestly rather than replaced with misleading metrics.

## Consequences

- No entitlement state machine or remote backend needed — simpler, faster, more auditable code.
- `scripts/check-policy.py` blocks known telemetry/bandwidth-sharing identifiers from entering Rust source.
