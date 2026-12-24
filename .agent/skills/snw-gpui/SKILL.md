---
name: snw-gpui
description: Practical guide for GPUI Kit 1.1 (gpui 0.3.0 + gpui-component 1.1.0) views, traits, theming, and non-blocking floating widget UI in Speed Network Watch.
---

# Speed Network Watch — GPUI Kit 1.1 Skill

## Required Trait & Type Imports

`gpui-kit 1.1.0` re-exports crates with explicit trait paths:

```rust
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::base::Disableable;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AsyncApp, ClickEvent, Context, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px, rgb,
};
```

## Common Pitfalls

1. **`.when()` / `.when_some()` missing**: Import `gpui_kit::prelude::FluentBuilder`, NOT `gpui_kit::FluentBuilder`.
2. **`.overflow_y_scroll()` missing**: Import `gpui_kit::StatefulInteractiveElement` and ensure `.id(...)` is called first.
3. **`.disabled(...)` missing**: Import `gpui_kit::base::Disableable`.
4. **`App` unresolved**: Import `gpui_kit::App`.
5. **Unstable `trim_prefix` error on stable rustc**: Keep the `[patch.crates-io]` section in root `Cargo.toml` pointing to `patches/` (`docs/adr/0005-patch-gpui-macros-stable-rust.md`).
6. **Duplicate `RT_MANIFEST` linker error**: Never emit `RT_MANIFEST` from `build.rs`; GPUI 0.3.0 embeds its own.

## UI Patterns in This Repo

- Shared state lives in `Entity<AppState>`; views observe it via `cx.observe(&state, |_, _, cx| cx.notify())`.
- Actions dispatch `UiCommand` via `state.send(...)` — never block inside `Render`.
- Use `NUMERIC_FONT` on all live numeric readouts (prevents layout jitter).
- Use `Palette::current(cx)` colors and `t(lang, id, en)` / `i18n::text(lang, key)`.
- Note: For upstream GPUI Kit deep-dives, consider installing `longbridge/gpui-kit@gpui-kit`.
