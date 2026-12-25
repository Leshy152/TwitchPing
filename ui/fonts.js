// One searchable list for both the chat and the voting overlay.
let fontNames = [];
function setFonts(names) {
  fontNames = names;
  if (!$("fontMenu").hidden) filterFonts();
}
const fontMenu = $("fontMenu"),
  search = $("fontSearch"),
  list = $("fontList");
let fontTarget = null,
  matches = [],
  highlighted = -1;
function closeFonts(restore = false) {
  if (fontMenu.hidden) return;
  fontMenu.hidden = true;
  fontTarget.setAttribute("aria-expanded", "false");
  if (restore) fontTarget.focus({ preventScroll: true });
  fontTarget = null;
}
function openFonts(el) {
  if (fontTarget === el) return closeFonts(true);
  closeFonts();
  fontTarget = el;
  el.setAttribute("aria-expanded", "true");
  search.value = "";
  fontMenu.hidden = false;
  positionFonts();
  filterFonts();
  search.focus({ preventScroll: true });
}
function positionFonts() {
  if (!fontTarget) return;
  const rect = fontTarget.getBoundingClientRect();
  const above =
    innerHeight - rect.bottom < 340 && rect.top > innerHeight - rect.bottom;
  const space = above ? rect.top : innerHeight - rect.bottom;
  Object.assign(fontMenu.style, {
    width: Math.min(innerWidth - 24, Math.max(332, rect.width)) + "px",
    maxHeight: Math.min(390, space - 16) + "px",
    top: above ? "auto" : rect.bottom + 5 + "px",
    bottom: above ? innerHeight - rect.top + 5 + "px" : "auto",
  });
  fontMenu.style.left =
    Math.max(
      12,
      Math.min(
        rect.right - fontMenu.offsetWidth,
        innerWidth - fontMenu.offsetWidth - 12,
      ),
    ) + "px";
}
function highlightFont(i) {
  list.children[highlighted]?.classList.remove("highlight");
  highlighted = Math.min(matches.length - 1, Math.max(0, i));
  const active = list.children[highlighted];
  if (!active) {
    search.removeAttribute("aria-activedescendant");
    return;
  }
  active.classList.add("highlight");
  search.setAttribute("aria-activedescendant", active.id);
  if (
    active.offsetTop < list.scrollTop ||
    active.offsetTop + active.offsetHeight > list.scrollTop + list.clientHeight
  )
    list.scrollTop = Math.max(
      0,
      active.offsetTop - (list.clientHeight - active.offsetHeight) / 2,
    );
}
function filterFonts() {
  const q = search.value.trim().toLowerCase(),
    selected = get(fontTarget.dataset.key);
  matches = q
    ? fontNames.filter((x) => x.toLowerCase().includes(q))
    : fontNames;
  const count = matches.length;
  if (!matches.length && q) matches = [search.value.trim()];
  const frag = document.createDocumentFragment();
  matches.forEach((name, i) => {
    const opt = document.createElement("div");
    opt.id = "font-" + i;
    opt.setAttribute("role", "option");
    opt.setAttribute("aria-selected", String(name === selected));
    opt.textContent = name;
    opt.title = name;
    opt.dataset.index = i;
    frag.append(opt);
  });
  list.replaceChildren(frag);
  $("fontCount").textContent = q
    ? count
      ? "Найдено: " + count
      : "Ввести вручную"
    : "Все шрифты · " + fontNames.length;
  highlighted = -1;
  list.scrollTop = 0;
  highlightFont(matches.indexOf(q ? search.value.trim() : selected));
}
function selectFont(i) {
  if (!matches[i] || !fontTarget) return;
  put(fontTarget.dataset.key, matches[i]);
  paint(fontTarget);
  closeFonts(true);
  changed();
}
list.addEventListener("pointerdown", (e) => {
  if (e.target.dataset.index !== undefined && e.pointerType === "mouse")
    e.preventDefault();
});
list.onclick = (e) => {
  if (e.target.dataset.index !== undefined)
    selectFont(Number(e.target.dataset.index));
};
search.oninput = filterFonts;
search.onkeydown = (e) => {
  const jump = { ArrowDown: 1, ArrowUp: -1, PageDown: 7, PageUp: -7 }[e.key];
  if (jump) {
    e.preventDefault();
    highlightFont(highlighted + jump);
  }
  if (e.key === "Enter") {
    e.preventDefault();
    selectFont(highlighted);
  }
};
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") closeFonts(true);
});
document.addEventListener("pointerdown", (e) => {
  if (!fontMenu.contains(e.target) && !fontTarget?.contains(e.target))
    closeFonts();
});
document.addEventListener("focusin", (e) => {
  if (!fontMenu.contains(e.target) && !fontTarget?.contains(e.target))
    closeFonts();
});
document.querySelector("main").addEventListener("scroll", () => closeFonts());
window.addEventListener("resize", positionFonts);
$("reloadFonts").onclick = () => {
  act("refresh");
  search.focus({ preventScroll: true });
};
