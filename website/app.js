(function () {
  "use strict";

  const THEME_STORAGE_KEY = "snw-site-theme";
  const ISSUE_URL_BASE =
    "https://github.com/primahagantha/speed-network-watch/issues/new?template=submit_theme_or_shape.yml";
  const MAX_ASSET_BYTES = 256 * 1024;
  const MAX_ICON_BYTES = 64 * 1024;
  const MAX_ELEMENTS = 64;

  const COLOR_KEYS = [
    ["background", "Background"],
    ["sidebar_bg", "Sidebar"],
    ["card_bg", "Card"],
    ["card_alt", "Card Alt"],
    ["active_bg", "Active BG"],
    ["active_fg", "Active FG"],
    ["border", "Border"],
    ["border_soft", "Border Soft"],
    ["text", "Text"],
    ["text_muted", "Muted Text"],
    ["accent", "Accent"],
    ["download", "Download"],
    ["upload", "Upload"],
    ["success", "Success"],
    ["warning", "Warning"],
    ["danger", "Danger"]
  ];

  // Exact parity with crates/speed-network-watch-core/src/custom_assets.rs::KNOWN_ELEMENT_KINDS
  const ELEMENT_KIND_GROUPS = [
    {
      label: "Speed & Throughput",
      kinds: [
        "download", "upload", "combined", "download_value", "upload_value",
        "speed_peak", "sparkline", "sparkline_ul", "dual_sparkline",
        "meter_dl", "meter_ul", "meter_combined"
      ]
    },
    {
      label: "CPU, RAM, GPU & Disk",
      kinds: [
        "cpu", "cpu_percent", "cpu_bar", "meter_cpu",
        "ram", "ram_percent", "ram_used", "ram_total", "ram_used_total", "ram_bar", "meter_ram", "cpu_ram",
        "gpu_percent", "gpu_bar", "meter_gpu", "gpu_vram", "gpu_vram_used", "gpu_vram_total", "meter_vram", "gpu_name",
        "disk_used", "disk_free", "disk_percent", "disk_bar", "swap_used", "battery_percent"
      ]
    },
    {
      label: "Network & Status",
      kinds: ["ping", "jitter", "ip_address", "gateway", "ssid", "adapter", "status_dot"]
    },
    {
      label: "Time, Brand & Layout",
      kinds: ["clock", "date", "uptime", "label", "custom_icon", "brand_logo", "divider_h", "divider_v", "chip_bg"]
    }
  ];

  const ALL_ELEMENT_KINDS = ELEMENT_KIND_GROUPS.reduce(function (acc, g) {
    return acc.concat(g.kinds);
  }, []);

  const METRIC_FORMATS = ["auto", "percent", "bytesUsed", "usedTotal", "percentAndUsed", "speed", "raw"];
  const BODY_SHAPES = [
    "roundedRect", "capsule", "circle", "ellipse", "chamfer",
    "hexagon", "octagon", "parallelogram", "ticket", "arch"
  ];
  const ICON_STYLES = ["arrows", "chevrons", "triangles", "minimal", "customGlyph", "none"];

  const THEME_PRESETS = {
    "cyber-slate": {
      id: "cyber-slate",
      name: "Cyber Slate",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: true,
      background: "#0E1117",
      sidebar_bg: "#131720",
      card_bg: "#181D27",
      card_alt: "#222936",
      active_bg: "#102A3A",
      active_fg: "#7DD3FC",
      border: "#2D3648",
      border_soft: "#232B3A",
      text: "#EEF2F7",
      text_muted: "#9AA6B8",
      accent: "#38BDF8",
      download: "#38BDF8",
      upload: "#FBBF24",
      success: "#34D399",
      warning: "#FCD34D",
      danger: "#F87171",
      font_family: "Inter",
      numeric_font_family: "JetBrains Mono",
      font_scale_percent: 100,
      card_radius: 12,
      icon_download: "▼",
      icon_upload: "▲",
      icon_cpu: "◈",
      icon_ram: "▤",
      icon_gpu: "✦",
      widget_bg: "",
      widget_dl_color: "",
      widget_ul_color: "",
      widget_rel_x: 0.94,
      widget_rel_y: 0.02,
      widget_scale_percent: 100,
      logo_svg: ""
    },
    "aurora-borealis": {
      id: "aurora-borealis",
      name: "Aurora Borealis",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: true,
      background: "#0B1220",
      sidebar_bg: "#080D18",
      card_bg: "#121C30",
      card_alt: "#182640",
      active_bg: "#1D3B4A",
      active_fg: "#5EEAD4",
      border: "#233550",
      border_soft: "#19283F",
      text: "#F1F5F9",
      text_muted: "#A5B8CE",
      accent: "#2DD4BF",
      download: "#34D399",
      upload: "#A78BFA",
      success: "#4ADE80",
      warning: "#FBBF24",
      danger: "#FB7185",
      font_family: "Inter",
      numeric_font_family: "JetBrains Mono",
      font_scale_percent: 100,
      card_radius: 16,
      icon_download: "▾",
      icon_upload: "▴",
      icon_cpu: "◈",
      icon_ram: "▤",
      icon_gpu: "✦",
      widget_bg: "#0B1220",
      widget_dl_color: "#34D399",
      widget_ul_color: "#A78BFA",
      widget_rel_x: 0.92,
      widget_rel_y: 0.92,
      widget_scale_percent: 95,
      logo_svg: ""
    },
    "matcha-light": {
      id: "matcha-light",
      name: "Matcha Light",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: false,
      background: "#F4F6F0",
      sidebar_bg: "#FAFCF8",
      card_bg: "#FFFFFF",
      card_alt: "#E9EFE3",
      active_bg: "#DCEBD9",
      active_fg: "#1E5631",
      border: "#C5D1BF",
      border_soft: "#DCE4D7",
      text: "#18211A",
      text_muted: "#4B594D",
      accent: "#2E6F40",
      download: "#2E6F40",
      upload: "#9A5B06",
      success: "#1E6B3A",
      warning: "#8A4F08",
      danger: "#B42318",
      font_family: "Segoe UI",
      numeric_font_family: "Cascadia Mono",
      font_scale_percent: 100,
      card_radius: 12,
      icon_download: "↓",
      icon_upload: "↑",
      icon_cpu: "◈",
      icon_ram: "▤",
      icon_gpu: "✦",
      widget_bg: "#FFFFFF",
      widget_dl_color: "#2E6F40",
      widget_ul_color: "#9A5B06",
      widget_rel_x: 0.94,
      widget_rel_y: 0.03,
      widget_scale_percent: 100,
      logo_svg: ""
    },
    "midnight-rose": {
      id: "midnight-rose",
      name: "Midnight Rose",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: true,
      background: "#12101A",
      sidebar_bg: "#181523",
      card_bg: "#1E1B2B",
      card_alt: "#282439",
      active_bg: "#3B1A2E",
      active_fg: "#FDA4AF",
      border: "#36304B",
      border_soft: "#2A253C",
      text: "#F5F2FA",
      text_muted: "#ABA4BE",
      accent: "#FB7185",
      download: "#7DD3FC",
      upload: "#FCD34D",
      success: "#6EE7B7",
      warning: "#FDBA74",
      danger: "#FDA4AF",
      font_family: "Segoe UI",
      numeric_font_family: "Consolas",
      font_scale_percent: 100,
      card_radius: 14,
      icon_download: "▼",
      icon_upload: "▲",
      icon_cpu: "◈",
      icon_ram: "▤",
      icon_gpu: "✦",
      widget_bg: "",
      widget_dl_color: "",
      widget_ul_color: "",
      widget_rel_x: 0.94,
      widget_rel_y: 0.02,
      widget_scale_percent: 100,
      logo_svg: ""
    },
    "solar-paper": {
      id: "solar-paper",
      name: "Solar Paper",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: false,
      background: "#FBF7EE",
      sidebar_bg: "#F4EDE0",
      card_bg: "#FFFFFF",
      card_alt: "#F0E8D8",
      active_bg: "#E6DAC2",
      active_fg: "#7C2D12",
      border: "#D6CBB3",
      border_soft: "#E6DEC8",
      text: "#1F1B16",
      text_muted: "#574D40",
      accent: "#B45309",
      download: "#0F766E",
      upload: "#B45309",
      success: "#166534",
      warning: "#92400E",
      danger: "#B91C1C",
      font_family: "Segoe UI",
      numeric_font_family: "JetBrains Mono",
      font_scale_percent: 100,
      card_radius: 10,
      icon_download: "↓",
      icon_upload: "↑",
      icon_cpu: "◈",
      icon_ram: "▤",
      icon_gpu: "✦",
      widget_bg: "",
      widget_dl_color: "",
      widget_ul_color: "",
      widget_rel_x: 0.94,
      widget_rel_y: 0.02,
      widget_scale_percent: 100,
      logo_svg: ""
    },
    "amber-crt": {
      id: "amber-crt",
      name: "Amber CRT",
      author: "primahagantha",
      author_url: "https://github.com/primahagantha",
      min_app_version: "0.5.0",
      is_dark: true,
      background: "#120E06",
      sidebar_bg: "#191308",
      card_bg: "#21190B",
      card_alt: "#2D220F",
      active_bg: "#3B2B0E",
      active_fg: "#FCD34D",
      border: "#4B3715",
      border_soft: "#36270E",
      text: "#FDE68A",
      text_muted: "#D4A857",
      accent: "#F59E0B",
      download: "#FCD34D",
      upload: "#FB923C",
      success: "#86EFAC",
      warning: "#FDE047",
      danger: "#FCA5A5",
      font_family: "Consolas",
      numeric_font_family: "Consolas",
      font_scale_percent: 98,
      card_radius: 6,
      icon_download: "▾",
      icon_upload: "▴",
      icon_cpu: "C",
      icon_ram: "R",
      icon_gpu: "G",
      widget_bg: "#120E06",
      widget_dl_color: "#FCD34D",
      widget_ul_color: "#FB923C",
      widget_rel_x: 0.02,
      widget_rel_y: 0.02,
      widget_scale_percent: 100,
      logo_svg: ""
    }
  };

  function makeEl(id, kind, x, y, width, height, extra) {
    return Object.assign({
      id: id,
      kind: kind,
      x: x,
      y: y,
      width: width,
      height: height,
      font_size: 0,
      font_family: "",
      color: "",
      bg_color: "",
      align: "left",
      format: "auto",
      prefix: "",
      suffix: "",
      text: "",
      corner_radius: 6,
      opacity_percent: 100
    }, extra || {});
  }

  const SHAPE_PRESETS = {
    "gpu-ram-deck": {
      id: "gpu-ram-deck",
      name: "GPU & RAM Deck",
      author: "primahagantha",
      description: "Freeform v2 deck with live speed, dual sparkline, raw GB RAM usage, GPU %, and ping.",
      width: 296,
      height: 86,
      corner_radius: 12,
      show_sparkline: true,
      show_units: true,
      show_cpu_ram: true,
      orientation: "horizontal",
      padding_x: 10,
      padding_y: 6,
      border_width: 1,
      bg_opacity_percent: 94,
      slots: ["download", "upload", "dual_sparkline", "ram_used_total", "gpu_percent"],
      layout_mode: "freeform",
      body_shape: "roundedRect",
      accent_color: "#2DD4BF",
      border_color: "#28303A",
      gradient_end: "#0D1522",
      font_family: "Segoe UI",
      font_size_pt: 11,
      icon_style: "triangles",
      download_icon: "▼",
      upload_icon: "▲",
      elements: [
        makeEl("bg-chip", "chip_bg", 8, 8, 134, 70, { bg_color: "#1B2432", corner_radius: 8, opacity_percent: 80 }),
        makeEl("dot", "status_dot", 16, 17, 10, 10, { color: "#34D399" }),
        makeEl("dl", "download", 29, 12, 108, 20, { color: "#2DD4BF", font_size: 12 }),
        makeEl("ul", "upload", 29, 32, 108, 20, { color: "#F59E0B", font_size: 12 }),
        makeEl("sp", "dual_sparkline", 16, 54, 118, 18, { color: "#2DD4BF" }),
        makeEl("sep", "divider_v", 150, 12, 2, 62, { bg_color: "#2D3648" }),
        makeEl("ram", "ram_used_total", 160, 12, 126, 18, { format: "usedTotal", prefix: "RAM ", color: "#E2E8F0", font_size: 10.5 }),
        makeEl("ram-bar", "meter_ram", 160, 30, 126, 6, { color: "#38BDF8", corner_radius: 3 }),
        makeEl("gpu", "gpu_percent", 160, 42, 76, 18, { format: "percent", prefix: "GPU ", color: "#A78BFA", font_size: 10.5 }),
        makeEl("ping", "ping", 236, 42, 50, 18, { align: "right", color: "#34D399", font_size: 10 }),
        makeEl("clk", "clock", 160, 62, 126, 16, { color: "#94A3B8", font_size: 9.5 })
      ]
    },
    "capsule-hud": {
      id: "capsule-hud",
      name: "Capsule HUD",
      author: "primahagantha",
      description: "Sleek pill capsule with brand mark, live DL/UL, and raw GB RAM chip.",
      width: 274,
      height: 36,
      corner_radius: 18,
      show_sparkline: false,
      show_units: true,
      show_cpu_ram: true,
      orientation: "horizontal",
      padding_x: 12,
      padding_y: 4,
      border_width: 1,
      bg_opacity_percent: 94,
      slots: ["brand_logo", "download", "upload", "ram_used"],
      layout_mode: "freeform",
      body_shape: "capsule",
      accent_color: "#38BDF8",
      border_color: "#2C3E50",
      gradient_end: "#101B29",
      font_family: "Segoe UI",
      font_size_pt: 10.5,
      icon_style: "chevrons",
      download_icon: "▾",
      upload_icon: "▴",
      elements: [
        makeEl("logo", "brand_logo", 10, 9, 18, 18),
        makeEl("dl", "download", 34, 8, 82, 20, { color: "#2DD4BF", font_size: 11 }),
        makeEl("ul", "upload", 118, 8, 82, 20, { color: "#FBBF24", font_size: 11 }),
        makeEl("ram", "ram_used", 202, 8, 62, 20, { format: "bytesUsed", align: "right", color: "#94A3B8", font_size: 10 })
      ]
    },
    "streamer-bar": {
      id: "streamer-bar",
      name: "Streamer Bar",
      author: "primahagantha",
      description: "Wide horizontal overlay with live throughput, inline sparkline, and compact CPU/RAM strip.",
      width: 310,
      height: 42,
      corner_radius: 8,
      show_sparkline: true,
      show_units: true,
      show_cpu_ram: true,
      orientation: "horizontal",
      padding_x: 12,
      padding_y: 6,
      border_width: 1,
      bg_opacity_percent: 88,
      slots: ["download", "upload", "sparkline", "cpu_ram"],
      layout_mode: "flex",
      body_shape: "roundedRect",
      accent_color: "#2DD4BF",
      border_color: "",
      gradient_end: "",
      font_family: "Segoe UI",
      font_size_pt: 11,
      icon_style: "arrows",
      download_icon: "↓",
      upload_icon: "↑",
      elements: [
        makeEl("dl", "download", 12, 10, 94, 22, { color: "#2DD4BF" }),
        makeEl("ul", "upload", 108, 10, 94, 22, { color: "#F59E0B" }),
        makeEl("sp", "sparkline", 204, 12, 46, 18, { color: "#2DD4BF" }),
        makeEl("cr", "cpu_ram", 254, 12, 48, 18, { color: "#9CA7B5", font_size: 9.5 })
      ]
    },
    "compact-ribbon": {
      id: "compact-ribbon",
      name: "Compact Ribbon",
      author: "primahagantha",
      description: "Slim horizontal pill bar showing live download and upload rates without extra chrome.",
      width: 176,
      height: 30,
      corner_radius: 15,
      show_sparkline: false,
      show_units: true,
      show_cpu_ram: false,
      orientation: "horizontal",
      padding_x: 10,
      padding_y: 4,
      border_width: 1,
      bg_opacity_percent: 92,
      slots: ["download", "upload"],
      layout_mode: "flex",
      body_shape: "capsule",
      accent_color: "#2DD4BF",
      border_color: "",
      gradient_end: "",
      font_family: "Segoe UI",
      font_size_pt: 10.5,
      icon_style: "arrows",
      download_icon: "↓",
      upload_icon: "↑",
      elements: [
        makeEl("dl", "download", 12, 5, 76, 20, { color: "#2DD4BF" }),
        makeEl("ul", "upload", 92, 5, 76, 20, { color: "#F59E0B" })
      ]
    },
    "mini-vertical": {
      id: "mini-vertical",
      name: "Mini Vertical",
      author: "primahagantha",
      description: "Compact vertical stack sized for narrow side margins and secondary portrait monitors.",
      width: 124,
      height: 94,
      corner_radius: 12,
      show_sparkline: true,
      show_units: true,
      show_cpu_ram: true,
      orientation: "vertical",
      padding_x: 10,
      padding_y: 8,
      border_width: 1,
      bg_opacity_percent: 94,
      slots: ["download", "upload", "sparkline", "cpu_ram"],
      layout_mode: "flex",
      body_shape: "roundedRect",
      accent_color: "#2DD4BF",
      border_color: "",
      gradient_end: "",
      font_family: "Segoe UI",
      font_size_pt: 10.5,
      icon_style: "arrows",
      download_icon: "↓",
      upload_icon: "↑",
      elements: [
        makeEl("dl", "download", 10, 8, 104, 20, { color: "#2DD4BF" }),
        makeEl("ul", "upload", 10, 30, 104, 20, { color: "#F59E0B" }),
        makeEl("sp", "sparkline", 10, 52, 104, 16, { color: "#2DD4BF" }),
        makeEl("cr", "cpu_ram", 10, 70, 104, 16, { color: "#9CA7B5", font_size: 9.5 })
      ]
    }
  };

  function safeSlug(raw, fallback) {
    const cleaned = String(raw || "")
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 64);
    return cleaned || fallback;
  }

  function sanitizeFontCss(raw) {
    const cleaned = String(raw || "")
      .replace(/[^A-Za-z0-9 _.-]/g, "")
      .trim()
      .slice(0, 48);
    return cleaned || "Segoe UI";
  }

  // Strictly parses #RGB, RGB, #RRGGBB, or RRGGBB. Returns null if invalid.
  function parseHexStrict(raw) {
    const s = String(raw || "").trim().replace(/^#/, "");
    if (/^[0-9a-fA-F]{6}$/.test(s)) {
      return "#" + s.toUpperCase();
    }
    if (/^[0-9a-fA-F]{3}$/.test(s)) {
      return ("#" + s[0] + s[0] + s[1] + s[1] + s[2] + s[2]).toUpperCase();
    }
    return null;
  }

  function normalizeHex(raw, fallback) {
    return parseHexStrict(raw) || fallback;
  }

  function isSafeHex(val) {
    return /^#[0-9A-Fa-f]{6}$/.test(String(val || ""));
  }

  function clamp(num, lo, hi, fallback) {
    const n = Number(num);
    if (!Number.isFinite(n)) return fallback;
    return Math.min(hi, Math.max(lo, Math.round(n)));
  }

  function clampFloat(num, lo, hi, fallback) {
    const n = Number(num);
    if (!Number.isFinite(n)) return fallback;
    return Math.min(hi, Math.max(lo, Math.round(n * 100) / 100));
  }

  function channelLinear(byte) {
    const c = (byte & 255) / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  }

  function contrastRatio(hexA, hexB) {
    if (!isSafeHex(hexA) || !isSafeHex(hexB)) return 1;
    const a = parseInt(hexA.slice(1), 16);
    const b = parseInt(hexB.slice(1), 16);
    const l1 = 0.2126 * channelLinear(a >> 16) + 0.7152 * channelLinear(a >> 8) + 0.0722 * channelLinear(a);
    const l2 = 0.2126 * channelLinear(b >> 16) + 0.7152 * channelLinear(b >> 8) + 0.0722 * channelLinear(b);
    return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
  }

  function escapeHtml(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function sanitizeSvgInput(raw) {
    const s = String(raw || "").trim();
    if (!s) return "";
    if (s.length > 16384) return "";
    if (!/<svg[\s>]/i.test(s)) return "";
    if (/<script|on[a-z]+\s*=|foreignObject|javascript:|xlink:href\s*=\s*["']https?:/i.test(s)) return "";
    return s;
  }

  function setStatus(el, msg, isErr) {
    if (!el) return;
    el.textContent = msg;
    el.style.color = isErr ? "var(--danger)" : "var(--success)";
    if (msg) {
      window.clearTimeout(el._timer);
      el._timer = window.setTimeout(function () { el.textContent = ""; }, 3600);
    }
  }

  function byteLen(str) {
    if (typeof TextEncoder !== "undefined") return new TextEncoder().encode(str).length;
    return str.length;
  }

  function formatBytesLabel(n) {
    const kb = (n / 1024).toFixed(1);
    return kb + " KB / 128 KB";
  }

  function downloadJson(filename, obj) {
    const blob = new Blob([JSON.stringify(obj, null, 2) + "\n"], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function copyText(text, statusEl, okMsg) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () {
        setStatus(statusEl, okMsg);
      }).catch(function () {
        setStatus(statusEl, "Clipboard blocked by browser.", true);
      });
    } else {
      setStatus(statusEl, "Clipboard API unavailable.", true);
    }
  }

  function submitToMarket(kind, obj, statusEl) {
    const json = JSON.stringify(obj, null, 2);
    const title = encodeURIComponent("[" + kind + "] " + obj.name + " (" + obj.id + ")");
    const bodyText = "### " + kind + " Submission (Schema v2)\n\n```json\n" + json + "\n```\n";
    const fullUrl = ISSUE_URL_BASE + "&title=" + title + "&body=" + encodeURIComponent(bodyText);
    if (fullUrl.length <= 7200) {
      window.open(fullUrl, "_blank", "noopener,noreferrer");
      setStatus(statusEl, "Opened GitHub submission form.");
    } else {
      copyText(json, statusEl, "JSON copied (too large for URL). Paste into GitHub form.");
      window.open(ISSUE_URL_BASE + "&title=" + title, "_blank", "noopener,noreferrer");
    }
  }

  function bodyShapeStyle(shape, radius) {
    const r = Number(radius) || 0;
    switch (shape) {
      case "capsule": return { borderRadius: "999px", clipPath: "none" };
      case "circle": return { borderRadius: "50%", clipPath: "none" };
      case "ellipse": return { borderRadius: "50% / 50%", clipPath: "none" };
      case "chamfer": return { borderRadius: "0px", clipPath: "polygon(12px 0, calc(100% - 12px) 0, 100% 12px, 100% calc(100% - 12px), calc(100% - 12px) 100%, 12px 100%, 0 calc(100% - 12px), 0 12px)" };
      case "hexagon": return { borderRadius: "0px", clipPath: "polygon(10% 0, 90% 0, 100% 50%, 90% 100%, 10% 100%, 0 50%)" };
      case "octagon": return { borderRadius: "0px", clipPath: "polygon(22% 0, 78% 0, 100% 22%, 100% 78%, 78% 100%, 22% 100%, 0 78%, 0 22%)" };
      case "parallelogram": return { borderRadius: "4px", clipPath: "polygon(12px 0, 100% 0, calc(100% - 12px) 100%, 0 100%)" };
      case "ticket": return { borderRadius: r + "px", clipPath: "polygon(0 0, 100% 0, 100% 35%, calc(100% - 6px) 50%, 100% 65%, 100% 100%, 0 100%, 0 65%, 6px 50%, 0 35%)" };
      case "arch": return { borderRadius: Math.max(r, 24) + "px " + Math.max(r, 24) + "px 6px 6px", clipPath: "none" };
      default: return { borderRadius: r + "px", clipPath: "none" };
    }
  }

  function hexToRgba(hex, pct) {
    const h = normalizeHex(hex, "#15181C");
    const n = parseInt(h.slice(1), 16);
    const a = Math.max(0.2, Math.min(1, Number(pct) / 100));
    return "rgba(" + ((n >> 16) & 255) + ", " + ((n >> 8) & 255) + ", " + (n & 255) + ", " + a.toFixed(2) + ")";
  }

  // ---- Site theme switcher ----
  const root = document.documentElement;
  const toggleBtn = document.getElementById("theme-toggle");
  function applySiteTheme(mode) {
    const isLight = mode === "light";
    root.setAttribute("data-theme", isLight ? "light" : "dark");
    if (toggleBtn) {
      const sun = toggleBtn.querySelector(".icon-sun");
      const moon = toggleBtn.querySelector(".icon-moon");
      if (sun) sun.style.display = isLight ? "none" : "block";
      if (moon) moon.style.display = isLight ? "block" : "none";
      const label = isLight ? "Switch to dark theme" : "Switch to light theme";
      toggleBtn.setAttribute("aria-label", label);
      toggleBtn.setAttribute("title", label);
    }
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute("content", isLight ? "#F1F4F7" : "#0F1216");
  }
  let initialTheme = window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === "light" || saved === "dark") initialTheme = saved;
  } catch (_) {}
  applySiteTheme(initialTheme);
  if (toggleBtn) {
    toggleBtn.addEventListener("click", function () {
      const next = root.getAttribute("data-theme") === "light" ? "dark" : "light";
      applySiteTheme(next);
      try { localStorage.setItem(THEME_STORAGE_KEY, next); } catch (_) {}
    });
  }

  // ---- Hero widget switcher ----
  const heroWidget = document.getElementById("hero-widget");
  document.querySelectorAll("[data-hero-shape]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const mode = btn.getAttribute("data-hero-shape");
      document.querySelectorAll("[data-hero-shape]").forEach(function (b) {
        b.classList.toggle("is-active", b === btn);
      });
      if (!heroWidget) return;
      heroWidget.className = "hero-widget shape-" + mode;
      if (mode === "twoRow") {
        heroWidget.innerHTML = '<div><span class="dl">&#9660;</span> <strong>84.2</strong> <span style="opacity:.7">Mbps</span></div><div><span class="ul">&#9650;</span> <strong>22.6</strong> <span style="opacity:.7">Mbps</span></div>';
      } else if (mode === "pill") {
        heroWidget.innerHTML = '<span style="width:7px;height:7px;border-radius:999px;background:#34d399;display:inline-block"></span><span class="dl">&#9660; 84.2</span><span class="ul">&#9650; 22.6</span><span style="opacity:.65">Mbps</span>';
      } else {
        heroWidget.innerHTML = '<span class="dl">&#9660; 84.2</span><span style="opacity:.35">|</span><span class="ul">&#9650; 22.6</span><span style="opacity:.35">|</span><span style="opacity:.75">GPU 24%</span>';
      }
    });
  });

  // ---- Preview tabs with fallback ----
  document.querySelectorAll("[data-preview-tab]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const target = btn.getAttribute("data-preview-tab");
      document.querySelectorAll("[data-preview-tab]").forEach(function (b) {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      document.querySelectorAll("[data-preview-panel]").forEach(function (panel) {
        panel.classList.toggle("is-active", panel.getAttribute("data-preview-panel") === target);
      });
    });
  });
  document.querySelectorAll(".preview-panel .preview-img").forEach(function (img) {
    const panel = img.closest(".preview-panel");
    const markFallback = function () { if (panel) panel.classList.add("is-fallback"); };
    const markLoaded = function () { if (panel) panel.classList.remove("is-fallback"); };
    img.addEventListener("error", markFallback);
    img.addEventListener("load", markLoaded);
    if (img.complete && img.naturalWidth === 0) markFallback();
  });

  // ---- Builder mode tabs ----
  let activeBuilderMode = "theme";
  document.querySelectorAll("[data-builder-tab]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      activeBuilderMode = btn.getAttribute("data-builder-tab");
      document.querySelectorAll("[data-builder-tab]").forEach(function (b) {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      document.querySelectorAll("[data-builder-pane]").forEach(function (pane) {
        pane.classList.toggle("is-active", pane.getAttribute("data-builder-pane") === activeBuilderMode);
      });
    });
  });

  // ---- Shared JSON Import Modal ----
  const importModal = document.getElementById("json-import-modal");
  const importTextarea = document.getElementById("json-import-text");
  const importErr = document.getElementById("json-import-error");
  const importTitle = document.getElementById("json-import-title");
  let importTargetMode = "theme";

  function openImportModal(mode) {
    importTargetMode = mode;
    if (importTitle) importTitle.textContent = mode === "theme" ? "Import Theme JSON (v1 / v2)" : "Import Shape JSON (v1 / v2)";
    if (importErr) importErr.textContent = "";
    if (importTextarea) importTextarea.value = "";
    if (importModal) {
      if (typeof importModal.showModal === "function") importModal.showModal();
      else importModal.setAttribute("open", "");
    }
  }
  function closeImportModal() {
    if (!importModal) return;
    if (typeof importModal.close === "function" && importModal.open) importModal.close();
    else importModal.removeAttribute("open");
  }
  const importCloseBtn = document.getElementById("json-import-cancel");
  if (importCloseBtn) importCloseBtn.addEventListener("click", closeImportModal);
  const importCloseX = document.getElementById("json-import-close-x");
  if (importCloseX) importCloseX.addEventListener("click", closeImportModal);
  // Light-dismiss fallback for browsers without <dialog closedby="any">
  if (importModal && !("closedBy" in HTMLDialogElement.prototype)) {
    importModal.addEventListener("click", function (e) {
      if (e.target !== importModal) return;
      const rect = importModal.getBoundingClientRect();
      const inside = rect.top <= e.clientY && e.clientY <= rect.top + rect.height && rect.left <= e.clientX && e.clientX <= rect.left + rect.width;
      if (!inside) closeImportModal();
    });
  }

  // ---- Helper: bind a validated hex input + picker pair ----
  function createHexRow(label, initialVal, allowEmpty, onChange) {
    const wrap = document.createElement("div");
    wrap.className = "field";
    const lbl = document.createElement("label");
    lbl.textContent = label;
    const row = document.createElement("div");
    row.className = "color-input-row";
    const picker = document.createElement("input");
    picker.type = "color";
    picker.value = normalizeHex(initialVal, "#2DD4BF");
    const text = document.createElement("input");
    text.type = "text";
    text.maxLength = 7;
    text.placeholder = allowEmpty ? "auto" : "#RRGGBB";
    text.value = initialVal ? normalizeHex(initialVal, initialVal) : "";
    const err = document.createElement("span");
    err.className = "field-error";

    picker.addEventListener("input", function () {
      const hex = picker.value.toUpperCase();
      text.value = hex;
      text.classList.remove("is-invalid");
      err.textContent = "";
      onChange(hex);
    });
    text.addEventListener("input", function () {
      const raw = text.value.trim();
      if (allowEmpty && !raw) {
        text.classList.remove("is-invalid");
        err.textContent = "";
        onChange("");
        return;
      }
      const parsed = parseHexStrict(raw);
      if (parsed) {
        text.classList.remove("is-invalid");
        err.textContent = "";
        picker.value = parsed;
        onChange(parsed);
      } else {
        text.classList.add("is-invalid");
        err.textContent = "Use #RGB or #RRGGBB";
      }
    });
    text.addEventListener("blur", function () {
      const raw = text.value.trim();
      if (allowEmpty && !raw) return;
      const parsed = parseHexStrict(raw);
      if (parsed) {
        text.value = parsed;
        text.classList.remove("is-invalid");
        err.textContent = "";
      }
    });

    row.appendChild(picker);
    row.appendChild(text);
    wrap.appendChild(lbl);
    wrap.appendChild(row);
    wrap.appendChild(err);
    return wrap;
  }

  // =========================================================================
  // THEME STUDIO v2
  // =========================================================================
  const themeState = Object.assign({}, THEME_PRESETS["cyber-slate"]);
  const themeColorsHost = document.getElementById("theme-color-fields");
  const themeJsonOut = document.getElementById("theme-json-out");
  const themeBytes = document.getElementById("theme-bytes");
  const themeStatus = document.getElementById("theme-status");
  const themeLiveCard = document.getElementById("theme-live-card");
  const contrastList = document.getElementById("theme-contrast-list");

  const themeFieldMap = {
    id: "theme-id",
    name: "theme-name",
    author: "theme-author",
    author_url: "theme-author-url",
    min_app_version: "theme-min-ver",
    is_dark: "theme-is-dark",
    font_family: "theme-font",
    numeric_font_family: "theme-numfont",
    font_scale_percent: "theme-scale",
    card_radius: "theme-radius",
    icon_download: "theme-icon-dl",
    icon_upload: "theme-icon-ul",
    icon_cpu: "theme-icon-cpu",
    icon_ram: "theme-icon-ram",
    icon_gpu: "theme-icon-gpu",
    widget_rel_x: "theme-wx",
    widget_rel_y: "theme-wy",
    widget_scale_percent: "theme-wscale",
    logo_svg: "theme-logo-svg"
  };

  function buildThemeObject() {
    const obj = {
      schema_version: 2,
      id: safeSlug(themeState.id, "custom-theme"),
      name: String(themeState.name || "Custom Theme").trim().slice(0, 64),
      author: String(themeState.author || "").trim().slice(0, 64),
      author_url: String(themeState.author_url || "").trim().startsWith("https://github.com/") ? String(themeState.author_url).trim() : "",
      min_app_version: String(themeState.min_app_version || "0.5.0").trim().slice(0, 16),
      is_dark: Boolean(themeState.is_dark)
    };
    COLOR_KEYS.forEach(function (pair) {
      obj[pair[0]] = normalizeHex(themeState[pair[0]], "#000000");
    });
    obj.font_family = sanitizeFontCss(themeState.font_family);
    obj.numeric_font_family = sanitizeFontCss(themeState.numeric_font_family);
    obj.font_scale_percent = clamp(themeState.font_scale_percent, 85, 135, 100);
    obj.card_radius = clamp(themeState.card_radius, 0, 28, 12);
    obj.icon_download = String(themeState.icon_download || "▼").slice(0, 8);
    obj.icon_upload = String(themeState.icon_upload || "▲").slice(0, 8);
    obj.icon_cpu = String(themeState.icon_cpu || "◈").slice(0, 8);
    obj.icon_ram = String(themeState.icon_ram || "▤").slice(0, 8);
    obj.icon_gpu = String(themeState.icon_gpu || "✦").slice(0, 8);
    if (themeState.widget_bg && parseHexStrict(themeState.widget_bg)) obj.widget_bg = parseHexStrict(themeState.widget_bg);
    if (themeState.widget_dl_color && parseHexStrict(themeState.widget_dl_color)) obj.widget_dl_color = parseHexStrict(themeState.widget_dl_color);
    if (themeState.widget_ul_color && parseHexStrict(themeState.widget_ul_color)) obj.widget_ul_color = parseHexStrict(themeState.widget_ul_color);
    obj.widget_rel_x = clampFloat(themeState.widget_rel_x, 0, 1, 0.94);
    obj.widget_rel_y = clampFloat(themeState.widget_rel_y, 0, 1, 0.02);
    obj.widget_scale_percent = clamp(themeState.widget_scale_percent, 70, 150, 100);
    const svg = sanitizeSvgInput(themeState.logo_svg);
    if (svg) obj.logo_svg = svg;
    if (themeState.logo_image) obj.logo_image = themeState.logo_image;
    return obj;
  }

  function renderThemeColorFields() {
    if (!themeColorsHost) return;
    themeColorsHost.innerHTML = "";
    COLOR_KEYS.forEach(function (pair) {
      themeColorsHost.appendChild(createHexRow(pair[1], themeState[pair[0]], false, function (hex) {
        themeState[pair[0]] = hex;
        updateThemePreview();
      }));
    });
    const wHost = document.getElementById("theme-widget-color-fields");
    if (wHost) {
      wHost.innerHTML = "";
      [["widget_bg", "Widget BG (opt)"], ["widget_dl_color", "Widget DL (opt)"], ["widget_ul_color", "Widget UL (opt)"]].forEach(function (pair) {
        wHost.appendChild(createHexRow(pair[1], themeState[pair[0]] || "", true, function (hex) {
          themeState[pair[0]] = hex;
          updateThemePreview();
        }));
      });
    }
  }

  function updateThemePreview() {
    const t = buildThemeObject();
    const json = JSON.stringify(t, null, 2);
    if (themeJsonOut) themeJsonOut.textContent = json;
    if (themeBytes) {
      const len = byteLen(json);
      themeBytes.textContent = formatBytesLabel(len);
      themeBytes.style.color = len > MAX_ASSET_BYTES ? "var(--danger)" : "var(--text-muted)";
    }
    if (themeLiveCard) {
      const uiFont = escapeHtml(sanitizeFontCss(t.font_family));
      const numFont = escapeHtml(sanitizeFontCss(t.numeric_font_family));
      const rad = clamp(t.card_radius, 0, 28, 12);
      const scaleRem = (t.font_scale_percent / 100).toFixed(2);
      themeLiveCard.style.background = t.background;
      themeLiveCard.style.borderColor = t.border;
      themeLiveCard.style.color = t.text;
      themeLiveCard.style.fontFamily = '"' + uiFont + '", var(--font-ui)';
      themeLiveCard.style.borderRadius = rad + "px";
      themeLiveCard.innerHTML =
        '<div style="display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid ' + t.border_soft + ';padding-bottom:.45rem">' +
          '<span style="display:inline-flex;align-items:center;gap:.45rem">' +
            (t.logo_image ? '<img src="' + escapeHtml(t.logo_image) + '" alt="" width="20" height="20" style="border-radius:4px;object-fit:contain" />' : '') +
            '<strong style="font-size:' + (0.9 * scaleRem).toFixed(2) + 'rem">' + escapeHtml(t.name) + '</strong>' +
          '</span>' +
          '<span style="font-size:.7rem;padding:.12rem .45rem;border-radius:999px;background:' + t.active_bg + ';color:' + t.active_fg + ';font-weight:700">v2 &middot; ' + uiFont + '</span>' +
        '</div>' +
        '<div class="theme-live-grid">' +
          '<div style="background:' + t.sidebar_bg + ';border:1px solid ' + t.border_soft + ';border-radius:' + Math.max(4, rad - 4) + 'px;padding:.45rem;font-size:.76rem">' +
            '<div style="background:' + t.active_bg + ';color:' + t.active_fg + ';padding:.22rem .4rem;border-radius:5px;font-weight:600;margin-bottom:.22rem">Home</div>' +
            '<div style="color:' + t.text_muted + ';padding:.16rem .4rem">Speed Test</div>' +
            '<div style="color:' + t.text_muted + ';padding:.16rem .4rem">Wi-Fi</div>' +
            '<div style="color:' + t.text_muted + ';padding:.16rem .4rem">Market</div>' +
          '</div>' +
          '<div style="background:' + t.card_bg + ';border:1px solid ' + t.border + ';border-radius:' + Math.max(4, rad - 2) + 'px;padding:.65rem">' +
            '<div style="display:flex;justify-content:space-between;gap:.5rem;margin-bottom:.45rem;flex-wrap:wrap">' +
              '<div><div style="font-size:.68rem;color:' + t.text_muted + '">' + escapeHtml(t.icon_download) + ' DOWNLOAD</div><div style="font-family:\'' + numFont + '\',monospace;font-weight:700;font-size:1.05rem;color:' + t.download + '">84.2 Mbps</div></div>' +
              '<div><div style="font-size:.68rem;color:' + t.text_muted + '">' + escapeHtml(t.icon_upload) + ' UPLOAD</div><div style="font-family:\'' + numFont + '\',monospace;font-weight:700;font-size:1.05rem;color:' + t.upload + '">22.6 Mbps</div></div>' +
            '</div>' +
            '<div style="display:flex;gap:.35rem;align-items:center;font-size:.72rem;flex-wrap:wrap">' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.1rem .38rem;border-radius:4px;color:' + t.text_muted + '">' + escapeHtml(t.icon_cpu) + ' 12%</span>' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.1rem .38rem;border-radius:4px;color:' + t.text_muted + '">' + escapeHtml(t.icon_ram) + ' 9.2/16 GB</span>' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.1rem .38rem;border-radius:4px;color:' + t.text_muted + '">' + escapeHtml(t.icon_gpu) + ' 28%</span>' +
              '<span style="margin-left:auto;color:' + t.accent + ';font-weight:600">OK</span>' +
            '</div>' +
          '</div>' +
        '</div>';
    }
    if (contrastList) {
      const checks = [
        ["text/bg", t.text, t.background],
        ["text/card", t.text, t.card_bg],
        ["muted/card", t.text_muted, t.card_bg],
        ["muted/sidebar", t.text_muted, t.sidebar_bg],
        ["active fg/bg", t.active_fg, t.active_bg],
        ["accent/card", t.accent, t.card_bg],
        ["dl/card", t.download, t.card_bg],
        ["ul/card", t.upload, t.card_bg],
        ["ok/alt", t.success, t.card_alt],
        ["danger/alt", t.danger, t.card_alt]
      ];
      contrastList.innerHTML = checks.map(function (c) {
        const ratio = contrastRatio(c[1], c[2]);
        const pass = ratio >= 4.5;
        return '<div class="contrast-item"><span>' + c[0] + '</span><span>' + ratio.toFixed(2) + ':1 <span class="' + (pass ? "badge-pass" : "badge-fail") + '">' + (pass ? "AA" : "LOW") + '</span></span></div>';
      }).join("");
    }
  }

  function syncThemeInputs() {
    Object.keys(themeFieldMap).forEach(function (key) {
      const el = document.getElementById(themeFieldMap[key]);
      if (!el) return;
      if (el.type === "checkbox") el.checked = Boolean(themeState[key]);
      else el.value = themeState[key] == null ? "" : String(themeState[key]);
    });
    renderThemeColorFields();
    updateThemePreview();
  }

  Object.keys(themeFieldMap).forEach(function (key) {
    const el = document.getElementById(themeFieldMap[key]);
    if (!el) return;
    const evt = el.type === "checkbox" ? "change" : "input";
    el.addEventListener(evt, function () {
      themeState[key] = el.type === "checkbox" ? el.checked : el.value;
      updateThemePreview();
    });
  });

  document.querySelectorAll("[data-theme-preset]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const preset = THEME_PRESETS[btn.getAttribute("data-theme-preset")];
      if (!preset) return;
      Object.assign(themeState, preset);
      syncThemeInputs();
      setStatus(themeStatus, "Loaded preset: " + preset.name);
    });
  });

  const copyThemeBtn = document.getElementById("copy-theme-json");
  if (copyThemeBtn) copyThemeBtn.addEventListener("click", function () {
    copyText(JSON.stringify(buildThemeObject(), null, 2), themeStatus, "Theme JSON copied.");
  });
  const dlThemeBtn = document.getElementById("download-theme-json");
  if (dlThemeBtn) dlThemeBtn.addEventListener("click", function () {
    const obj = buildThemeObject();
    downloadJson(obj.id + ".json", obj);
    setStatus(themeStatus, "Downloaded " + obj.id + ".json");
  });
  const importThemeBtn = document.getElementById("import-theme-json");
  if (importThemeBtn) importThemeBtn.addEventListener("click", function () { openImportModal("theme"); });
  const submitThemeBtn = document.getElementById("submit-theme-json");
  if (submitThemeBtn) submitThemeBtn.addEventListener("click", function () { submitToMarket("Theme", buildThemeObject(), themeStatus); });

  function readValidatedIconFile(file, onOk, onErr) {
    if (!file) return;
    if (file.type !== "image/png" && file.type !== "image/webp") {
      onErr("Only transparent PNG or WebP files are allowed.");
      return;
    }
    if (file.size > MAX_ICON_BYTES) {
      onErr("Icon exceeds 64 KB decoded limit (" + Math.round(file.size / 1024) + " KB).");
      return;
    }
    const reader = new FileReader();
    reader.onload = function () {
      const dataUrl = String(reader.result || "");
      const img = new Image();
      img.onload = function () {
        const w = img.naturalWidth;
        const h = img.naturalHeight;
        if (w < 16 || w > 512 || h < 16 || h > 512) {
          onErr("Dimensions must be 16x16 to 512x512 px (got " + w + "x" + h + ").");
          return;
        }
        const hi = Math.max(w, h);
        const lo = Math.min(w, h);
        if (hi > lo * 4) {
          onErr("Aspect ratio must be at most 4:1 (got " + w + "x" + h + ").");
          return;
        }
        onOk(dataUrl, { width: w, height: h, kb: (file.size / 1024).toFixed(1), mime: file.type });
      };
      img.onerror = function () { onErr("Browser could not decode image bytes."); };
      img.src = dataUrl;
    };
    reader.readAsDataURL(file);
  }

  const themeLogoFile = document.getElementById("theme-logo-file");
  const themeLogoMeta = document.getElementById("theme-logo-meta");
  const themeLogoClear = document.getElementById("theme-logo-clear");
  if (themeLogoFile) themeLogoFile.addEventListener("change", function () {
    const f = themeLogoFile.files && themeLogoFile.files[0];
    readValidatedIconFile(f, function (url, info) {
      themeState.logo_image = url;
      if (themeLogoMeta) themeLogoMeta.textContent = "Loaded " + info.mime + " " + info.width + "x" + info.height + " px (" + info.kb + " KB).";
      updateThemePreview();
      setStatus(themeStatus, "Custom logo image validated and embedded.");
    }, function (msg) {
      if (themeLogoMeta) themeLogoMeta.textContent = msg;
      setStatus(themeStatus, msg, true);
      themeLogoFile.value = "";
    });
  });
  if (themeLogoClear) themeLogoClear.addEventListener("click", function () {
    themeState.logo_image = "";
    if (themeLogoFile) themeLogoFile.value = "";
    if (themeLogoMeta) themeLogoMeta.textContent = "No raster logo loaded. Falls back to SVG or built-in logo.";
    updateThemePreview();
  });

  const boostContrastBtn = document.getElementById("theme-boost-contrast");
  if (boostContrastBtn) boostContrastBtn.addEventListener("click", function () {
    themeState.text = themeState.is_dark ? "#F3F6FA" : "#111827";
    themeState.text_muted = themeState.is_dark ? "#B4C0CF" : "#475569";
    themeState.active_fg = themeState.is_dark ? "#FFFFFF" : "#0F172A";
    syncThemeInputs();
    setStatus(themeStatus, "Boosted text, muted, and active label contrast.");
  });
  document.querySelectorAll("[data-font-pair]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const parts = (btn.getAttribute("data-font-pair") || "").split("|");
      if (parts.length === 2) {
        themeState.font_family = parts[0];
        themeState.numeric_font_family = parts[1];
        syncThemeInputs();
        setStatus(themeStatus, "Applied font pair: " + parts[0] + " + " + parts[1]);
      }
    });
  });

  // =========================================================================
  // SHAPE STUDIO v2 (DRAG, SNAP, ZOOM, UNDO/REDO, INSPECTOR)
  // =========================================================================
  let shapeState = cloneShape(SHAPE_PRESETS["gpu-ram-deck"]);
  let selectedIdx = shapeState.elements.length ? 2 : -1;
  let undoStack = [];
  let redoStack = [];
  let snapStep = 4;
  let canvasZoom = 1;
  let showGrid = true;

  function cloneShape(s) {
    return Object.assign({}, s, {
      slots: (s.slots || ["download", "upload"]).slice(),
      elements: (s.elements || []).map(function (el) { return Object.assign({}, el); })
    });
  }

  function pushUndo() {
    undoStack.push(JSON.stringify(shapeState));
    if (undoStack.length > 30) undoStack.shift();
    redoStack = [];
    updateUndoBtns();
  }

  function updateUndoBtns() {
    const u = document.getElementById("studio-undo");
    const r = document.getElementById("studio-redo");
    if (u) u.disabled = undoStack.length === 0;
    if (r) r.disabled = redoStack.length === 0;
  }

  function performUndo() {
    if (!undoStack.length) return;
    redoStack.push(JSON.stringify(shapeState));
    shapeState = JSON.parse(undoStack.pop());
    if (selectedIdx >= shapeState.elements.length) selectedIdx = shapeState.elements.length - 1;
    syncShapeInputs();
    updateUndoBtns();
  }

  function performRedo() {
    if (!redoStack.length) return;
    undoStack.push(JSON.stringify(shapeState));
    shapeState = JSON.parse(redoStack.pop());
    if (selectedIdx >= shapeState.elements.length) selectedIdx = shapeState.elements.length - 1;
    syncShapeInputs();
    updateUndoBtns();
  }

  const shapeFieldMap = {
    id: "shape-id",
    name: "shape-name",
    author: "shape-author",
    description: "shape-desc",
    width: "shape-width",
    height: "shape-height",
    corner_radius: "shape-radius",
    orientation: "shape-orient",
    padding_x: "shape-padx",
    padding_y: "shape-pady",
    border_width: "shape-border",
    bg_opacity_percent: "shape-opacity",
    show_sparkline: "shape-sparkline",
    show_units: "shape-units",
    show_cpu_ram: "shape-cpuram",
    layout_mode: "shape-layout-mode",
    body_shape: "shape-body-shape",
    font_family: "shape-font",
    font_size_pt: "shape-font-size",
    icon_style: "shape-icon-style",
    download_icon: "shape-dl-icon",
    upload_icon: "shape-ul-icon"
  };

  const shapeJsonOut = document.getElementById("shape-json-out");
  const shapeBytes = document.getElementById("shape-bytes");
  const shapeStatus = document.getElementById("shape-status");
  const shapeCanvasWrap = document.getElementById("studio-canvas-wrap");
  const shapeCanvas = document.getElementById("shape-live-box");
  const coordsBar = document.getElementById("studio-coords-bar");
  const elPillsHost = document.getElementById("studio-el-list");
  const inspectorHost = document.getElementById("studio-inspector");

  function renderShapeHexFields() {
    const host = document.getElementById("shape-color-fields");
    if (!host) return;
    host.innerHTML = "";
    [
      ["accent_color", "Accent Color", false],
      ["border_color", "Border Color (opt)", true],
      ["gradient_end", "Gradient End (opt)", true]
    ].forEach(function (cfg) {
      host.appendChild(createHexRow(cfg[1], shapeState[cfg[0]] || "", cfg[2], function (hex) {
        shapeState[cfg[0]] = hex;
        updateShapePreview();
      }));
    });
  }

  function buildShapeObject() {
    const slots = [];
    document.querySelectorAll("[data-shape-slot]").forEach(function (cb) {
      if (cb.checked) slots.push(cb.getAttribute("data-shape-slot"));
    });
    const w = clamp(shapeState.width, 60, 900, 220);
    const h = clamp(shapeState.height, 20, 520, 42);
    const obj = {
      schema_version: 2,
      id: safeSlug(shapeState.id, "custom-shape"),
      name: String(shapeState.name || "Custom Shape").trim().slice(0, 64),
      author: String(shapeState.author || "").trim().slice(0, 64),
      description: String(shapeState.description || "").trim().slice(0, 240),
      width: w,
      height: h,
      corner_radius: clamp(shapeState.corner_radius, 0, 260, 10),
      show_sparkline: Boolean(shapeState.show_sparkline),
      show_units: Boolean(shapeState.show_units),
      show_cpu_ram: Boolean(shapeState.show_cpu_ram),
      orientation: shapeState.orientation === "vertical" ? "vertical" : "horizontal",
      padding_x: clamp(shapeState.padding_x, 0, 60, 10),
      padding_y: clamp(shapeState.padding_y, 0, 48, 6),
      border_width: clamp(shapeState.border_width, 0, 8, 1),
      bg_opacity_percent: clamp(shapeState.bg_opacity_percent, 20, 100, 94),
      slots: slots.length ? slots : ["download", "upload"],
      layout_mode: shapeState.layout_mode === "flex" ? "flex" : "freeform",
      body_shape: BODY_SHAPES.indexOf(shapeState.body_shape) >= 0 ? shapeState.body_shape : "roundedRect",
      accent_color: normalizeHex(shapeState.accent_color, "#2DD4BF"),
      border_color: shapeState.border_color ? normalizeHex(shapeState.border_color, "#28303A") : "",
      gradient_end: shapeState.gradient_end ? normalizeHex(shapeState.gradient_end, "#0D1522") : "",
      font_family: sanitizeFontCss(shapeState.font_family),
      font_size_pt: clampFloat(shapeState.font_size_pt, 0, 64, 11),
      icon_style: ICON_STYLES.indexOf(shapeState.icon_style) >= 0 ? shapeState.icon_style : "arrows",
      download_icon: String(shapeState.download_icon || "").slice(0, 8),
      upload_icon: String(shapeState.upload_icon || "").slice(0, 8),
      download_icon_image: shapeState.download_icon_image || "",
      upload_icon_image: shapeState.upload_icon_image || "",
      elements: (shapeState.elements || []).slice(0, MAX_ELEMENTS).map(function (e, i) {
        return {
          id: safeSlug(e.id, "el-" + (i + 1)),
          kind: ALL_ELEMENT_KINDS.indexOf(e.kind) >= 0 ? e.kind : "label",
          x: clampFloat(e.x, -40, 900, 8),
          y: clampFloat(e.y, -40, 520, 8),
          width: clampFloat(e.width, 2, 900, 80),
          height: clampFloat(e.height, 1, 520, 20),
          font_size: clampFloat(e.font_size, 0, 48, 0),
          font_family: e.font_family ? sanitizeFontCss(e.font_family) : "",
          color: e.color ? normalizeHex(e.color, "") : "",
          bg_color: e.bg_color ? normalizeHex(e.bg_color, "") : "",
          align: ["left", "center", "right"].indexOf(e.align) >= 0 ? e.align : "left",
          format: METRIC_FORMATS.indexOf(e.format) >= 0 ? e.format : "auto",
          prefix: String(e.prefix || "").slice(0, 24),
          suffix: String(e.suffix || "").slice(0, 24),
          text: String(e.text || "").slice(0, 64),
          icon_image: e.icon_image || "",
          corner_radius: clampFloat(e.corner_radius, 0, 64, 6),
          opacity_percent: clamp(e.opacity_percent, 10, 100, 100)
        };
      })
    };
    return obj;
  }

  function sampleIconPair(s) {
    switch (s.icon_style) {
      case "chevrons": return ["▾", "▴"];
      case "triangles": return ["▼", "▲"];
      case "minimal": return ["▪", "▫"];
      case "customGlyph": return [s.download_icon || "↓", s.upload_icon || "↑"];
      case "none": return ["", ""];
      default: return ["↓", "↑"];
    }
  }

  function formatRamSample(fmt) {
    if (fmt === "percent") return "58%";
    if (fmt === "bytesUsed") return "9.2 GB";
    if (fmt === "usedTotal") return "9.2 / 16 GB";
    if (fmt === "percentAndUsed") return "58% · 9.2 GB";
    if (fmt === "raw") return "9.2";
    return "58%";
  }

  function renderSampleElementHtml(el, s) {
    const pair = sampleIconPair(s);
    const dlIcon = pair[0];
    const ulIcon = pair[1];
    const unit = s.show_units ? " Mbps" : "";
    const pre = escapeHtml(el.prefix || "");
    const suf = escapeHtml(el.suffix || "");
    const wrapText = function (val) { return pre + escapeHtml(val) + suf; };
    switch (el.kind) {
      case "download":
        if (s.download_icon_image) return '<img src="' + escapeHtml(s.download_icon_image) + '" alt="" width="13" height="13" style="object-fit:contain;margin-right:3px;vertical-align:middle" />' + wrapText("84.2" + unit);
        return wrapText((dlIcon ? dlIcon + " " : "") + "84.2" + unit);
      case "download_value": return wrapText("84.2" + unit);
      case "upload":
        if (s.upload_icon_image) return '<img src="' + escapeHtml(s.upload_icon_image) + '" alt="" width="13" height="13" style="object-fit:contain;margin-right:3px;vertical-align:middle" />' + wrapText("22.6" + unit);
        return wrapText((ulIcon ? ulIcon + " " : "") + "22.6" + unit);
      case "upload_value": return wrapText("22.6" + unit);
      case "combined": return wrapText("106.8" + unit);
      case "speed_peak": return wrapText("PK 142" + unit);
      case "sparkline":
      case "sparkline_ul":
        return '<svg width="100%" height="100%" viewBox="0 0 100 22" preserveAspectRatio="none"><polyline fill="none" stroke="' + escapeHtml(el.color || s.accent_color) + '" stroke-width="1.8" points="0,18 14,13 28,15 44,7 60,10 78,4 100,8"/></svg>';
      case "dual_sparkline":
        return '<svg width="100%" height="100%" viewBox="0 0 100 22" preserveAspectRatio="none"><polyline fill="none" stroke="#2DD4BF" stroke-width="1.6" points="0,17 16,12 32,14 48,6 64,9 82,4 100,7"/><polyline fill="none" stroke="#F59E0B" stroke-width="1.3" points="0,20 16,18 32,19 48,15 64,16 82,12 100,14"/></svg>';
      case "meter_dl":
      case "meter_ul":
      case "meter_combined":
      case "cpu_bar":
      case "meter_cpu":
      case "ram_bar":
      case "meter_ram":
      case "gpu_bar":
      case "meter_gpu":
      case "meter_vram":
      case "disk_bar": {
        const pct = el.kind.indexOf("gpu") >= 0 ? 38 : el.kind.indexOf("cpu") >= 0 ? 22 : el.kind.indexOf("ul") >= 0 ? 34 : 62;
        const barCol = escapeHtml(el.color || s.accent_color);
        return '<div style="width:100%;height:100%;background:rgba(255,255,255,0.12);border-radius:' + el.corner_radius + 'px;overflow:hidden"><div style="width:' + pct + '%;height:100%;background:' + barCol + ';border-radius:' + el.corner_radius + 'px"></div></div>';
      }
      case "cpu":
      case "cpu_percent": return wrapText("CPU 14%");
      case "ram":
      case "ram_percent": return wrapText(formatRamSample(el.format === "auto" ? "percent" : el.format));
      case "ram_used": return wrapText(formatRamSample(el.format === "auto" ? "bytesUsed" : el.format));
      case "ram_total": return wrapText("16 GB");
      case "ram_used_total": return wrapText(formatRamSample(el.format === "auto" ? "usedTotal" : el.format));
      case "cpu_ram": return wrapText("C 14%  R 9.2G");
      case "gpu_percent": return el.prefix ? wrapText("28%") : wrapText("GPU 28%");
      case "gpu_vram": return wrapText(el.format === "usedTotal" ? "2.4 / 8 GB" : "VRAM 2.4 GB");
      case "gpu_vram_used": return wrapText("2.4 GB");
      case "gpu_vram_total": return wrapText("8 GB");
      case "gpu_name": return wrapText("RTX GPU");
      case "disk_used": return wrapText("214 GB");
      case "disk_free": return wrapText("286 GB");
      case "disk_percent": return wrapText("Disk 43%");
      case "swap_used": return wrapText("0.4 GB");
      case "battery_percent": return wrapText("84%");
      case "ping": return wrapText("14 ms");
      case "jitter": return wrapText("2.1 ms");
      case "ip_address": return wrapText("192.168.1.x");
      case "gateway": return wrapText("192.168.1.1");
      case "ssid": return wrapText("Home-5G");
      case "adapter": return wrapText("Ethernet");
      case "status_dot":
        return '<span style="display:inline-block;width:8px;height:8px;border-radius:999px;background:' + escapeHtml(el.color || "#34D399") + '"></span>';
      case "clock": return wrapText("09:42");
      case "date": return wrapText("25 Dec");
      case "uptime": return wrapText("4h 12m");
      case "brand_logo":
        return '<img src="assets/logo.svg" alt="" style="width:100%;height:100%;object-fit:contain;pointer-events:none" />';
      case "custom_icon":
        if (el.icon_image) return '<img src="' + escapeHtml(el.icon_image) + '" alt="" style="width:100%;height:100%;object-fit:contain;pointer-events:none" />';
        return escapeHtml(el.text || "★");
      case "divider_h":
      case "divider_v":
      case "chip_bg": return "";
      default: return wrapText(el.text || "Label");
    }
  }

  function defaultColorForKind(kind, accent) {
    if (kind.indexOf("download") === 0 || kind === "meter_dl") return "#2DD4BF";
    if (kind.indexOf("upload") === 0 || kind === "meter_ul") return "#F59E0B";
    if (kind.indexOf("gpu") === 0 || kind === "meter_gpu" || kind === "meter_vram") return "#A78BFA";
    if (kind === "ping" || kind === "status_dot") return "#34D399";
    if (kind === "chip_bg") return "transparent";
    if (kind === "divider_h" || kind === "divider_v") return "#2D3648";
    return accent || "#E2E8F0";
  }

  function updateShapePreview() {
    const s = buildShapeObject();
    const json = JSON.stringify(s, null, 2);
    if (shapeJsonOut) shapeJsonOut.textContent = json;
    if (shapeBytes) {
      const len = byteLen(json);
      shapeBytes.textContent = formatBytesLabel(len) + " · " + s.elements.length + "/" + MAX_ELEMENTS + " els";
      shapeBytes.style.color = len > MAX_ASSET_BYTES ? "var(--danger)" : "var(--text-muted)";
    }
    if (shapeCanvasWrap) shapeCanvasWrap.classList.toggle("show-grid", showGrid);
    if (shapeCanvas) {
      const sil = bodyShapeStyle(s.body_shape, s.corner_radius);
      const borderCol = s.border_color || "#28303A";
      const bgStart = hexToRgba("#15181C", s.bg_opacity_percent);
      const bgEnd = s.gradient_end ? hexToRgba(s.gradient_end, s.bg_opacity_percent) : bgStart;
      shapeCanvas.className = "studio-freeform-canvas";
      shapeCanvas.style.width = s.width + "px";
      shapeCanvas.style.height = s.height + "px";
      shapeCanvas.style.minHeight = "";
      shapeCanvas.style.borderRadius = sil.borderRadius;
      shapeCanvas.style.clipPath = sil.clipPath;
      shapeCanvas.style.border = s.border_width > 0 ? s.border_width + "px solid " + borderCol : "none";
      shapeCanvas.style.background = s.gradient_end ? "linear-gradient(135deg, " + bgStart + ", " + bgEnd + ")" : bgStart;
      shapeCanvas.style.fontFamily = '"' + sanitizeFontCss(s.font_family) + '", var(--font-ui)';
      shapeCanvas.style.fontSize = (s.font_size_pt > 0 ? s.font_size_pt : 11) + "px";
      shapeCanvas.style.transform = canvasZoom !== 1 ? "scale(" + canvasZoom + ")" : "none";
      shapeCanvas.style.margin = canvasZoom > 1 ? Math.round(s.height * (canvasZoom - 1) / 2) + "px " + Math.round(s.width * (canvasZoom - 1) / 2) + "px" : "0";

      if (s.layout_mode === "flex") {
        shapeCanvas.style.display = "flex";
        shapeCanvas.style.flexDirection = s.orientation === "vertical" ? "column" : "row";
        shapeCanvas.style.alignItems = "center";
        shapeCanvas.style.justifyContent = "center";
        shapeCanvas.style.gap = "8px";
        shapeCanvas.style.padding = s.padding_y + "px " + s.padding_x + "px";
        const pair = sampleIconPair(s);
        const unit = s.show_units ? " Mbps" : "";
        const items = [];
        s.slots.forEach(function (slot) {
          if (slot === "download") items.push('<span style="color:#2DD4BF;white-space:nowrap">' + escapeHtml(pair[0]) + ' 84.2' + unit + '</span>');
          else if (slot === "upload") items.push('<span style="color:#F59E0B;white-space:nowrap">' + escapeHtml(pair[1]) + ' 22.6' + unit + '</span>');
          else if (slot === "combined") items.push('<span style="color:#5EEAD4;white-space:nowrap">106.8' + unit + '</span>');
          else if (slot === "sparkline" && s.show_sparkline) items.push('<svg width="46" height="16" viewBox="0 0 46 16"><polyline fill="none" stroke="' + s.accent_color + '" stroke-width="1.6" points="0,12 7,9 14,11 21,5 28,7 35,3 46,6"/></svg>');
          else if (slot === "dual_sparkline" && s.show_sparkline) items.push('<svg width="46" height="16" viewBox="0 0 46 16"><polyline fill="none" stroke="#2DD4BF" stroke-width="1.5" points="0,12 9,8 18,10 28,4 38,6 46,5"/><polyline fill="none" stroke="#F59E0B" stroke-width="1.2" points="0,14 9,12 18,13 28,10 38,11 46,10"/></svg>');
          else if (slot === "cpu_ram" && s.show_cpu_ram) items.push('<span style="color:#9CA7B5;font-size:.82em;white-space:nowrap">C 14% R 9.2G</span>');
          else if (slot === "brand_logo") items.push('<img src="assets/logo.svg" alt="" width="16" height="16" />');
          else if (slot === "ram_used" || slot === "ram_used_total") items.push('<span style="color:#CBD5E1;font-size:.85em;white-space:nowrap">9.2 GB</span>');
          else if (slot === "gpu_percent") items.push('<span style="color:#A78BFA;font-size:.85em;white-space:nowrap">GPU 28%</span>');
          else if (slot === "ping") items.push('<span style="color:#34D399;font-size:.85em;white-space:nowrap">14 ms</span>');
          else if (slot === "status_dot") items.push('<span style="width:7px;height:7px;border-radius:999px;background:#34D399;display:inline-block"></span>');
        });
        shapeCanvas.innerHTML = items.join("");
      } else {
        shapeCanvas.style.display = "block";
        shapeCanvas.style.padding = "0";
        shapeCanvas.innerHTML = "";
        s.elements.forEach(function (el, idx) {
          const node = document.createElement("div");
          node.className = "studio-el" + (idx === selectedIdx ? " is-selected" : "");
          node.setAttribute("data-el-idx", String(idx));
          node.style.left = el.x + "px";
          node.style.top = el.y + "px";
          node.style.width = el.width + "px";
          node.style.height = el.height + "px";
          node.style.borderRadius = el.corner_radius + "px";
          node.style.opacity = (el.opacity_percent / 100).toFixed(2);
          node.style.color = el.color || defaultColorForKind(el.kind, s.accent_color);
          if (el.bg_color) node.style.backgroundColor = el.bg_color;
          else if (el.kind === "divider_h" || el.kind === "divider_v") node.style.backgroundColor = el.color || "#2D3648";
          if (el.font_size > 0) node.style.fontSize = el.font_size + "px";
          if (el.font_family) node.style.fontFamily = '"' + sanitizeFontCss(el.font_family) + '", monospace';
          node.style.justifyContent = el.align === "center" ? "center" : el.align === "right" ? "flex-end" : "flex-start";
          node.innerHTML = renderSampleElementHtml(el, s);
          shapeCanvas.appendChild(node);
        });
      }
    }
    renderElementPills();
    renderCoordsBar(s);
  }

  function renderCoordsBar(s) {
    if (!coordsBar) return;
    if (s.layout_mode === "flex") {
      coordsBar.textContent = "Flex flow · " + s.width + "×" + s.height + " px · " + s.body_shape + " (switch to freeform to drag elements)";
      return;
    }
    const sel = shapeState.elements[selectedIdx];
    if (sel) {
      coordsBar.textContent = "Selected: " + sel.id + " (" + sel.kind + ")  x=" + Math.round(sel.x) + "  y=" + Math.round(sel.y) + "  " + Math.round(sel.width) + "×" + Math.round(sel.height) + " px  ·  Arrow keys nudge";
    } else {
      coordsBar.textContent = "Canvas: " + s.width + "×" + s.height + " px · Click an element to select or drag";
    }
  }

  function renderElementPills() {
    if (!elPillsHost) return;
    elPillsHost.innerHTML = "";
    shapeState.elements.forEach(function (el, idx) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "studio-el-pill" + (idx === selectedIdx ? " is-selected" : "");
      btn.textContent = el.kind + " (" + Math.round(el.x) + "," + Math.round(el.y) + ")";
      btn.addEventListener("click", function () {
        selectedIdx = idx;
        renderInspector();
        updateShapePreview();
      });
      elPillsHost.appendChild(btn);
    });
  }

  function renderInspector() {
    if (!inspectorHost) return;
    const el = shapeState.elements[selectedIdx];
    if (!el) {
      inspectorHost.innerHTML = '<span style="font-size:.82rem;color:var(--text-muted)">No element selected. Click an element on the canvas or press + Add Element.</span>';
      return;
    }
    inspectorHost.innerHTML = "";
    const head = document.createElement("div");
    head.className = "studio-inspector-head";
    head.innerHTML = '<strong>Inspector: <code>' + escapeHtml(el.id) + '</code></strong>';
    const actions = document.createElement("div");
    actions.style.display = "flex";
    actions.style.gap = "0.3rem";
    actions.style.flexWrap = "wrap";
    [
      ["Left", "Align left (x=8)", function () { pushUndo(); el.x = 8; renderInspector(); updateShapePreview(); }],
      ["Center X", "Center horizontally", function () { pushUndo(); el.x = Math.round((clamp(shapeState.width, 60, 900, 220) - Number(el.width)) / 2); renderInspector(); updateShapePreview(); }],
      ["Center Y", "Center vertically", function () { pushUndo(); el.y = Math.round((clamp(shapeState.height, 20, 520, 42) - Number(el.height)) / 2); renderInspector(); updateShapePreview(); }],
      ["Right", "Align right", function () { pushUndo(); el.x = Math.round(clamp(shapeState.width, 60, 900, 220) - Number(el.width) - 8); renderInspector(); updateShapePreview(); }],
      ["↑", "Bring forward", function () { if (selectedIdx < shapeState.elements.length - 1) { pushUndo(); const t = shapeState.elements[selectedIdx]; shapeState.elements[selectedIdx] = shapeState.elements[selectedIdx + 1]; shapeState.elements[selectedIdx + 1] = t; selectedIdx++; renderInspector(); updateShapePreview(); } }],
      ["↓", "Send backward", function () { if (selectedIdx > 0) { pushUndo(); const t = shapeState.elements[selectedIdx]; shapeState.elements[selectedIdx] = shapeState.elements[selectedIdx - 1]; shapeState.elements[selectedIdx - 1] = t; selectedIdx--; renderInspector(); updateShapePreview(); } }],
      ["Duplicate", "Duplicate element", function () { if (shapeState.elements.length >= MAX_ELEMENTS) return; pushUndo(); const copy = Object.assign({}, el, { id: el.id + "-copy", x: Math.min(880, Number(el.x) + 10), y: Math.min(500, Number(el.y) + 8) }); shapeState.elements.push(copy); selectedIdx = shapeState.elements.length - 1; renderInspector(); updateShapePreview(); }],
      ["Delete", "Delete element", function () { pushUndo(); shapeState.elements.splice(selectedIdx, 1); selectedIdx = Math.min(selectedIdx, shapeState.elements.length - 1); renderInspector(); updateShapePreview(); }]
    ].forEach(function (spec) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn btn-sm";
      b.style.minHeight = "28px";
      b.style.padding = "0 0.5rem";
      b.style.fontSize = "0.74rem";
      b.textContent = spec[0];
      b.title = spec[1];
      b.addEventListener("click", spec[2]);
      actions.appendChild(b);
    });
    head.appendChild(actions);
    inspectorHost.appendChild(head);

    const grid = document.createElement("div");
    grid.className = "field-grid";

    // Element kind (grouped optgroups!)
    const kindWrap = document.createElement("div");
    kindWrap.className = "field";
    kindWrap.innerHTML = "<label>Metric / Kind</label>";
    const kindSel = document.createElement("select");
    ELEMENT_KIND_GROUPS.forEach(function (g) {
      const og = document.createElement("optgroup");
      og.label = g.label;
      g.kinds.forEach(function (k) {
        const o = document.createElement("option");
        o.value = k; o.textContent = k;
        if (k === el.kind) o.selected = true;
        og.appendChild(o);
      });
      kindSel.appendChild(og);
    });
    kindSel.addEventListener("change", function () { pushUndo(); el.kind = kindSel.value; updateShapePreview(); });
    kindWrap.appendChild(kindSel);
    grid.appendChild(kindWrap);

    // Format
    const fmtWrap = document.createElement("div");
    fmtWrap.className = "field";
    fmtWrap.innerHTML = "<label>Format</label>";
    const fmtSel = document.createElement("select");
    METRIC_FORMATS.forEach(function (f) {
      const o = document.createElement("option");
      o.value = f; o.textContent = f;
      if (f === el.format) o.selected = true;
      fmtSel.appendChild(o);
    });
    fmtSel.addEventListener("change", function () { pushUndo(); el.format = fmtSel.value; updateShapePreview(); });
    fmtWrap.appendChild(fmtSel);
    grid.appendChild(fmtWrap);

    [["x", "X (px)", -40, 900], ["y", "Y (px)", -40, 520], ["width", "Width", 2, 900], ["height", "Height", 1, 520], ["font_size", "Font pt (0=auto)", 0, 48], ["corner_radius", "Radius", 0, 64], ["opacity_percent", "Opacity %", 10, 100]].forEach(function (spec) {
      const fw = document.createElement("div");
      fw.className = "field";
      const lbl = document.createElement("label"); lbl.textContent = spec[1];
      const inp = document.createElement("input");
      inp.type = "number"; inp.min = String(spec[2]); inp.max = String(spec[3]);
      inp.value = String(el[spec[0]] == null ? 0 : el[spec[0]]);
      inp.addEventListener("input", function () { el[spec[0]] = Number(inp.value); updateShapePreview(); });
      fw.appendChild(lbl); fw.appendChild(inp);
      grid.appendChild(fw);
    });

    // Align
    const alignWrap = document.createElement("div");
    alignWrap.className = "field";
    alignWrap.innerHTML = "<label>Align</label>";
    const alignSel = document.createElement("select");
    ["left", "center", "right"].forEach(function (a) {
      const o = document.createElement("option");
      o.value = a; o.textContent = a;
      if (a === el.align) o.selected = true;
      alignSel.appendChild(o);
    });
    alignSel.addEventListener("change", function () { el.align = alignSel.value; updateShapePreview(); });
    alignWrap.appendChild(alignSel);
    grid.appendChild(alignWrap);

    // Text inputs
    [["id", "Element ID"], ["prefix", "Prefix"], ["suffix", "Suffix"], ["text", "Static text / glyph"], ["font_family", "Font override"]].forEach(function (spec) {
      const fw = document.createElement("div");
      fw.className = "field";
      const lbl = document.createElement("label"); lbl.textContent = spec[1];
      const inp = document.createElement("input");
      inp.type = "text"; inp.value = String(el[spec[0]] || "");
      inp.addEventListener("input", function () { el[spec[0]] = inp.value; updateShapePreview(); });
      fw.appendChild(lbl); fw.appendChild(inp);
      grid.appendChild(fw);
    });

    grid.appendChild(createHexRow("Text Color (opt)", el.color || "", true, function (hex) { el.color = hex; updateShapePreview(); }));
    grid.appendChild(createHexRow("BG Color (opt)", el.bg_color || "", true, function (hex) { el.bg_color = hex; updateShapePreview(); }));

    if (el.kind === "custom_icon") {
      const iconWrap = document.createElement("div");
      iconWrap.className = "field field-full";
      iconWrap.innerHTML = "<label>Custom Icon PNG/WebP (&le;64 KB, 16-512 px)</label>";
      const row = document.createElement("div");
      row.className = "icon-upload-row";
      const fileInp = document.createElement("input");
      fileInp.type = "file";
      fileInp.accept = "image/png,image/webp";
      fileInp.addEventListener("change", function () {
        const f = fileInp.files && fileInp.files[0];
        readValidatedIconFile(f, function (url, info) {
          pushUndo();
          el.icon_image = url;
          updateShapePreview();
          setStatus(shapeStatus, "Element icon loaded (" + info.width + "x" + info.height + " px, " + info.kb + " KB).");
        }, function (msg) {
          setStatus(shapeStatus, msg, true);
          fileInp.value = "";
        });
      });
      const clr = document.createElement("button");
      clr.type = "button";
      clr.className = "btn btn-sm";
      clr.style.minHeight = "28px";
      clr.textContent = "Clear";
      clr.addEventListener("click", function () { pushUndo(); el.icon_image = ""; updateShapePreview(); });
      row.appendChild(fileInp);
      row.appendChild(clr);
      iconWrap.appendChild(row);
      grid.appendChild(iconWrap);
    }

    inspectorHost.appendChild(grid);
  }

  // Direct drag-and-drop on live canvas!
  let dragCtx = null;
  if (shapeCanvas) {
    shapeCanvas.addEventListener("pointerdown", function (e) {
      if (shapeState.layout_mode !== "freeform") return;
      const target = e.target.closest("[data-el-idx]");
      if (!target) return;
      const idx = Number(target.getAttribute("data-el-idx"));
      if (!Number.isInteger(idx) || !shapeState.elements[idx]) return;
      e.preventDefault();
      pushUndo();
      selectedIdx = idx;
      dragCtx = {
        idx: idx,
        startX: e.clientX,
        startY: e.clientY,
        origX: Number(shapeState.elements[idx].x) || 0,
        origY: Number(shapeState.elements[idx].y) || 0
      };
      if (shapeCanvas.setPointerCapture) {
        try { shapeCanvas.setPointerCapture(e.pointerId); } catch (_) {}
      }
      renderInspector();
      updateShapePreview();
    });
    shapeCanvas.addEventListener("pointermove", function (e) {
      if (!dragCtx) return;
      const el = shapeState.elements[dragCtx.idx];
      if (!el) return;
      const dx = (e.clientX - dragCtx.startX) / canvasZoom;
      const dy = (e.clientY - dragCtx.startY) / canvasZoom;
      let nx = dragCtx.origX + dx;
      let ny = dragCtx.origY + dy;
      if (snapStep > 0) {
        nx = Math.round(nx / snapStep) * snapStep;
        ny = Math.round(ny / snapStep) * snapStep;
      }
      el.x = clampFloat(nx, -40, 900, el.x);
      el.y = clampFloat(ny, -40, 520, el.y);
      updateShapePreview();
    });
    const endDrag = function () {
      if (!dragCtx) return;
      dragCtx = null;
      renderInspector();
    };
    shapeCanvas.addEventListener("pointerup", endDrag);
    shapeCanvas.addEventListener("pointercancel", endDrag);
  }

  // Keyboard arrow nudge + Undo/Redo when Shape Builder active
  document.addEventListener("keydown", function (e) {
    if (activeBuilderMode !== "shape") return;
    const tag = (e.target && e.target.tagName) || "";
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.shiftKey) {
      e.preventDefault(); performUndo(); return;
    }
    if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "y" || (e.shiftKey && e.key.toLowerCase() === "z"))) {
      e.preventDefault(); performRedo(); return;
    }
    const sel = shapeState.elements[selectedIdx];
    if (!sel || shapeState.layout_mode !== "freeform") return;
    const step = e.shiftKey ? 8 : Math.max(1, snapStep || 1);
    if (e.key === "ArrowLeft") { e.preventDefault(); pushUndo(); sel.x -= step; renderInspector(); updateShapePreview(); }
    else if (e.key === "ArrowRight") { e.preventDefault(); pushUndo(); sel.x += step; renderInspector(); updateShapePreview(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); pushUndo(); sel.y -= step; renderInspector(); updateShapePreview(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); pushUndo(); sel.y += step; renderInspector(); updateShapePreview(); }
  });

  function syncShapeInputs() {
    Object.keys(shapeFieldMap).forEach(function (k) {
      const el = document.getElementById(shapeFieldMap[k]);
      if (!el) return;
      if (el.type === "checkbox") el.checked = Boolean(shapeState[k]);
      else el.value = shapeState[k] == null ? "" : String(shapeState[k]);
    });
    document.querySelectorAll("[data-shape-slot]").forEach(function (cb) {
      cb.checked = (shapeState.slots || []).indexOf(cb.getAttribute("data-shape-slot")) !== -1;
    });
    renderShapeHexFields();
    renderInspector();
    updateShapePreview();
  }

  Object.keys(shapeFieldMap).forEach(function (k) {
    const el = document.getElementById(shapeFieldMap[k]);
    if (!el) return;
    const evt = el.type === "checkbox" || el.tagName === "SELECT" ? "change" : "input";
    el.addEventListener(evt, function () {
      shapeState[k] = el.type === "checkbox" ? el.checked : el.value;
      updateShapePreview();
    });
  });
  document.querySelectorAll("[data-shape-slot]").forEach(function (cb) {
    cb.addEventListener("change", updateShapePreview);
  });
  document.querySelectorAll("[data-shape-preset]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const preset = SHAPE_PRESETS[btn.getAttribute("data-shape-preset")];
      if (!preset) return;
      pushUndo();
      shapeState = cloneShape(preset);
      selectedIdx = shapeState.elements.length ? 0 : -1;
      syncShapeInputs();
      setStatus(shapeStatus, "Loaded preset: " + preset.name);
    });
  });

  const addElBtn = document.getElementById("v2-add-element");
  if (addElBtn) addElBtn.addEventListener("click", function () {
    if (shapeState.elements.length >= MAX_ELEMENTS) {
      setStatus(shapeStatus, "Max 64 elements reached.", true);
      return;
    }
    pushUndo();
    shapeState.layout_mode = "freeform";
    const modeSel = document.getElementById("shape-layout-mode");
    if (modeSel) modeSel.value = "freeform";
    const n = shapeState.elements.length;
    shapeState.elements.push(makeEl("el-" + (n + 1), "gpu_percent", 12 + (n % 4) * 20, 12 + Math.floor(n / 4) * 18, 92, 20));
    selectedIdx = shapeState.elements.length - 1;
    renderInspector();
    updateShapePreview();
  });

  const undoBtn = document.getElementById("studio-undo");
  if (undoBtn) undoBtn.addEventListener("click", performUndo);
  const redoBtn = document.getElementById("studio-redo");
  if (redoBtn) redoBtn.addEventListener("click", performRedo);
  const gridToggle = document.getElementById("studio-grid");
  if (gridToggle) gridToggle.addEventListener("change", function () { showGrid = gridToggle.checked; updateShapePreview(); });
  const snapSel = document.getElementById("studio-snap");
  if (snapSel) snapSel.addEventListener("change", function () { snapStep = Number(snapSel.value) || 0; });
  const zoomSel = document.getElementById("studio-zoom");
  if (zoomSel) zoomSel.addEventListener("change", function () { canvasZoom = Number(zoomSel.value) || 1; updateShapePreview(); });

  const copyShapeBtn = document.getElementById("copy-shape-json");
  if (copyShapeBtn) copyShapeBtn.addEventListener("click", function () {
    copyText(JSON.stringify(buildShapeObject(), null, 2), shapeStatus, "Shape JSON copied.");
  });
  const dlShapeBtn = document.getElementById("download-shape-json");
  if (dlShapeBtn) dlShapeBtn.addEventListener("click", function () {
    const obj = buildShapeObject();
    downloadJson(obj.id + ".json", obj);
    setStatus(shapeStatus, "Downloaded " + obj.id + ".json");
  });
  const importShapeBtn = document.getElementById("import-shape-json");
  if (importShapeBtn) importShapeBtn.addEventListener("click", function () { openImportModal("shape"); });
  const submitShapeBtn = document.getElementById("submit-shape-json");
  if (submitShapeBtn) submitShapeBtn.addEventListener("click", function () { submitToMarket("Shape", buildShapeObject(), shapeStatus); });

  const shapeDlFile = document.getElementById("shape-dl-icon-file");
  const shapeDlClear = document.getElementById("shape-dl-icon-clear");
  if (shapeDlFile) shapeDlFile.addEventListener("change", function () {
    const f = shapeDlFile.files && shapeDlFile.files[0];
    readValidatedIconFile(f, function (url, info) {
      pushUndo();
      shapeState.download_icon_image = url;
      updateShapePreview();
      setStatus(shapeStatus, "Download icon loaded (" + info.width + "x" + info.height + " px, " + info.kb + " KB).");
    }, function (msg) { setStatus(shapeStatus, msg, true); shapeDlFile.value = ""; });
  });
  if (shapeDlClear) shapeDlClear.addEventListener("click", function () {
    pushUndo(); shapeState.download_icon_image = ""; if (shapeDlFile) shapeDlFile.value = ""; updateShapePreview();
  });

  const shapeUlFile = document.getElementById("shape-ul-icon-file");
  const shapeUlClear = document.getElementById("shape-ul-icon-clear");
  if (shapeUlFile) shapeUlFile.addEventListener("change", function () {
    const f = shapeUlFile.files && shapeUlFile.files[0];
    readValidatedIconFile(f, function (url, info) {
      pushUndo();
      shapeState.upload_icon_image = url;
      updateShapePreview();
      setStatus(shapeStatus, "Upload icon loaded (" + info.width + "x" + info.height + " px, " + info.kb + " KB).");
    }, function (msg) { setStatus(shapeStatus, msg, true); shapeUlFile.value = ""; });
  });
  if (shapeUlClear) shapeUlClear.addEventListener("click", function () {
    pushUndo(); shapeState.upload_icon_image = ""; if (shapeUlFile) shapeUlFile.value = ""; updateShapePreview();
  });

  document.querySelectorAll("[data-shape-size]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const dims = (btn.getAttribute("data-shape-size") || "").split("x");
      if (dims.length === 2) {
        pushUndo();
        shapeState.width = Number(dims[0]);
        shapeState.height = Number(dims[1]);
        syncShapeInputs();
        setStatus(shapeStatus, "Resized canvas to " + dims[0] + "x" + dims[1] + " px.");
      }
    });
  });

  const exportPngBtn = document.getElementById("export-shape-png");
  if (exportPngBtn) exportPngBtn.addEventListener("click", function () {
    const s = buildShapeObject();
    const scale = 2;
    const c = document.createElement("canvas");
    c.width = s.width * scale;
    c.height = s.height * scale;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.scale(scale, scale);
    const r = Math.min(s.corner_radius, s.height / 2);
    ctx.beginPath();
    ctx.moveTo(r, 0); ctx.lineTo(s.width - r, 0); ctx.quadraticCurveTo(s.width, 0, s.width, r);
    ctx.lineTo(s.width, s.height - r); ctx.quadraticCurveTo(s.width, s.height, s.width - r, s.height);
    ctx.lineTo(r, s.height); ctx.quadraticCurveTo(0, s.height, 0, s.height - r);
    ctx.lineTo(0, r); ctx.quadraticCurveTo(0, 0, r, 0); ctx.closePath();
    const grad = ctx.createLinearGradient(0, 0, s.width, s.height);
    grad.addColorStop(0, hexToRgba("#15181C", s.bg_opacity_percent));
    grad.addColorStop(1, s.gradient_end ? hexToRgba(s.gradient_end, s.bg_opacity_percent) : hexToRgba("#15181C", s.bg_opacity_percent));
    ctx.fillStyle = grad; ctx.fill();
    if (s.border_width > 0) {
      ctx.strokeStyle = s.border_color || s.accent_color || "#28303A";
      ctx.lineWidth = s.border_width; ctx.stroke();
    }
    ctx.textBaseline = "middle";
    s.elements.forEach(function (el) {
      const col = el.color || defaultColorForKind(el.kind, s.accent_color);
      ctx.fillStyle = col === "transparent" ? "rgba(0,0,0,0)" : col;
      ctx.font = "600 " + (el.font_size > 0 ? el.font_size : 11) + "px monospace";
      const cy = el.y + el.height / 2;
      if (el.kind === "status_dot") {
        ctx.beginPath(); ctx.arc(el.x + 5, cy, 4, 0, Math.PI * 2); ctx.fill();
      } else if (el.kind.indexOf("meter") >= 0 || el.kind.indexOf("bar") >= 0) {
        ctx.fillStyle = "rgba(255,255,255,0.14)"; ctx.fillRect(el.x, el.y + el.height * 0.3, el.width, Math.max(4, el.height * 0.4));
        ctx.fillStyle = col; ctx.fillRect(el.x, el.y + el.height * 0.3, el.width * 0.58, Math.max(4, el.height * 0.4));
      } else if (el.kind.indexOf("sparkline") >= 0 || el.kind === "brand_logo" || el.kind === "divider_h" || el.kind === "divider_v" || el.kind === "chip_bg") {
        // Skip SVG-only elements in quick raster export
      } else {
        const tmp = document.createElement("div");
        tmp.innerHTML = renderSampleElementHtml(el, s);
        ctx.fillText(tmp.textContent || "", el.x + 2, cy);
      }
    });
    const a = document.createElement("a");
    a.href = c.toDataURL("image/png");
    a.download = s.id + "-preview.png";
    document.body.appendChild(a); a.click(); a.remove();
    setStatus(shapeStatus, "Exported " + s.id + "-preview.png (2x).");
  });

  const importApplyBtn = document.getElementById("json-import-apply");
  if (importApplyBtn) importApplyBtn.addEventListener("click", function () {
    if (!importTextarea) return;
    let parsed;
    try {
      parsed = JSON.parse(importTextarea.value);
    } catch (ex) {
      if (importErr) importErr.textContent = "Invalid JSON: " + ex.message;
      return;
    }
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      if (importErr) importErr.textContent = "JSON root must be an object.";
      return;
    }
    if (importTargetMode === "theme") {
      Object.assign(themeState, THEME_PRESETS["cyber-slate"], parsed);
      COLOR_KEYS.forEach(function (pair) {
        if (parsed[pair[0]]) themeState[pair[0]] = normalizeHex(parsed[pair[0]], themeState[pair[0]]);
      });
      syncThemeInputs();
      closeImportModal();
      setStatus(themeStatus, "Imported theme JSON.");
    } else {
      pushUndo();
      const base = cloneShape(SHAPE_PRESETS["gpu-ram-deck"]);
      shapeState = Object.assign(base, parsed, {
        slots: Array.isArray(parsed.slots) ? parsed.slots.slice() : base.slots,
        elements: Array.isArray(parsed.elements) ? parsed.elements.slice(0, MAX_ELEMENTS).map(function (e, i) {
          return makeEl(e.id || ("el-" + (i + 1)), e.kind || "label", e.x || 8, e.y || 8, e.width || 80, e.height || 20, e);
        }) : base.elements
      });
      selectedIdx = shapeState.elements.length ? 0 : -1;
      syncShapeInputs();
      closeImportModal();
      setStatus(shapeStatus, "Imported shape JSON.");
    }
  });

  // Boot both builders
  syncThemeInputs();
  syncShapeInputs();
  updateUndoBtns();

  // Support remixing directly from Community Market: index.html?load=<id>&kind=<theme|shape>#builder
  try {
    const params = new URLSearchParams(window.location.search);
    const loadId = params.get("load");
    const loadKind = params.get("kind");
    if (loadId) {
      const sig = typeof AbortSignal !== "undefined" && AbortSignal.timeout ? AbortSignal.timeout(5000) : undefined;
      fetch("catalog.json", { cache: "no-store", signal: sig })
        .then(function (r) { return r.ok ? r.json() : null; })
        .then(function (data) {
          if (!data || !Array.isArray(data.entries)) return;
          const entry = data.entries.find(function (e) {
            return e.id === loadId && (!loadKind || e.kind === loadKind);
          });
          if (!entry) return;
          if (entry.kind === "theme" && entry.theme) {
            Object.assign(themeState, THEME_PRESETS["cyber-slate"], entry.theme);
            syncThemeInputs();
            setStatus(themeStatus, "Loaded from Market: " + entry.name);
          } else if (entry.kind === "shape" && entry.shape) {
            const tabBtn = document.querySelector('[data-builder-tab="shape"]');
            if (tabBtn) tabBtn.click();
            pushUndo();
            const base = cloneShape(SHAPE_PRESETS["gpu-ram-deck"]);
            shapeState = Object.assign(base, entry.shape, {
              slots: Array.isArray(entry.shape.slots) ? entry.shape.slots.slice() : base.slots,
              elements: Array.isArray(entry.shape.elements) ? entry.shape.elements.map(function (el, i) {
                return makeEl(el.id || ("el-" + (i + 1)), el.kind || "label", el.x || 8, el.y || 8, el.width || 80, el.height || 20, el);
              }) : base.elements
            });
            selectedIdx = shapeState.elements.length ? 0 : -1;
            syncShapeInputs();
            setStatus(shapeStatus, "Loaded from Market: " + entry.name);
          }
        })
        .catch(function () {});
    }
  } catch (_) {}
})();
