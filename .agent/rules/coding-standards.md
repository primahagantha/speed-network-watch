# Rule: Coding Standards

1. **Toolchain & Formatting**: Rust 1.85+ (edition 2021), `rustfmt` (`max_width = 100`, LF line endings), `cargo clippy --workspace --all-targets -- -D warnings`.
2. **Units & Time**:
   - Store and calculate speeds in `core` strictly as `u64` **bytes per second**.
   - Use `Duration`/`Instant` for intervals; pass `CivilDate` for quota/billing cycles.
3. **`unsafe` Safety**:
   - Every `unsafe` block/fn/impl must carry a `// SAFETY:` comment within the 5 preceding lines explaining pointer validity, lifetime, alignment, bounded counts, and cleanup pairing.
   - Wrap OS handles/allocations (`GetIfTable2`, `WlanOpenHandle`, `IcmpCreateFile`, `LocalAlloc`, `HKEY`) in RAII drop guards.
4. **Errors & Panics**:
   - Library crates use `thiserror` typed errors; `speed-network-watch-app` uses `anyhow::Result` with `.context(...)`.
   - Avoid `.unwrap()` / `.expect()` on runtime network, OS, parsing, or UI render paths.
5. **Concurrency**:
   - Use `parking_lot` and `crossbeam-channel`.
   - Never hold a lock across `.await`, channel send, Win32 call, HTTP I/O, or disk write.
   - Keep `tokio` features minimal — never enable `features = ["full"]`.
6. **Tests**:
   - Add unit tests alongside new domain logic in `core` and service logic in `services` (using `tempfile::tempdir()` for disk tests).
   - Never mutate global environment variables in tests.
7. **Commit Hygiene**:
   - Follow `.commitlintrc.json` (`<type>(<scope>): <lowercase imperative summary>`).
