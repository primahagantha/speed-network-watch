# Custom Floating Widget Shapes

Speed Network Watch lets you define custom floating widget geometries as plain JSON files with zero compilation or plugins. Drop a `.json` file into your config directory's `shapes/` folder, select `Custom` in **Settings -> Widget**, and pick your shape ID.

> Note: Built-in shapes stay unlocked for everyone. Custom JSON shapes extend the same native renderer with your preferred dimensions, padding, corner radius, opacity, and visible slots.

## Install Location

Speed Network Watch loads `*.json` files from `<config_dir>/shapes/`:

| Mode | Path |
| :--- | :--- |
| Standard Windows install | `%APPDATA%\SpeedNetworkWatch\shapes\*.json` |
| Portable mode | `<exe_dir>\speed-network-watch-data\shapes\*.json` |
| Custom `--config-dir` | `<your_path>\shapes\*.json` |

Files larger than **64 KB** and paths containing traversal segments (`..`, absolute paths, or subdirectories) are rejected safely before parsing.

## JSON Schema Reference

Every custom shape file must be a single UTF-8 JSON object (BOM tolerated on load).

| Field | Type | Required | Constraints / Default | Description |
| :--- | :--- | :---: | :--- | :--- |
| `schema_version` | `integer` | Yes | Must be `1` | Format version checked by the loader. |
| `id` | `string` | Yes | `1..=48` chars, `[a-z0-9_-]` | Unique slug used by `custom_shape_id` in `settings.json`. |
| `name` | `string` | Yes | `1..=64` chars | Human-readable label shown in the shape picker. |
| `author` | `string` | No | `0..=64` chars | Creator name or GitHub handle. |
| `description` | `string` | No | `0..=200` chars | Short summary shown in docs or tooltips. |
| `width` | `number` | Yes | Clamped to `90..=600` (logical px) | Base widget width at `100%` scale before DPI scaling. |
| `height` | `number` | Yes | Clamped to `24..=320` (logical px) | Base widget height at `100%` scale before DPI scaling. |
| `corner_radius` | `number` | Yes | Clamped to `0..=48` (px) | Outer window clip radius (`SetWindowRgn`). Use `height / 2` for a pill. |
| `show_sparkline` | `boolean` | Yes | `true` / `false` | Draws the live download/upload history trace when space allows. |
| `show_units` | `boolean` | Yes | `true` / `false` | Shows units (`Mbps`, `KB/s`, etc.) beside numeric readouts. |
| `show_cpu_ram` | `boolean` | Yes | `true` / `false` | Displays compact CPU % and RAM % system telemetry. |
| `orientation` | `string` | Yes | `"horizontal"` or `"vertical"` | Controls how enabled slots flow inside the widget frame. |
| `padding_x` | `number` | Yes | Clamped to `0..=32` (px) | Horizontal inner padding. |
| `padding_y` | `number` | Yes | Clamped to `0..=24` (px) | Vertical inner padding. |
| `border_width` | `number` | Yes | Clamped to `0..=4` (px) | Stroke width for the widget border. |
| `bg_opacity_percent` | `integer` | Yes | Clamped to `40..=100` | Background opacity percentage applied at render time. |
| `slots` | `string[]` | Yes | `1..=8` known slot IDs | Ordered list of visible elements (see table below). |

### Supported `slots` Values

| Slot | Content |
| :--- | :--- |
| `"download"` | Live download rate (bytes/s converted per active unit setting) |
| `"upload"` | Live upload rate |
| `"combined"` | Sum of download and upload rate (useful for ultra-compact bars) |
| `"sparkline"` | Rolling throughput mini-chart |
| `"cpu_ram"` | Live CPU % and RAM % strip (via `sysinfo`, zero Admin) |

## Complete Examples

Starter files are also checked into [`examples/shapes/`](../../examples/shapes/).

### Example 1: Compact Ribbon (`compact-ribbon.json`)

```json
{
  "schema_version": 1,
  "id": "compact-ribbon",
  "name": "Compact Ribbon",
  "author": "primahagantha",
  "description": "Slim horizontal pill bar showing live download and upload rates without extra chrome.",
  "width": 210,
  "height": 30,
  "corner_radius": 15,
  "show_sparkline": false,
  "show_units": true,
  "show_cpu_ram": false,
  "orientation": "horizontal",
  "padding_x": 10,
  "padding_y": 4,
  "border_width": 1,
  "bg_opacity_percent": 92,
  "slots": ["download", "upload"]
}
```

