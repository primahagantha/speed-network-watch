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

  // Live documentation search filter across sections & TOC links
  const searchInput = document.getElementById("docs-search");
  const blocks = Array.from(document.querySelectorAll(".doc-block"));
  const tocLinks = Array.from(document.querySelectorAll(".docs-toc a"));
  const emptyNote = document.getElementById("docs-empty");

  if (searchInput) {
    searchInput.addEventListener("input", function () {
      const q = searchInput.value.trim().toLowerCase();
      let visible = 0;
      blocks.forEach(function (block) {
        const hit = !q || block.textContent.toLowerCase().indexOf(q) !== -1;
        block.hidden = !hit;
        if (hit) visible++;
        const id = block.id;
        tocLinks.forEach(function (a) {
          if (a.getAttribute("href") === "#" + id) a.hidden = !hit;
        });
      });
      if (emptyNote) emptyNote.hidden = visible > 0;
    });
  }

  // Scrollspy active TOC marker using IntersectionObserver
  if ("IntersectionObserver" in window && blocks.length && tocLinks.length) {
    const byId = new Map();
    tocLinks.forEach(function (a) {
      const href = a.getAttribute("href") || "";
      if (href.startsWith("#")) byId.set(href.slice(1), a);
    });
    const observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (!entry.isIntersecting) return;
        tocLinks.forEach(function (a) { a.removeAttribute("aria-current"); });
        const link = byId.get(entry.target.id);
        if (link) link.setAttribute("aria-current", "location");
      });
    }, { rootMargin: "-15% 0px -70% 0px", threshold: 0 });
    blocks.forEach(function (b) { observer.observe(b); });
  }

  // Add accessible copy buttons to every code block
  document.querySelectorAll(".doc-code").forEach(function (pre) {
    const parent = pre.parentNode;
    if (!parent || parent.classList.contains("doc-code-wrap")) return;
    const wrap = document.createElement("div");
    wrap.className = "doc-code-wrap";
    parent.insertBefore(wrap, pre);
    wrap.appendChild(pre);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "doc-copy-btn";
    btn.setAttribute("aria-label", "Copy code snippet");
    btn.textContent = "Copy";
    btn.addEventListener("click", function () {
      const txt = pre.textContent || "";
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(txt).then(function () {
          btn.textContent = "Copied";
          window.setTimeout(function () { btn.textContent = "Copy"; }, 1600);
        });
      }
    });
    wrap.appendChild(btn);
  });
})();
