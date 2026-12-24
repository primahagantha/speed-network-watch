(function () {
  "use strict";

  const THEME_STORAGE_KEY = "snw-site-theme";
  const root = document.documentElement;
  const toggleBtn = document.getElementById("theme-toggle");

  function applyTheme(mode) {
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
  }
  let initial = "dark";
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === "light" || saved === "dark") initial = saved;
  } catch (_) {}
  applyTheme(initial);
  if (toggleBtn) {
    toggleBtn.addEventListener("click", function () {
      const next = root.getAttribute("data-theme") === "light" ? "dark" : "light";
      applyTheme(next);
      try { localStorage.setItem(THEME_STORAGE_KEY, next); } catch (_) {}
    });
  }

  function escapeHtml(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function parseHex(raw) {
    const h = String(raw || "").trim().replace(/^#/, "");
    if (/^[0-9a-fA-F]{6}$/.test(h)) {
      return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
    }
    if (/^[0-9a-fA-F]{3}$/.test(h)) {
      return [parseInt(h[0] + h[0], 16), parseInt(h[1] + h[1], 16), parseInt(h[2] + h[2], 16)];
    }
    return null;
  }

  function lum(rgb) {
    const ch = rgb.map(function (c) {
      const s = c / 255;
      return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
  }

  function contrastRatio(fg, bg) {
    const a = parseHex(fg);
    const b = parseHex(bg);
    if (!a || !b) return 0;
    const la = lum(a);
    const lb = lum(b);
    return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
  }

  function downloadJson(filename, obj) {
    const blob = new Blob([JSON.stringify(obj, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function copyPath(text, label) {
    const status = document.getElementById("market-status");
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () {
        if (status) status.textContent = "Copied " + label + ": " + text;
      }).catch(function () {
        if (status) status.textContent = text;
      });
    } else if (status) {
      status.textContent = text;
    }
  }

  const winBtn = document.getElementById("copy-win-path");
  if (winBtn) winBtn.addEventListener("click", function () {
    copyPath("%APPDATA%\\SpeedNetworkWatch\\themes\\", "Windows themes folder");
  });
  const linBtn = document.getElementById("copy-linux-path");
  if (linBtn) linBtn.addEventListener("click", function () {
    copyPath("~/.config/speed-network-watch/themes/", "Linux themes folder");
  });

  const grid = document.getElementById("market-grid");
  const stats = document.getElementById("market-stats");
  const emptyEl = document.getElementById("market-empty");
  const errEl = document.getElementById("market-error");
  const searchEl = document.getElementById("market-search");
  const statusEl = document.getElementById("market-status");

  let allEntries = [];
  let activeKind = "all";
  let activeTone = "all";

  function safeUrl(raw) {
    const u = String(raw || "").trim();
    return u.startsWith("https://github.com/") ? u : "";
  }

  function themePreviewHtml(entry) {
    const t = entry.theme || {};
    const bg = t.background || "#0F1216";
    const card = t.card_bg || "#181D23";
    const text = t.text || "#EEF2F6";
    const muted = t.text_muted || "#9CA7B5";
    const dl = t.download || "#2DD4BF";
    const ul = t.upload || "#F59E0B";
    const accent = t.accent || "#2DD4BF";
    const border = t.border || "#28303A";
    const r = Math.min(20, Math.max(2, Number(t.card_radius) || 10));
    const ratio = contrastRatio(text, card);
    const aaBadge = ratio >= 4.5
      ? '<span class="badge-pass">AA ' + ratio.toFixed(1) + ':1</span>'
      : '<span class="badge-fail">' + ratio.toFixed(1) + ':1</span>';
    return {
      badge: aaBadge,
      html:
        '<div class="market-swatch" style="background:' + escapeHtml(bg) + ';border-color:' + escapeHtml(border) + ';border-radius:' + r + 'px">' +
          '<div class="market-swatch-card" style="background:' + escapeHtml(card) + ';border-color:' + escapeHtml(border) + ';color:' + escapeHtml(text) + '">' +
            '<div style="display:flex;justify-content:space-between;font-family:var(--font-mono);font-size:.76rem;font-weight:700">' +
              '<span style="color:' + escapeHtml(dl) + '">&#9660; 84.2M</span>' +
              '<span style="color:' + escapeHtml(ul) + '">&#9650; 22.6M</span>' +
            '</div>' +
            '<div style="display:flex;gap:.3rem;margin-top:.45rem">' +
              '<span style="height:6px;flex:2;border-radius:3px;background:' + escapeHtml(dl) + '"></span>' +
              '<span style="height:6px;flex:1;border-radius:3px;background:' + escapeHtml(ul) + '"></span>' +
              '<span style="height:6px;flex:1;border-radius:3px;background:' + escapeHtml(accent) + '"></span>' +
            '</div>' +
            '<div style="font-size:.66rem;margin-top:.4rem;color:' + escapeHtml(muted) + '">' + escapeHtml(t.font_family || "System UI") + ' &middot; ' + (t.is_dark ? "Dark" : "Light") + '</div>' +
          '</div>' +
        '</div>'
    };
  }

  function shapePreviewHtml(entry) {
    const s = entry.shape || {};
    const w = Math.max(60, Number(s.width) || 200);
    const h = Math.max(20, Number(s.height) || 44);
    const r = Math.min(28, Number(s.corner_radius) || 10);
    const accent = s.accent_color || "#2DD4BF";
    const els = Array.isArray(s.elements) ? s.elements : [];
    const scale = Math.min(1, 210 / w, 66 / h);
    const pw = Math.round(w * scale);
    const ph = Math.round(h * scale);
    const blocks = els.length
      ? els.slice(0, 12).map(function (el) {
          const left = Math.max(0, Math.round((Number(el.x) || 0) * scale));
          const top = Math.max(0, Math.round((Number(el.y) || 0) * scale));
          const bw = Math.max(6, Math.round((Number(el.width) || 40) * scale));
          const bh = Math.max(4, Math.round((Number(el.height) || 12) * scale));
          const c = el.color || (String(el.kind || "").includes("upload") ? "#F59E0B" : accent);
          return '<span style="position:absolute;left:' + left + 'px;top:' + top + 'px;width:' + bw + 'px;height:' + bh + 'px;border-radius:2px;background:' + escapeHtml(c) + ';opacity:.55"></span>';
        }).join("")
      : '<span style="font-size:.68rem;color:#9CA7B5;font-family:var(--font-mono)">' + escapeHtml((s.slots || ["download", "upload"]).slice(0, 3).join(" &middot; ")) + '</span>';
    return {
      badge: '<span class="doc-pill" style="font-size:.68rem">' + w + '&times;' + h + ' px</span>',
      html:
        '<div class="market-swatch market-swatch-shape">' +
          '<div class="market-wireframe" style="width:' + pw + 'px;height:' + ph + 'px;border-radius:' + Math.round(r * scale) + 'px;border-color:' + escapeHtml(accent) + '">' + blocks + '</div>' +
        '</div>'
    };
  }

  function render() {
    if (!grid) return;
    const q = (searchEl ? searchEl.value : "").trim().toLowerCase();
    const filtered = allEntries.filter(function (entry) {
      if (activeKind !== "all" && entry.kind !== activeKind) return false;
      if (activeTone !== "all") {
        if (entry.kind !== "theme" || !entry.theme) return false;
        const isDark = Boolean(entry.theme.is_dark);
        if (activeTone === "dark" && !isDark) return false;
        if (activeTone === "light" && isDark) return false;
      }
      if (!q) return true;
      const hay = [
        entry.id, entry.name, entry.author, entry.description,
        (entry.tags || []).join(" ")
      ].join(" ").toLowerCase();
      return hay.indexOf(q) !== -1;
    });

    grid.innerHTML = "";
    if (emptyEl) emptyEl.hidden = filtered.length > 0;
    if (statusEl) {
      statusEl.textContent = "Showing " + filtered.length + " of " + allEntries.length + " entries.";
    }

    filtered.forEach(function (entry) {
      const card = document.createElement("article");
      card.className = "market-card";
      const preview = entry.kind === "theme" ? themePreviewHtml(entry) : shapePreviewHtml(entry);
      const authorUrl = safeUrl(entry.author_url);
      const authorHtml = authorUrl
        ? '<a href="' + escapeHtml(authorUrl) + '" target="_blank" rel="noopener noreferrer">@' + escapeHtml(entry.author) + '</a>'
        : '@' + escapeHtml(entry.author);
      const tags = (entry.tags || []).slice(0, 4).map(function (tag) {
        return '<span class="doc-pill" style="font-size:.68rem">' + escapeHtml(tag) + '</span>';
      }).join("");
      const kindLabel = entry.kind === "theme" ? "Theme" : "Shape";
      const featuredTag = entry.featured ? '<span class="doc-pill" style="font-size:.68rem;border-color:var(--accent);color:var(--text)">Featured</span>' : "";
      const payload = entry.kind === "theme" ? entry.theme : entry.shape;

      card.innerHTML =
        preview.html +
        '<div class="market-card-head">' +
          '<h3>' + escapeHtml(entry.name) + '</h3>' +
          preview.badge +
        '</div>' +
        '<p class="market-card-desc">' + escapeHtml(entry.description || "") + '</p>' +
        '<div class="market-card-meta">' +
          '<span class="doc-pill" style="font-size:.68rem">' + kindLabel + '</span>' +
          featuredTag +
          tags +
        '</div>' +
        '<div class="market-card-foot">' +
          '<span style="font-size:.76rem;color:var(--text-muted)">by ' + authorHtml + '</span>' +
          '<button type="button" class="btn btn-primary btn-sm" style="min-height:32px;padding:0 .65rem;font-size:.76rem">Download .json</button>' +
        '</div>';

      const btn = card.querySelector("button");
      if (btn && payload) {
        btn.addEventListener("click", function () {
          downloadJson(entry.id + ".json", payload);
          if (statusEl) {
            const folder = entry.kind === "theme" ? "themes" : "shapes";
            statusEl.textContent = "Downloaded " + entry.id + ".json. Drop it into your config " + folder + "/ folder and click Reload Custom.";
          }
        });
      }
      grid.appendChild(card);
    });
  }

  document.querySelectorAll("[data-market-kind]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      activeKind = btn.getAttribute("data-market-kind") || "all";
      document.querySelectorAll("[data-market-kind]").forEach(function (b) {
        b.classList.toggle("is-active", b === btn);
      });
      render();
    });
  });

  document.querySelectorAll("[data-market-tone]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      activeTone = btn.getAttribute("data-market-tone") || "all";
      document.querySelectorAll("[data-market-tone]").forEach(function (b) {
        b.classList.toggle("is-active", b === btn);
      });
      render();
    });
  });

  if (searchEl) searchEl.addEventListener("input", render);

  fetch("catalog.json", { cache: "no-store" })
    .then(function (res) {
      if (!res.ok) throw new Error("HTTP " + res.status);
      return res.json();
    })
    .then(function (data) {
      allEntries = Array.isArray(data.entries) ? data.entries : [];
      const themesCount = allEntries.filter(function (e) { return e.kind === "theme"; }).length;
      const shapesCount = allEntries.filter(function (e) { return e.kind === "shape"; }).length;
      if (stats) {
        stats.innerHTML =
          '<span class="doc-pill">' + allEntries.length + ' total entries</span>' +
          '<span class="doc-pill">' + themesCount + ' themes</span>' +
          '<span class="doc-pill">' + shapesCount + ' widget shapes</span>' +
          '<span class="doc-pill">Updated ' + escapeHtml(data.updated_at || "2026-12-24") + '</span>';
      }
      render();
    })
    .catch(function () {
      if (errEl) errEl.hidden = false;
      if (stats) stats.innerHTML = '<span class="doc-pill">Catalog unavailable</span>';
    });
})();