### Example 2: Streamer Bar (`streamer-bar.json`)

```json
{
  "schema_version": 1,
  "id": "streamer-bar",
  "name": "Streamer Bar",
  "author": "primahagantha",
  "description": "Wide horizontal overlay with live throughput, inline sparkline, and compact CPU/RAM strip.",
  "width": 310,
  "height": 42,
  "corner_radius": 8,
  "show_sparkline": true,
  "show_units": true,
  "show_cpu_ram": true,
  "orientation": "horizontal",
  "padding_x": 12,
  "padding_y": 6,
  "border_width": 1,
  "bg_opacity_percent": 88,
  "slots": ["download", "upload", "sparkline", "cpu_ram"]
}
```

## Validation Limits & Troubleshooting

- **Malformed JSON or wrong `schema_version`**: skipped silently with a warning in Activity Log (`logs/`). The app falls back to a built-in layout so it never crashes on launch.
- **Duplicate `id`**: avoid reusing built-in layout names or colliding with another file in `shapes/`. Keep filenames identical to `<id>.json`.
- **Clipping on narrow widths**: give at least `160 px` for horizontal `download + upload` with units, and `240 px+` if adding `sparkline` or `cpu_ram`.
- **DPI and scaling**: `width` and `height` represent logical pixels at `100%` scale. Users can resize dynamically with `Ctrl + Mouse Wheel` or the bottom-right drag grip.
- **Interactive starter builder**: build and download a valid file in the browser using the [Speed Network Watch GitHub Pages Builder](https://primahagantha.github.io/speed-network-watch/#builder).

## Submitting a Shape to the Community

1. Fork [`primahagantha/speed-network-watch`](https://github.com/primahagantha/speed-network-watch) and place your file at `examples/shapes/<your-id>.json`.
2. Ensure valid UTF-8 JSON with no personal paths, no external URLs, and filename matching `id`.
3. Verify locally with Python:
   ```powershell
   python -m json.tool examples/shapes/<your-id>.json > $null
   python scripts/check-policy.py
   ```
4. Open a Pull Request using `.github/PULL_REQUEST_TEMPLATE.md` (with commit message `feat(docs): add <name> example widget shape` or similar Conventional Commit), or share it via the **Submit Theme or Shape** issue template.
5. Attach a screenshot if possible showing the shape rendered at `100%` scale on Windows 10 or 11.

## Schema v2 — Freeform Elements & Silhouettes (v0.5.0)

`schema_version: 2` unlocks literal widget design (v1 files still load unchanged):

- `layout_mode`: `"freeform"` (absolute `x`/`y` coordinates) or `"flex"`
- `body_shape`: `roundedRect`, `capsule`, `circle`, `ellipse`, `chamfer`, `hexagon`, `octagon`, `parallelogram`, `ticket`, `arch`
- `font_family`, `font_size_pt`, `icon_style`, `download_icon`, `upload_icon`, `download_icon_svg`, `upload_icon_svg`
- `accent_color`, `border_color`, `gradient_end`
- `elements[]`: each with `id`, `kind`, `x`, `y`, `width`, `height`, `font_size`, `font_family`, `color`, `bg_color`, `align`, `format`, `prefix`, `suffix`, `text`, `icon_svg`, `corner_radius`, `opacity_percent`

Element `format` supports `auto`, `percent`, `bytesUsed`, `usedTotal`, `percentAndUsed`, `speed`, `raw` — so RAM/VRAM can show `9.2 GB` or `9.2 / 16 GB` instead of a percentage, and GPU/VRAM/disk/battery/uptime can be positioned anywhere.

Use the in-app **Shape & Theme Studio** to nudge/resize elements by pixel and save directly, the [web JSON Builder](https://primahagantha.github.io/speed-network-watch/#builder) for a visual starter, or browse ready-made freeform shapes in **Community & Market**. Full field tables live in the [technical docs](https://primahagantha.github.io/speed-network-watch/#doc-shape-v2).
