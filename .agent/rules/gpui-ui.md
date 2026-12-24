# Rule: GPUI UI & Design Standards

1. **GPUI Kit 1.1 Imports**:
   - Conditional builders (`when`, `when_some`): `use gpui_kit::prelude::FluentBuilder;`
   - Scrollable stateful divs (`overflow_y_scroll`): `use gpui_kit::StatefulInteractiveElement;`
   - Disabled buttons (`.disabled(...)`): `use gpui_kit::base::Disableable;`
   - App context type: `gpui_kit::App`
2. **Non-Blocking UI**: Click handlers only update lightweight state or send `UiCommand` variants over `CommandSink` (`crossbeam-channel`). Never call `std::fs`, `reqwest`, `windows::`, or `sysinfo` directly inside `speed-network-watch-ui`.
3. **Tabular Numeric Typography**: Always apply `.font_family(NUMERIC_FONT)` on live speeds, ping/jitter ms, byte totals, PIDs, CPU%, timers, and history timestamps to avoid horizontal jitter.
4. **Bilingual Copy (`id` / `en`)**: Use `speed_network_watch_core::i18n::text(lang, StrKey::...)` or `speed_network_watch_ui::t(lang, id, en)`. Do not scatter raw single-language strings.
5. **Theme Discipline**: Use `Palette::current(cx)` tokens and `apply_theme(...)` so Dark, Light, and System themes stay consistent with `gpui-component`.
6. **Honest UX**: Never display fake Pro badges, trial banners, "Coming soon" buttons hiding broken overlaps, or fabricated per-process bandwidth figures.
7. **Floating Widget Ergonomics**: Support `TwoRow`, `OneRow`, and `Mini`; keep drag handles responsive; respect `lock_position`, `always_on_top`, `hide_in_fullscreen`, and idle fade settings.
