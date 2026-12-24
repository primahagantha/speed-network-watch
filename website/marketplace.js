(function () {
  "use strict";

  const THEME_STORAGE_KEY = "snw-site-theme";
  const FAV_STORAGE_KEY = "snw-market-favs";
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
  let initial = window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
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

  function loadFavs() {
    try {
      const raw = JSON.parse(localStorage.getItem(FAV_STORAGE_KEY) || "[]");
      return new Set(Array.isArray(raw) ? raw : []);
    } catch (_) {
      return new Set();
    }
  }
  function saveFavs(set) {
    try { localStorage.setItem(FAV_STORAGE_KEY, JSON.stringify(Array.from(set))); } catch (_) {}
  }
  const favs = loadFavs();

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

  function announce(msg) {
    const status = document.getElementById("market-status");
    if (status) status.textContent = msg;
  }

  function copyText(text, okMsg) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { announce(okMsg); }).catch(function () { announce("Clipboard blocked by browser."); });
    } else {
      announce(okMsg);
    }
  }

  const winBtn = document.getElementById("copy-win-path");
  if (winBtn) winBtn.addEventListener("click", function () {
    copyText("%APPDATA%\\SpeedNetworkWatch\\themes\\", "Copied Windows path: %APPDATA%\\SpeedNetworkWatch\\themes\\");
  });
  const linBtn = document.getElementById("copy-linux-path");
  if (linBtn) linBtn.addEventListener("click", function () {
    copyText("~/.config/speed-network-watch/themes/", "Copied Linux path: ~/.config/speed-network-watch/themes/");
  });

  // Fallback light-dismiss for browsers without <dialog closedby="any"> (e.g. Safari)
  const previewDialog = document.getElementById("market-preview-dialog");
  if (previewDialog && !("closedBy" in HTMLDialogElement.prototype)) {
    previewDialog.addEventListener("click", function (event) {
      if (event.target !== previewDialog) return;
      const rect = previewDialog.getBoundingClientRect();
      const inside =
        rect.top <= event.clientY &&
        event.clientY <= rect.top + rect.height &&
        rect.left <= event.clientX &&
        event.clientX <= rect.left + rect.width;
      if (!inside) previewDialog.close();
    });
  }

  const grid = document.getElementById("market-grid");
  const stats = document.getElementById("market-stats");
  const emptyEl = document.getElementById("market-empty");
  const errEl = document.getElementById("market-error");
  const searchEl = document.getElementById("market-search");
  const sortEl = document.getElementById("market-sort");

  let allEntries = [];
  let activeKind = "all";
  let activeTone = "all";
  let activeModalEntry = null;

  function safeUrl(raw) {
    const u = String(raw || "").trim();
    return u.startsWith("https://github.com/") ? u : "";
  }

  function themeContrast(entry) {
    const t = entry.theme || {};
    return contrastRatio(t.text || "#EEF2F6", t.card_bg || "#181D23");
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
    const ratio = themeContrast(entry);
    const aaBadge = ratio >= 4.5
      ? '<span class="badge-pass">AA ' + ratio.toFixed(1) + ':1</span>'
      : '<span class="badge-fail">' + ratio.toFixed(1) + ':1</span>';
    return {
      badge: aaBadge,
      html:
        '<div class="market-swatch" style="background:' + escapeHtml(bg) + ';border-color:' + escapeHtml(border) + ';border-radius:' + r + 'px">' +
          '<div class="market-swatch-card" style="background:' + escapeHtml(card) + ';border-color:' + escapeHtml(border) + ';color:' + escapeHtml(text) + '">' +
            '<div style="display:flex;justify-content:space-between;font-family:var(--font-mono);font-size:.76rem;font-weight:700">' +
              '<span style="color:' + escapeHtml(dl) + '">DL 84.2M</span>' +
              '<span style="color:' + escapeHtml(ul) + '">UL 22.6M</span>' +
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

  function shapePreviewHtml(entry, big) {
    const s = entry.shape || {};
    const w = Math.max(60, Number(s.width) || 200);
    const h = Math.max(20, Number(s.height) || 44);
    const r = Math.min(28, Number(s.corner_radius) || 10);
    const accent = s.accent_color || "#2DD4BF";
    const els = Array.isArray(s.elements) ? s.elements : [];
    const scale = big ? Math.min(1.6, 520 / w, 160 / h) : Math.min(1, 210 / w, 66 / h);
    const pw = Math.round(w * scale);
    const ph = Math.round(h * scale);
    const blocks = els.length
      ? els.slice(0, 24).map(function (el) {
          const left = Math.max(0, Math.round((Number(el.x) || 0) * scale));
          const top = Math.max(0, Math.round((Number(el.y) || 0) * scale));
          const bw = Math.max(8, Math.round((Number(el.width) || 40) * scale));
          const bh = Math.max(6, Math.round((Number(el.height) || 12) * scale));
          const c = el.color || (String(el.kind || "").includes("upload") ? "#F59E0B" : accent);
          return '<span title="' + escapeHtml(el.kind) + '" style="position:absolute;left:' + left + 'px;top:' + top + 'px;width:' + bw + 'px;height:' + bh + 'px;border-radius:3px;background:' + escapeHtml(c) + ';opacity:.65;display:flex;align-items:center;justify-content:center;font-size:' + (big ? '.64rem' : '0') + ';color:#0f1216;font-weight:700;overflow:hidden">' + (big ? escapeHtml(el.kind) : '') + '</span>';
        }).join("")
      : '<span style="font-size:.72rem;color:#9CA7B5;font-family:var(--font-mono)">' + escapeHtml((s.slots || ["download", "upload"]).slice(0, 4).join(" / ")) + '</span>';
    return {
      badge: '<span class="doc-pill" style="font-size:.68rem">' + w + '&times;' + h + ' px</span>',
      html:
        '<div class="market-swatch market-swatch-shape" style="' + (big ? "min-height:170px" : "") + '">' +
          '<div class="market-wireframe" style="width:' + pw + 'px;height:' + ph + 'px;border-radius:' + Math.round(r * scale) + 'px;border-color:' + escapeHtml(accent) + '">' + blocks + '</div>' +
        '</div>'
    };
  }

  function openPreview(entry) {
    if (!previewDialog) return;
    activeModalEntry = entry;
    const title = document.getElementById("market-preview-title");
    const sub = document.getElementById("market-preview-sub");
    const body = document.getElementById("market-preview-body");
    const remix = document.getElementById("market-remix-link");
    if (title) title.textContent = entry.name;
    if (sub) sub.textContent = (entry.kind === "theme" ? "Theme" : "Widget shape") + " by @" + entry.author + " · Schema v" + ((entry.theme || entry.shape || {}).schema_version || 2);
    if (remix) remix.setAttribute("href", "index.html?load=" + encodeURIComponent(entry.id) + "&kind=" + encodeURIComponent(entry.kind) + "#builder");
    if (body) {
      if (entry.kind === "theme") {
        const t = entry.theme || {};
        body.innerHTML =
          themePreviewHtml(entry).html +
          '<div class="contrast-list" style="margin-top:.75rem">' +
            '<div class="contrast-item"><span>text / background</span><span>' + contrastRatio(t.text, t.background).toFixed(2) + ':1</span></div>' +
            '<div class="contrast-item"><span>text / card</span><span>' + contrastRatio(t.text, t.card_bg).toFixed(2) + ':1</span></div>' +
            '<div class="contrast-item"><span>muted / card</span><span>' + contrastRatio(t.text_muted, t.card_bg).toFixed(2) + ':1</span></div>' +
            '<div class="contrast-item"><span>active fg / bg</span><span>' + contrastRatio(t.active_fg, t.active_bg).toFixed(2) + ':1</span></div>' +
          '</div>' +
          '<pre class="json-out" style="margin-top:.75rem;max-height:200px">' + escapeHtml(JSON.stringify(t, null, 2)) + '</pre>';
      } else {
        const s = entry.shape || {};
        const els = Array.isArray(s.elements) ? s.elements : [];
        const rows = els.length
          ? '<table class="market-el-table"><thead><tr><th>ID</th><th>Kind</th><th>Pos</th><th>Size</th></tr></thead><tbody>' +
            els.map(function (el) {
              return '<tr><td><code>' + escapeHtml(el.id || "-") + '</code></td><td><code>' + escapeHtml(el.kind) + '</code></td><td>' + Math.round(el.x || 0) + ', ' + Math.round(el.y || 0) + '</td><td>' + Math.round(el.width || 0) + '&times;' + Math.round(el.height || 0) + '</td></tr>';
            }).join("") + '</tbody></table>'
          : '<p style="font-size:.82rem;color:var(--text-muted);margin:.5rem 0">Flex slots: <code>' + escapeHtml((s.slots || []).join(", ")) + '</code></p>';
        body.innerHTML = shapePreviewHtml(entry, true).html + rows;
      }
    }
    previewDialog.showModal();
  }

  const modalCopy = document.getElementById("market-modal-copy");
  if (modalCopy) modalCopy.addEventListener("click", function () {
    if (!activeModalEntry) return;
    const payload = activeModalEntry.kind === "theme" ? activeModalEntry.theme : activeModalEntry.shape;
    copyText(JSON.stringify(payload, null, 2), "Copied " + activeModalEntry.id + ".json to clipboard.");
  });
  const modalDl = document.getElementById("market-modal-dl");
  if (modalDl) modalDl.addEventListener("click", function () {
    if (!activeModalEntry) return;
    const payload = activeModalEntry.kind === "theme" ? activeModalEntry.theme : activeModalEntry.shape;
    downloadJson(activeModalEntry.id + ".json", payload);
    announce("Downloaded " + activeModalEntry.id + ".json.");
  });

  function render() {
    if (!grid) return;
    const q = (searchEl ? searchEl.value : "").trim().toLowerCase();
    const sortBy = sortEl ? sortEl.value : "featured";
    const filtered = allEntries.filter(function (entry) {
      if (activeKind === "fav" && !favs.has(entry.id)) return false;
      if (activeKind !== "all" && activeKind !== "fav" && entry.kind !== activeKind) return false;
      if (activeTone !== "all") {
        if (entry.kind !== "theme" || !entry.theme) return false;
        const isDark = Boolean(entry.theme.is_dark);
        if (activeTone === "dark" && !isDark) return false;
        if (activeTone === "light" && isDark) return false;
      }
      if (!q) return true;
      const hay = [entry.id, entry.name, entry.author, entry.description, (entry.tags || []).join(" ")].join(" ").toLowerCase();
      return hay.indexOf(q) !== -1;
    });

    const sorted = filtered.slice().sort(function (a, b) {
      if (sortBy === "name") return a.name.localeCompare(b.name);
      if (sortBy === "contrast") return themeContrast(b) - themeContrast(a);
      if (sortBy === "schema") {
        const av = (a.theme || a.shape || {}).schema_version || 1;
        const bv = (b.theme || b.shape || {}).schema_version || 1;
        return bv - av || a.name.localeCompare(b.name);
      }
      return Number(Boolean(b.featured)) - Number(Boolean(a.featured)) || a.name.localeCompare(b.name);
    });

    grid.innerHTML = "";
    if (emptyEl) emptyEl.hidden = sorted.length > 0;
    announce("Showing " + sorted.length + " of " + allEntries.length + " entries" + (favs.size ? " (" + favs.size + " saved)." : "."));

    sorted.forEach(function (entry) {
      const card = document.createElement("article");
      card.className = "market-card market-card-container";
      const preview = entry.kind === "theme" ? themePreviewHtml(entry) : shapePreviewHtml(entry, false);
      const authorUrl = safeUrl(entry.author_url);
      const authorHtml = authorUrl
        ? '<a href="' + escapeHtml(authorUrl) + '" target="_blank" rel="noopener noreferrer">@' + escapeHtml(entry.author) + '</a>'
        : '@' + escapeHtml(entry.author);
      const tags = (entry.tags || []).slice(0, 2).map(function (tag) {
        return '<span class="doc-pill" style="font-size:.68rem">' + escapeHtml(tag) + '</span>';
      }).join("");
      const kindLabel = entry.kind === "theme" ? "Theme" : "Shape";
      const payload = entry.kind === "theme" ? entry.theme : entry.shape;
      const isFav = favs.has(entry.id);

      card.innerHTML =
        preview.html +
        '<div class="market-card-head">' +
          '<h2>' + escapeHtml(entry.name) + '</h2>' +
          preview.badge +
        '</div>' +
        '<p class="market-card-desc">' + escapeHtml(entry.description || "") + '</p>' +
        '<div class="market-card-meta">' +
          '<span class="doc-pill" style="font-size:.68rem">' + kindLabel + '</span>' +
          tags +
        '</div>' +
        '<div class="market-card-foot">' +
          '<span style="font-size:.76rem;color:var(--text-muted)">by ' + authorHtml + '</span>' +
          '<div class="market-card-actions">' +
            '<button type="button" class="fav-btn" data-act="fav" aria-pressed="' + (isFav ? "true" : "false") + '" aria-label="Save ' + escapeHtml(entry.name) + ' to favorites">' + (isFav ? "Saved" : "Save") + '</button>' +
            '<button type="button" class="btn btn-sm market-card-btn" data-act="preview">Preview</button>' +
            '<button type="button" class="btn btn-primary btn-sm market-card-btn" data-act="dl">JSON</button>' +
          '</div>' +
        '</div>';

      const favBtn = card.querySelector('[data-act="fav"]');
      if (favBtn) favBtn.addEventListener("click", function () {
        if (favs.has(entry.id)) favs.delete(entry.id); else favs.add(entry.id);
        saveFavs(favs);
        render();
      });
      const pvBtn = card.querySelector('[data-act="preview"]');
      if (pvBtn) pvBtn.addEventListener("click", function () { openPreview(entry); });
      const dlBtn = card.querySelector('[data-act="dl"]');
      if (dlBtn && payload) dlBtn.addEventListener("click", function () {
        downloadJson(entry.id + ".json", payload);
        announce("Downloaded " + entry.id + ".json.");
      });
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
  if (sortEl) sortEl.addEventListener("change", render);

  const signal = typeof AbortSignal !== "undefined" && AbortSignal.timeout ? AbortSignal.timeout(8000) : undefined;
  fetch("catalog.json", { cache: "no-store", signal: signal })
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
