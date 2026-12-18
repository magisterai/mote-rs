// The behaviour of the documentation site: the colour theme, the navigation on
// narrow screens, copying code and pages, the page menu, the active entry of the
// contents, and search. Every page works without it.
(() => {
  const root = document.documentElement.dataset.root || "";

  function toast(message) {
    const element = document.createElement("div");
    element.className = "copied-toast";
    element.textContent = message;
    document.body.append(element);
    setTimeout(() => element.remove(), 1600);
  }

  // A page opened from the file system has no clipboard API, so the text is
  // copied through a selection instead.
  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.append(area);
      area.select();
      document.execCommand("copy");
      area.remove();
    }
  }

  document.querySelector(".theme-toggle")?.addEventListener("click", () => {
    const theme = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem("mote-theme", theme); } catch {}
  });

  const menuToggle = document.querySelector(".menu-toggle");
  menuToggle?.addEventListener("click", () => {
    const open = document.body.classList.toggle("navigation-open");
    menuToggle.setAttribute("aria-expanded", String(open));
  });

  for (const button of document.querySelectorAll(".copy-code")) {
    button.addEventListener("click", async () => {
      const code = button.closest(".code-block").querySelector("code").innerText;
      await copy(code);
      const label = button.querySelector("span");
      label.textContent = "Copied";
      setTimeout(() => { label.textContent = "Copy"; }, 1400);
    });
  }

  const markdown = () =>
    document.getElementById("page-markdown").textContent.replace(/<\\\/script/g, "</script");

  const pageMenu = document.querySelector(".copy-page-menu");
  const pageMenuButton = document.querySelector(".copy-page-menu-button");
  const setPageMenu = (open) => {
    if (!pageMenu) return;
    pageMenu.hidden = !open;
    pageMenuButton.setAttribute("aria-expanded", String(open));
  };
  pageMenuButton?.addEventListener("click", (event) => {
    event.stopPropagation();
    setPageMenu(pageMenu.hidden);
  });
  document.addEventListener("click", (event) => {
    if (pageMenu && !pageMenu.contains(event.target)) setPageMenu(false);
  });
  for (const button of document.querySelectorAll('.copy-page-button, .copy-page-menu [data-action="copy"]')) {
    button.addEventListener("click", async () => {
      await copy(markdown());
      setPageMenu(false);
      toast("The page was copied as Markdown");
    });
  }

  // The contents entry of the last heading above the top of the view is active.
  const tocLinks = [...document.querySelectorAll(".toc a")];
  const headings = tocLinks
    .map((link) => document.getElementById(decodeURIComponent(link.hash.slice(1))))
    .filter(Boolean);
  function updateContents() {
    const offset = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) || 120;
    let active = 0;
    headings.forEach((heading, index) => {
      if (heading.getBoundingClientRect().top - offset <= 8) active = index;
    });
    tocLinks.forEach((link, index) => link.classList.toggle("active", index === active));
  }
  if (headings.length) {
    addEventListener("scroll", updateContents, { passive: true });
    updateContents();
  }

  // The active entry is brought into the sidebar's own view, never the window's.
  const sidebar = document.querySelector(".sidebar");
  const activeEntry = sidebar?.querySelector("a.active");
  if (activeEntry) {
    const offset = activeEntry.offsetTop - sidebar.clientHeight / 2;
    if (offset > 0) sidebar.scrollTop = offset;
  }

  // Search over the index that the generator writes beside this script.
  const dialog = document.querySelector(".search-dialog");
  const input = dialog?.querySelector("input");
  const results = dialog?.querySelector(".search-results");
  let selected = 0;

  // The index is loaded when search is first opened, since most visits never
  // search and the index outweighs a page.
  function loadIndex() {
    if (window.MOTE_SEARCH || document.querySelector("script[data-search-index]")) return;
    const script = document.createElement("script");
    script.src = `${root}assets/search-index.js`;
    script.dataset.searchIndex = "";
    script.onload = () => render();
    document.head.append(script);
  }

  function openSearch() {
    if (!dialog) return;
    loadIndex();
    dialog.hidden = false;
    input.value = "";
    render();
    input.focus();
  }

  function closeSearch() {
    if (dialog) dialog.hidden = true;
  }

  function escape(text) {
    return text.replace(/[&<>"]/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[character]);
  }

  function excerpt(text, terms) {
    const lower = text.toLowerCase();
    const position = Math.max(0, Math.min(...terms.map((term) => {
      const found = lower.indexOf(term);
      return found < 0 ? Infinity : found;
    })) - 40);
    let slice = (position > 0 ? "…" : "") + text.slice(position, position + 180);
    slice = escape(slice);
    for (const term of terms) {
      slice = slice.replace(new RegExp(`(${term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")})`, "gi"), "<mark>$1</mark>");
    }
    return slice;
  }

  function search(query) {
    const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!terms.length) return [];
    const scored = [];
    for (const entry of window.MOTE_SEARCH || []) {
      const title = `${entry.page} ${entry.heading || ""}`.toLowerCase();
      const text = entry.text.toLowerCase();
      let score = 0;
      let matched = true;
      for (const term of terms) {
        if (title.includes(term)) score += entry.heading ? 6 : 10;
        else if (text.includes(term)) score += 1;
        else { matched = false; break; }
      }
      if (matched) scored.push({ entry, score: score + (entry.heading ? 0 : 1) });
    }
    return scored.sort((left, right) => right.score - left.score).slice(0, 30);
  }

  function render() {
    const query = input.value.trim();
    const found = search(query);
    const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
    selected = 0;
    if (!query) {
      results.innerHTML = "";
      return;
    }
    if (!found.length) {
      results.innerHTML = `<li class="search-empty">No page mentions “${escape(query)}”.</li>`;
      return;
    }
    results.innerHTML = found.map(({ entry }, index) => `
      <li role="option" aria-selected="${index === 0}">
        <a href="${root}${entry.url}">
          <span class="search-result-path">${escape(entry.group)}${entry.heading ? ` › ${escape(entry.page)}` : ""}</span>
          <span class="search-result-title">${escape(entry.heading || entry.page)}</span>
          <span class="search-result-text">${excerpt(entry.text, terms)}</span>
        </a>
      </li>`).join("");
  }

  function select(index) {
    const options = [...results.querySelectorAll("[role=option]")];
    if (!options.length) return;
    selected = (index + options.length) % options.length;
    options.forEach((option, position) => option.setAttribute("aria-selected", String(position === selected)));
    options[selected].scrollIntoView({ block: "nearest" });
  }

  document.querySelector(".search-trigger")?.addEventListener("click", openSearch);
  input?.addEventListener("input", render);
  dialog?.addEventListener("click", (event) => {
    if (event.target === dialog) closeSearch();
  });
  results?.addEventListener("click", (event) => {
    if (event.target.closest("a")) closeSearch();
  });
  document.addEventListener("keydown", (event) => {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      dialog.hidden ? openSearch() : closeSearch();
    } else if (event.key === "/" && dialog?.hidden && !/input|textarea/i.test(document.activeElement.tagName)) {
      event.preventDefault();
      openSearch();
    } else if (!dialog?.hidden) {
      if (event.key === "Escape") closeSearch();
      else if (event.key === "ArrowDown") { event.preventDefault(); select(selected + 1); }
      else if (event.key === "ArrowUp") { event.preventDefault(); select(selected - 1); }
      else if (event.key === "Enter") {
        const link = results.querySelectorAll("[role=option] a")[selected];
        if (link) { closeSearch(); location.href = link.href; }
      }
    } else if (event.key === "Escape") {
      setPageMenu(false);
      document.body.classList.remove("navigation-open");
    }
  });
})();
