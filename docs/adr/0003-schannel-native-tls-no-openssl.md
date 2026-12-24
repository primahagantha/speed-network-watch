# ADR 0003: Windows Schannel (`native-tls`) Over OpenSSL / `aws-lc-sys`

- **Status**: Accepted
- **Date**: 2026-12-24

## Context

HTTP speed tests require HTTPS support on Windows. Bundling OpenSSL forces shipping `libssl.dll` / `libcrypto.dll` and tracking CVEs; `aws-lc-sys` adds CMake/NASM build complexity on contributor machines.

## Decision

Configure `reqwest` with `default-features = false` and `features = ["native-tls"]`, routing TLS through **`schannel`** (`secur32.dll`) on Windows.

## Consequences

- Zero bundled OpenSSL DLLs and zero extra C/ASM toolchain requirements.
- Automatically trusts the Windows root certificate store, including corporate/enterprise CAs.
- Faster clean builds and smaller release artifacts.
