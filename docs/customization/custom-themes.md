# Custom App Themes (Skins)

Speed Network Watch ships with built-in dark and light palettes (defaulting to Graphite Carbon and Calibrated Paper) and supports community-authored JSON skins loaded at runtime from disk.

## Install Location

Place `*.json` theme files inside `<config_dir>/themes/`:

| Mode | Path |
| :--- | :--- |
| Standard Windows install | `%APPDATA%\SpeedNetworkWatch\themes\*.json` |
| Portable mode | `<exe_dir>\speed-network-watch-data\themes\*.json` |
| Custom `--config-dir` | `<your_path>\themes\*.json` |

Files larger than **64 KB** and paths containing traversal segments (`..`, absolute paths, or subdirectories) are rejected safely before parsing.

## JSON Schema Reference

All 16 color fields match `Palette` in `crates/speed-network-watch-ui/src/theme.rs` and must use 6-digit hex strings (`#RRGGBB`, case-insensitive on load and normalized uppercase internally).

| Field | Type | Required | Purpose |
| :--- | :--- | :---: | :--- |
| `schema_version` | `integer` | Yes | Must be `1`. |
| `id` | `string` | Yes | `1..=48` chars, `[a-z0-9_-]`. Matches filename `<id>.json`. |
| `name` | `string` | Yes | `1..=64` chars display label shown in Settings. |
| `author` | `string` | No | `0..=64` chars creator name or GitHub handle. |
| `is_dark` | `boolean` | Yes | `true` for dark themes (drives native dark chrome and contrast fallbacks). |
| `background` | `#RRGGBB` | Yes | Main window canvas background. |
| `sidebar_bg` | `#RRGGBB` | Yes | Left navigation rail background. |
| `card_bg` | `#RRGGBB` | Yes | Primary surface for cards, tables, and panels. |
| `card_alt` | `#RRGGBB` | Yes | Elevated/inset surface, chips, and alternating rows. |
| `active_bg` | `#RRGGBB` | Yes | Selected nav item or highlighted state background. |
| `active_fg` | `#RRGGBB` | Yes | Text and icon color on `active_bg`. |
| `border` | `#RRGGBB` | Yes | Standard 1 px divider and card border. |
| `border_soft` | `#RRGGBB` | Yes | Subtle inner hairline border. |
| `text` | `#RRGGBB` | Yes | Primary body and numeric readout ink. |
| `text_muted` | `#RRGGBB` | Yes | Secondary labels, timestamps, and hints. |
| `accent` | `#RRGGBB` | Yes | Primary action buttons, toggles, and focus accent. |
| `download` | `#RRGGBB` | Yes | Download speed numbers, arrows, and chart series. |
| `upload` | `#RRGGBB` | Yes | Upload speed numbers, arrows, and chart series. |
| `success` | `#RRGGBB` | Yes | Healthy / connected / grade A status indicators. |
| `warning` | `#RRGGBB` | Yes | Degraded / caution / quota threshold indicators. |
| `danger` | `#RRGGBB` | Yes | Disconnected / packet loss / error indicators. |

## WCAG AA Contrast Checklist (>= 4.5:1)

Built-in themes are unit-tested against WCAG 2.1 AA contrast (`4.5:1` for normal text). Verify these pairings before publishing a custom theme:

- `text` vs `background`
- `text` vs `card_bg`
- `text_muted` vs `card_bg` and `card_alt`
- `active_fg` vs `active_bg`
- `accent`, `download`, `upload`, `success`, `warning`, `danger` vs `card_bg`

Tips for readable themes:
- Keep `card_bg` slightly separated from `background` (about `6-10%` luminance difference on dark themes; pure white `#FFFFFF` on `#F1F4F7`-style paper works well on light themes).
- Avoid saturated pure neon reds (`#FF0000`) or yellows (`#FFFF00`) on dark backgrounds; softened pastel-shifted tones (like `#F87171` or `#FBBF24`) stay above `4.5:1` with far less eye strain.
- On light themes, darken yellow/amber and teal accents (`#9A5B06`, `#0F766E`, `#2E6F40`) so text and badges stay sharp on `#FFFFFF`.
- Check pairs live in the [GitHub Pages Theme Builder](https://primahagantha.github.io/speed-network-watch/#builder) before downloading your JSON.

## Complete Examples

Starter themes live in [`examples/themes/`](../../examples/themes/):
- [`cyber-slate.json`](../../examples/themes/cyber-slate.json) (dark slate with sky blue and amber)
- [`matcha-light.json`](../../examples/themes/matcha-light.json) (light sage paper with forest green and ochre)
- [`midnight-rose.json`](../../examples/themes/midnight-rose.json) (dark plum-slate with rose, sky, and mint)

```json
{
  "schema_version": 1,
  "id": "cyber-slate",
  "name": "Cyber Slate",
  "author": "primahagantha",
  "is_dark": true,
  "background": "#0E1117",
  "sidebar_bg": "#131720",
  "card_bg": "#181D27",
  "card_alt": "#222936",
  "active_bg": "#102A3A",
  "active_fg": "#7DD3FC",
  "border": "#2D3648",
  "border_soft": "#232B3A",
  "text": "#EEF2F7",
  "text_muted": "#9AA6B8",
  "accent": "#38BDF8",
  "download": "#38BDF8",
  "upload": "#FBBF24",
  "success": "#34D399",
  "warning": "#FCD34D",
  "danger": "#F87171"
}
```

## Submitting a Theme to the Community

1. Fork [`primahagantha/speed-network-watch`](https://github.com/primahagantha/speed-network-watch) and add `examples/themes/<your-id>.json`.
2. Double-check hex codes use `#RRGGBB` format and key text pairs reach `>= 4.5:1`.
3. Validate locally:
   ```powershell
   python -m json.tool examples/themes/<your-id>.json > $null
   python scripts/check-policy.py
   ```
4. Open a Pull Request following `.github/PULL_REQUEST_TEMPLATE.md` (e.g. `feat(docs): add <name> example theme`) or use the **Submit Theme or Shape** issue template.
5. Do not include personal file paths, external asset URLs, or telemetry links in theme metadata.

## Schema v2 (v0.5.0)

`schema_version: 2` is now supported alongside v1 (v1 files continue to load and are normalized to v2 internally). v2 adds:

- `font_family`, `numeric_font_family`, `font_scale_percent` (85–135), `card_radius` (0–28)
- Custom icon glyphs: `icon_download`, `icon_upload`, `icon_cpu`, `icon_ram`, `icon_gpu`, and sanitized `logo_svg`
- Widget placement: `widget_rel_x`, `widget_rel_y`, `widget_scale_percent`, `widget_bg`, `widget_dl_color`, `widget_ul_color`
- Metadata: `author_url`, `tags`, `min_app_version`

Themes are validated for WCAG AA contrast (≥ 4.5:1) across text, muted text, accent, download, upload, and active foreground. Design visually in the in-app **Shape & Theme Studio** or the [web JSON Builder](https://primahagantha.github.io/speed-network-watch/#builder), and install curated themes from the in-app **Community & Market** catalog (`community/catalog.json`). See the [full technical docs](https://primahagantha.github.io/speed-network-watch/#docs) for the complete field reference.
