(function () {
  "use strict";

  const THEME_STORAGE_KEY = "snw-site-theme";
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

  const THEME_PRESETS = {
    "cyber-slate": {
      id: "cyber-slate",
      name: "Cyber Slate",
      author: "primahagantha",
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
      danger: "#F87171"
    },
    "matcha-light": {
      id: "matcha-light",
      name: "Matcha Light",
      author: "primahagantha",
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
      danger: "#B42318"
    },
    "midnight-rose": {
      id: "midnight-rose",
      name: "Midnight Rose",
      author: "primahagantha",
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
      danger: "#FDA4AF"
    }
  };

  const SHAPE_PRESETS = {
    "compact-ribbon": {
      id: "compact-ribbon",
      name: "Compact Ribbon",
      author: "primahagantha",
      description: "Slim horizontal pill bar showing live download and upload rates without extra chrome.",
      width: 210,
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
      slots: ["download", "upload"]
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
      slots: ["download", "upload", "sparkline", "cpu_ram"]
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
      slots: ["download", "upload", "sparkline", "cpu_ram"]
    }
  };

  function safeSlug(raw, fallback) {
    const cleaned = String(raw || "")
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48);
    return cleaned || fallback;
  }

  function normalizeHex(raw, fallback) {
    const s = String(raw || "").trim().replace(/^#/, "");
    if (/^[0-9a-fA-F]{6}$/.test(s)) {
      return "#" + s.toUpperCase();
    }
    return fallback;
  }

  function clamp(num, lo, hi, fallback) {
    const n = Number(num);
    if (!Number.isFinite(n)) return fallback;
    return Math.min(hi, Math.max(lo, Math.round(n)));
  }

  function channelLinear(byte) {
    const c = (byte & 255) / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  }

  function contrastRatio(hexA, hexB) {
    const a = parseInt(hexA.slice(1), 16);
    const b = parseInt(hexB.slice(1), 16);
    const l1 = 0.2126 * channelLinear(a >> 16) + 0.7152 * channelLinear(a >> 8) + 0.0722 * channelLinear(a);
    const l2 = 0.2126 * channelLinear(b >> 16) + 0.7152 * channelLinear(b >> 8) + 0.0722 * channelLinear(b);
    const hi = Math.max(l1, l2);
    const lo = Math.min(l1, l2);
    return (hi + 0.05) / (lo + 0.05);
  }

  function downloadJson(filename, obj) {
    const blob = new Blob([JSON.stringify(obj, null, 2) + "\n"], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
  }

  function setStatus(el, msg) {
    if (!el) return;
    el.textContent = msg;
    setTimeout(function () {
      if (el.textContent === msg) el.textContent = "";
    }, 2800);
  }

  // Site dark/light theme switcher
  const root = document.documentElement;
  const themeToggle = document.getElementById("theme-toggle");

  function applySiteTheme(mode) {
    const resolved = mode === "light" ? "light" : "dark";
    root.setAttribute("data-theme", resolved);
    if (themeToggle) {
      themeToggle.setAttribute("aria-label", resolved === "dark" ? "Switch to light theme" : "Switch to dark theme");
      themeToggle.setAttribute("title", resolved === "dark" ? "Switch to light theme" : "Switch to dark theme");
      const sun = themeToggle.querySelector(".icon-sun");
      const moon = themeToggle.querySelector(".icon-moon");
      if (sun && moon) {
        sun.style.display = resolved === "dark" ? "block" : "none";
        moon.style.display = resolved === "light" ? "block" : "none";
      }
    }
  }

  let initialTheme = "dark";
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === "light" || saved === "dark") {
      initialTheme = saved;
    } else if (window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches) {
      initialTheme = "light";
    }
  } catch (_err) {
    // ignore storage errors
  }
  applySiteTheme(initialTheme);

  if (themeToggle) {
    themeToggle.addEventListener("click", function () {
      const next = root.getAttribute("data-theme") === "light" ? "dark" : "light";
      applySiteTheme(next);
      try {
        localStorage.setItem(THEME_STORAGE_KEY, next);
      } catch (_err) {
        // ignore storage errors
      }
    });
  }

  // Hero widget shape switcher
  const heroWidget = document.getElementById("hero-widget-preview");
  document.querySelectorAll("[data-hero-shape]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const shape = btn.getAttribute("data-hero-shape");
      document.querySelectorAll("[data-hero-shape]").forEach(function (b) {
        b.classList.toggle("is-active", b === btn);
      });
      if (!heroWidget) return;
      heroWidget.className = "hero-widget shape-" + shape;
      if (shape === "twoRow") {
        heroWidget.innerHTML =
          '<div><span class="dl">&#9660;</span> <strong>84.2</strong> <span style="opacity:.7">Mbps</span></div>' +
          '<div><span class="ul">&#9650;</span> <strong>22.6</strong> <span style="opacity:.7">Mbps</span></div>';
      } else if (shape === "pill") {
        heroWidget.innerHTML =
          '<span style="width:7px;height:7px;border-radius:999px;background:#34d399;display:inline-block"></span>' +
          '<span class="dl">&#9660; 84.2</span>' +
          '<span class="ul">&#9650; 22.6</span>' +
          '<span style="opacity:.65">Mbps</span>';
      } else {
        heroWidget.innerHTML =
          '<span class="dl">&#9660; 84.2M</span>' +
          '<span style="opacity:.35">|</span>' +
          '<span class="ul">&#9650; 22.6M</span>' +
          '<span style="opacity:.35">|</span>' +
          '<span style="opacity:.75">CPU 8%</span>';
      }
    });
  });

  // Preview gallery tabs + graceful fallback if images are absent
  document.querySelectorAll("[data-preview-tab]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const id = btn.getAttribute("data-preview-tab");
      document.querySelectorAll("[data-preview-tab]").forEach(function (b) {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      document.querySelectorAll("[data-preview-panel]").forEach(function (panel) {
        panel.classList.toggle("is-active", panel.getAttribute("data-preview-panel") === id);
      });
    });
  });

  document.querySelectorAll(".preview-img").forEach(function (img) {
    const panel = img.closest(".preview-panel");
    function markFallback() {
      if (panel) panel.classList.add("is-fallback");
    }
    img.addEventListener("error", markFallback);
    if (img.complete && img.naturalWidth === 0) {
      markFallback();
    }
  });

  // Builder mode tabs
  document.querySelectorAll("[data-builder-tab]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      const mode = btn.getAttribute("data-builder-tab");
      document.querySelectorAll("[data-builder-tab]").forEach(function (b) {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      document.querySelectorAll("[data-builder-pane]").forEach(function (pane) {
        pane.classList.toggle("is-active", pane.getAttribute("data-builder-pane") === mode);
      });
    });
  });

  // Theme Builder
  const themeState = Object.assign({}, THEME_PRESETS["cyber-slate"]);
  const themeColorsHost = document.getElementById("theme-color-fields");
  const themeIdInput = document.getElementById("theme-id");
  const themeNameInput = document.getElementById("theme-name");
  const themeAuthorInput = document.getElementById("theme-author");
  const themeDarkInput = document.getElementById("theme-is-dark");
  const themeJsonOut = document.getElementById("theme-json-out");
  const themeStatus = document.getElementById("theme-status");
  const themeLiveCard = document.getElementById("theme-live-card");
  const contrastList = document.getElementById("theme-contrast-list");

  function buildThemeObject() {
    const obj = {
      schema_version: 1,
      id: safeSlug(themeState.id, "custom-theme"),
      name: (themeState.name || "Custom Theme").trim().slice(0, 64),
      author: (themeState.author || "").trim().slice(0, 64),
      is_dark: Boolean(themeState.is_dark)
    };
    COLOR_KEYS.forEach(function (pair) {
      obj[pair[0]] = normalizeHex(themeState[pair[0]], "#000000");
    });
    return obj;
  }

  function renderThemeColorFields() {
    if (!themeColorsHost) return;
    themeColorsHost.innerHTML = "";
    COLOR_KEYS.forEach(function (pair) {
      const key = pair[0];
      const label = pair[1];
      const wrap = document.createElement("div");
      wrap.className = "field";
      const lbl = document.createElement("label");
      lbl.setAttribute("for", "tcolor-" + key);
      lbl.textContent = label;
      const row = document.createElement("div");
      row.className = "color-input-row";
      const picker = document.createElement("input");
      picker.type = "color";
      picker.id = "tcolor-" + key;
      picker.value = themeState[key];
      const text = document.createElement("input");
      text.type = "text";
      text.maxLength = 7;
      text.value = themeState[key];
      text.setAttribute("aria-label", label + " hex color");

      picker.addEventListener("input", function () {
        const hex = picker.value.toUpperCase();
        themeState[key] = hex;
        text.value = hex;
        updateThemePreview();
      });
      text.addEventListener("input", function () {
        if (/^#?[0-9a-fA-F]{6}$/.test(text.value.trim())) {
          const hex = normalizeHex(text.value, themeState[key]);
          themeState[key] = hex;
          picker.value = hex;
          updateThemePreview();
        }
      });

      row.appendChild(picker);
      row.appendChild(text);
      wrap.appendChild(lbl);
      wrap.appendChild(row);
      themeColorsHost.appendChild(wrap);
    });
  }

  function updateThemePreview() {
    const t = buildThemeObject();
    if (themeJsonOut) {
      themeJsonOut.textContent = JSON.stringify(t, null, 2);
    }
    if (themeLiveCard) {
      themeLiveCard.style.background = t.background;
      themeLiveCard.style.borderColor = t.border;
      themeLiveCard.style.color = t.text;
      themeLiveCard.innerHTML =
        '<div style="display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid ' + t.border_soft + ';padding-bottom:.45rem">' +
          '<strong style="font-size:.9rem">' + escapeHtml(t.name) + '</strong>' +
          '<span style="font-size:.72rem;padding:.12rem .45rem;border-radius:999px;background:' + t.active_bg + ';color:' + t.active_fg + ';font-weight:700">Live Preview</span>' +
        '</div>' +
        '<div class="theme-live-grid">' +
          '<div style="background:' + t.sidebar_bg + ';border:1px solid ' + t.border_soft + ';border-radius:6px;padding:.45rem;font-size:.76rem">' +
            '<div style="background:' + t.active_bg + ';color:' + t.active_fg + ';padding:.22rem .4rem;border-radius:4px;font-weight:600;margin-bottom:.22rem">Dashboard</div>' +
            '<div style="color:' + t.text_muted + ';padding:.18rem .4rem">Speed Test</div>' +
            '<div style="color:' + t.text_muted + ';padding:.18rem .4rem">Wi-Fi</div>' +
          '</div>' +
          '<div style="background:' + t.card_bg + ';border:1px solid ' + t.border + ';border-radius:6px;padding:.6rem">' +
            '<div style="display:flex;justify-content:space-between;gap:.5rem;margin-bottom:.45rem">' +
              '<div><div style="font-size:.7rem;color:' + t.text_muted + '">DOWNLOAD</div><div class="mono" style="font-weight:700;font-size:1.05rem;color:' + t.download + '">84.2 Mbps</div></div>' +
              '<div><div style="font-size:.7rem;color:' + t.text_muted + '">UPLOAD</div><div class="mono" style="font-weight:700;font-size:1.05rem;color:' + t.upload + '">22.6 Mbps</div></div>' +
            '</div>' +
            '<div style="display:flex;gap:.45rem;align-items:center;font-size:.74rem;flex-wrap:wrap">' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.12rem .4rem;border-radius:4px;color:' + t.success + '">OK</span>' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.12rem .4rem;border-radius:4px;color:' + t.warning + '">Warn</span>' +
              '<span style="background:' + t.card_alt + ';border:1px solid ' + t.border_soft + ';padding:.12rem .4rem;border-radius:4px;color:' + t.danger + '">Loss</span>' +
              '<span style="margin-left:auto;color:' + t.accent + ';font-weight:600">Action</span>' +
            '</div>' +
          '</div>' +
        '</div>';
    }
    if (contrastList) {
      const checks = [
        ["text/card", t.text, t.card_bg],
        ["muted/card", t.text_muted, t.card_bg],
        ["active fg/bg", t.active_fg, t.active_bg],
        ["accent/card", t.accent, t.card_bg],
        ["dl/card", t.download, t.card_bg],
        ["ul/card", t.upload, t.card_bg]
      ];
      contrastList.innerHTML = checks.map(function (c) {
        const ratio = contrastRatio(c[1], c[2]);
        const pass = ratio >= 4.5;
        return '<div class="contrast-item"><span>' + c[0] + '</span><span>' + ratio.toFixed(2) + ':1 <span class="' + (pass ? "badge-pass" : "badge-fail") + '">' + (pass ? "AA" : "LOW") + '</span></span></div>';
      }).join("");
    }
  }

  function escapeHtml(s) {
    return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }

  function loadThemePreset(key) {
    const preset = THEME_PRESETS[key];
    if (!preset) return;
    Object.assign(themeState, preset);
    if (themeIdInput) themeIdInput.value = preset.id;
    if (themeNameInput) themeNameInput.value = preset.name;
    if (themeAuthorInput) themeAuthorInput.value = preset.author;
    if (themeDarkInput) themeDarkInput.checked = preset.is_dark;
    renderThemeColorFields();
    updateThemePreview();
  }

  document.querySelectorAll("[data-theme-preset]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      loadThemePreset(btn.getAttribute("data-theme-preset"));
    });
  });
  if (themeIdInput) themeIdInput.addEventListener("input", function () { themeState.id = themeIdInput.value; updateThemePreview(); });
  if (themeNameInput) themeNameInput.addEventListener("input", function () { themeState.name = themeNameInput.value; updateThemePreview(); });
  if (themeAuthorInput) themeAuthorInput.addEventListener("input", function () { themeState.author = themeAuthorInput.value; updateThemePreview(); });
  if (themeDarkInput) themeDarkInput.addEventListener("change", function () { themeState.is_dark = themeDarkInput.checked; updateThemePreview(); });

  const copyThemeBtn = document.getElementById("copy-theme-json");
  if (copyThemeBtn) {
    copyThemeBtn.addEventListener("click", function () {
      const json = JSON.stringify(buildThemeObject(), null, 2);
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(json).then(function () {
          setStatus(themeStatus, "Theme JSON copied.");
        });
      }
    });
  }
  const dlThemeBtn = document.getElementById("download-theme-json");
  if (dlThemeBtn) {
    dlThemeBtn.addEventListener("click", function () {
      const obj = buildThemeObject();
      downloadJson(obj.id + ".json", obj);
      setStatus(themeStatus, "Downloaded " + obj.id + ".json");
    });
  }

  // Shape Builder
  const shapeState = Object.assign({}, SHAPE_PRESETS["streamer-bar"], {
    slots: SHAPE_PRESETS["streamer-bar"].slots.slice()
  });
  const shapeIds = {
    id: document.getElementById("shape-id"),
    name: document.getElementById("shape-name"),
    author: document.getElementById("shape-author"),
    description: document.getElementById("shape-desc"),
    width: document.getElementById("shape-width"),
    height: document.getElementById("shape-height"),
    corner_radius: document.getElementById("shape-radius"),
    orientation: document.getElementById("shape-orient"),
    padding_x: document.getElementById("shape-padx"),
    padding_y: document.getElementById("shape-pady"),
    border_width: document.getElementById("shape-border"),
    bg_opacity_percent: document.getElementById("shape-opacity"),
    show_sparkline: document.getElementById("shape-sparkline"),
    show_units: document.getElementById("shape-units"),
    show_cpu_ram: document.getElementById("shape-cpuram")
  };
  const shapeJsonOut = document.getElementById("shape-json-out");
  const shapeStatus = document.getElementById("shape-status");
  const shapeLiveBox = document.getElementById("shape-live-box");

  function buildShapeObject() {
    const selectedSlots = [];
    document.querySelectorAll("[data-shape-slot]").forEach(function (cb) {
      if (cb.checked) selectedSlots.push(cb.getAttribute("data-shape-slot"));
    });
    return {
      schema_version: 1,
      id: safeSlug(shapeState.id, "custom-shape"),
      name: (shapeState.name || "Custom Shape").trim().slice(0, 64),
      author: (shapeState.author || "").trim().slice(0, 64),
      description: (shapeState.description || "").trim().slice(0, 200),
      width: clamp(shapeState.width, 90, 600, 220),
      height: clamp(shapeState.height, 24, 320, 42),
      corner_radius: clamp(shapeState.corner_radius, 0, 48, 8),
      show_sparkline: Boolean(shapeState.show_sparkline),
      show_units: Boolean(shapeState.show_units),
      show_cpu_ram: Boolean(shapeState.show_cpu_ram),
      orientation: shapeState.orientation === "vertical" ? "vertical" : "horizontal",
      padding_x: clamp(shapeState.padding_x, 0, 32, 10),
      padding_y: clamp(shapeState.padding_y, 0, 24, 6),
      border_width: clamp(shapeState.border_width, 0, 4, 1),
      bg_opacity_percent: clamp(shapeState.bg_opacity_percent, 40, 100, 90),
      slots: selectedSlots.length ? selectedSlots : ["download", "upload"]
    };
  }

  function updateShapePreview() {
    const s = buildShapeObject();
    if (shapeJsonOut) {
      shapeJsonOut.textContent = JSON.stringify(s, null, 2);
    }
    if (shapeLiveBox) {
      shapeLiveBox.className = "shape-live-box" + (s.orientation === "vertical" ? " vertical" : "");
      shapeLiveBox.style.width = s.width + "px";
      shapeLiveBox.style.minHeight = s.height + "px";
      shapeLiveBox.style.borderRadius = s.corner_radius + "px";
      shapeLiveBox.style.padding = s.padding_y + "px " + s.padding_x + "px";
      shapeLiveBox.style.borderWidth = s.border_width + "px";
      shapeLiveBox.style.background = "rgba(21, 24, 28, " + (s.bg_opacity_percent / 100).toFixed(2) + ")";
      const unit = s.show_units ? " Mbps" : "";
      const parts = [];
      s.slots.forEach(function (slot) {
        if (slot === "download") parts.push('<span style="color:#2DD4BF;white-space:nowrap">&#9660; 84.2' + unit + '</span>');
        if (slot === "upload") parts.push('<span style="color:#F59E0B;white-space:nowrap">&#9650; 22.6' + unit + '</span>');
        if (slot === "combined") parts.push('<span style="color:#5EEAD4;white-space:nowrap">&#8645; 106.8' + unit + '</span>');
        if (slot === "sparkline" && s.show_sparkline) {
          parts.push('<svg width="46" height="16" viewBox="0 0 46 16" aria-hidden="true"><polyline fill="none" stroke="#2DD4BF" stroke-width="1.6" points="0,12 7,9 14,11 21,5 28,7 35,3 46,6"/></svg>');
        }
        if (slot === "cpu_ram" && s.show_cpu_ram) {
          parts.push('<span style="color:#9CA7B5;font-size:.7rem;white-space:nowrap">C 8% R 41%</span>');
        }
      });
      shapeLiveBox.innerHTML = parts.join("");
    }
  }

  function loadShapePreset(key) {
    const preset = SHAPE_PRESETS[key];
    if (!preset) return;
    Object.assign(shapeState, preset, { slots: preset.slots.slice() });
    Object.keys(shapeIds).forEach(function (k) {
      const el = shapeIds[k];
      if (!el) return;
      if (el.type === "checkbox") el.checked = Boolean(preset[k]);
      else el.value = preset[k];
    });
    document.querySelectorAll("[data-shape-slot]").forEach(function (cb) {
      cb.checked = preset.slots.indexOf(cb.getAttribute("data-shape-slot")) !== -1;
    });
    updateShapePreview();
  }

  document.querySelectorAll("[data-shape-preset]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      loadShapePreset(btn.getAttribute("data-shape-preset"));
    });
  });

  Object.keys(shapeIds).forEach(function (k) {
    const el = shapeIds[k];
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

  const copyShapeBtn = document.getElementById("copy-shape-json");
  if (copyShapeBtn) {
    copyShapeBtn.addEventListener("click", function () {
      const json = JSON.stringify(buildShapeObject(), null, 2);
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(json).then(function () {
          setStatus(shapeStatus, "Shape JSON copied.");
        });
      }
    });
  }
  const dlShapeBtn = document.getElementById("download-shape-json");
  if (dlShapeBtn) {
    dlShapeBtn.addEventListener("click", function () {
      const obj = buildShapeObject();
      downloadJson(obj.id + ".json", obj);
      setStatus(shapeStatus, "Downloaded " + obj.id + ".json");
    });
  }

  // ---- Schema v2 advanced controls (typography, icons, freeform elements) ----
  function v2Val(id, fallback) {
    const el = document.getElementById(id);
    return el && el.value !== "" ? el.value : fallback;
  }
  function v2Num(id, fallback, min, max) {
    return clamp(Number(v2Val(id, fallback)), min, max, fallback);
  }

  const originalBuildThemeObject = buildThemeObject;
  buildThemeObject = function () {
    const obj = originalBuildThemeObject();
    obj.schema_version = 2;
    obj.font_family = (v2Val("theme-font", "Inter") || "Inter").trim().slice(0, 48);
    obj.numeric_font_family = (v2Val("theme-numfont", "JetBrains Mono") || "JetBrains Mono").trim().slice(0, 48);
    obj.font_scale_percent = Math.round(v2Num("theme-scale", 100, 85, 135));
    obj.card_radius = Math.round(v2Num("theme-radius", 12, 0, 28));
    obj.icon_download = (v2Val("theme-icon-dl", "▼") || "▼").slice(0, 8);
    obj.icon_upload = (v2Val("theme-icon-ul", "▲") || "▲").slice(0, 8);
    obj.icon_cpu = (v2Val("theme-icon-cpu", "◈") || "◈").slice(0, 8);
    obj.icon_ram = (v2Val("theme-icon-ram", "▤") || "▤").slice(0, 8);
    obj.icon_gpu = (v2Val("theme-icon-gpu", "✦") || "✦").slice(0, 8);
    obj.widget_rel_x = Number(v2Val("theme-wx", 0.94));
    obj.widget_rel_y = Number(v2Val("theme-wy", 0.02));
    obj.widget_scale_percent = Math.round(v2Num("theme-wscale", 100, 70, 150));
    const logo = v2Val("theme-logo-svg", "");
    if (logo && /<svg[\s>]/i.test(logo) && !/<script|on[a-z]+\s*=|foreignObject|javascript:/i.test(logo)) {
      obj.logo_svg = logo.slice(0, 4096);
    }
    return obj;
  };

  const V2_KINDS = ["download", "upload", "combined", "speed_peak", "cpu_percent", "ram_percent", "ram_used", "ram_used_total", "gpu_percent", "gpu_name", "gpu_vram", "gpu_vram_used", "disk_used", "disk_free", "battery_percent", "uptime", "ping", "adapter", "status_dot", "icon_download", "icon_upload", "custom_icon", "logo", "label", "separator", "sparkline", "meter_ram", "meter_cpu", "meter_gpu"];
  const V2_FORMATS = ["auto", "percent", "bytesUsed", "usedTotal", "percentAndUsed", "speed", "raw"];
  let v2Elements = [
    { id: "el1", kind: "download", x: 28, y: 10, width: 100, height: 22, format: "auto" },
    { id: "el2", kind: "upload", x: 28, y: 34, width: 100, height: 22, format: "auto" },
    { id: "el3", kind: "ram_percent", x: 128, y: 10, width: 110, height: 22, format: "bytesUsed" },
    { id: "el4", kind: "gpu_percent", x: 128, y: 34, width: 110, height: 22, format: "percent" }
  ];
  const v2ElementsHost = document.getElementById("v2-elements");
  function renderV2Elements() {
    if (!v2ElementsHost) return;
    v2ElementsHost.innerHTML = "";
    v2Elements.forEach(function (el, idx) {
      const row = document.createElement("div");
      row.className = "v2-el-row";
      row.setAttribute("data-v2-idx", String(idx));
      const kindSel = document.createElement("select");
      V2_KINDS.forEach(function (k) {
        const o = document.createElement("option");
        o.value = k; o.textContent = k;
        if (k === el.kind) o.selected = true;
        kindSel.appendChild(o);
      });
      kindSel.setAttribute("data-v2-field", "kind");
      row.appendChild(kindSel);
      ["x", "y", "width", "height"].forEach(function (f) {
        const inp = document.createElement("input");
        inp.type = "number"; inp.min = "0"; inp.max = "600";
        inp.value = String(el[f]);
        inp.setAttribute("data-v2-field", f);
        inp.setAttribute("aria-label", f);
        row.appendChild(inp);
      });
      const fmtSel = document.createElement("select");
      V2_FORMATS.forEach(function (f) {
        const o = document.createElement("option");
        o.value = f; o.textContent = f;
        if (f === el.format) o.selected = true;
        fmtSel.appendChild(o);
      });
      fmtSel.setAttribute("data-v2-field", "format");
      row.appendChild(fmtSel);
      const rm = document.createElement("button");
      rm.type = "button"; rm.className = "v2-el-remove"; rm.textContent = "✕";
      rm.setAttribute("data-v2-remove", String(idx));
      row.appendChild(rm);
      v2ElementsHost.appendChild(row);
    });
  }
  if (v2ElementsHost) {
    v2ElementsHost.addEventListener("input", function (e) {
      const row = e.target.closest("[data-v2-idx]");
      const field = e.target.getAttribute("data-v2-field");
      if (!row || !field) return;
      const idx = Number(row.getAttribute("data-v2-idx"));
      v2Elements[idx][field] = field === "kind" || field === "format" ? e.target.value : Number(e.target.value);
      updateShapePreview();
    });
    v2ElementsHost.addEventListener("change", function (e) {
      const row = e.target.closest("[data-v2-idx]");
      const field = e.target.getAttribute("data-v2-field");
      if (!row || !field) return;
      const idx = Number(row.getAttribute("data-v2-idx"));
      v2Elements[idx][field] = field === "kind" || field === "format" ? e.target.value : Number(e.target.value);
      updateShapePreview();
    });
    v2ElementsHost.addEventListener("click", function (e) {
      const btn = e.target.closest("[data-v2-remove]");
      if (!btn) return;
      v2Elements.splice(Number(btn.getAttribute("data-v2-remove")), 1);
      renderV2Elements();
      updateShapePreview();
    });
  }
  const addElBtn = document.getElementById("v2-add-element");
  if (addElBtn) {
    addElBtn.addEventListener("click", function () {
      v2Elements.push({
        id: "el" + Date.now().toString(36),
        kind: "label",
        x: 12 + (v2Elements.length % 3) * 64,
        y: 12 + Math.floor(v2Elements.length / 3) * 24,
        width: 80, height: 20, format: "auto"
      });
      renderV2Elements();
      updateShapePreview();
    });
  }
  renderV2Elements();

  const originalBuildShapeObject = buildShapeObject;
  buildShapeObject = function () {
    const obj = originalBuildShapeObject();
    obj.schema_version = 2;
    obj.layout_mode = v2Val("shape-layout-mode", "freeform") === "flex" ? "flex" : "freeform";
    obj.body_shape = v2Val("shape-body-shape", "roundedRect");
    obj.accent_color = normalizeHex(v2Val("shape-accent", "#2DD4BF"), "#2DD4BF");
    const bc = v2Val("shape-border-color", "");
    if (bc) obj.border_color = normalizeHex(bc, "#2D3648");
    const ge = v2Val("shape-gradient", "");
    if (ge) obj.gradient_end = normalizeHex(ge, "#0F172A");
    obj.font_family = (v2Val("shape-font", "Segoe UI") || "Segoe UI").trim().slice(0, 48);
    obj.font_size_pt = v2Num("shape-font-size", 11, 6, 32);
    obj.icon_style = v2Val("shape-icon-style", "arrows");
    obj.download_icon = v2Val("shape-dl-icon", "▼").slice(0, 8);
    obj.upload_icon = v2Val("shape-ul-icon", "▲").slice(0, 8);
    obj.elements = v2Elements.map(function (e, i) {
      return {
        id: e.id || ("el" + (i + 1)),
        kind: e.kind,
        x: clamp(Number(e.x) || 0, 0, 560),
        y: clamp(Number(e.y) || 0, 0, 280),
        width: clamp(Number(e.width) || 80, 12, 560),
        height: clamp(Number(e.height) || 20, 8, 280),
        format: e.format || "auto"
      };
    });
    return obj;
  };

  document.querySelectorAll(".v2-details input, .v2-details select").forEach(function (inp) {
    if (inp.closest("#v2-elements")) return;
    const evt = inp.tagName === "SELECT" ? "change" : "input";
    inp.addEventListener(evt, function () {
      if (inp.closest("[data-builder-pane=\"theme\"]")) updateThemePreview();
      else updateShapePreview();
    });
  });

  loadThemePreset("cyber-slate");
  loadShapePreset("streamer-bar");
})();
