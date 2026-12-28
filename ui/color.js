function opacityKey(key) {
  if (key === "overlay.background") return "overlay.opacity";
  if (key.startsWith("overlay.") && key.endsWith("_color"))
    return key.replace(/_color$/, "_opacity");
}
function paletteKeys() {
  return Object.keys(defaults.overlay).filter((k) =>
    ["background", "opacity", "gradient", "gradient_turn"].includes(k) ||
    k.endsWith("_color") || k.endsWith("_opacity"));
}
function listPalettes(selected = -1) {
  const menu = $("palettes");
  menu.replaceChildren(new Option("Мои палитры", "-1"),
    ...cfg.palettes.map((p, i) => new Option(p.name, i)));
  menu.value = String(selected);
  $("removePalette").disabled = selected < 0;
}
function applyPalette() {
  const palette = cfg.palettes[+$("palettes").value];
  $("removePalette").disabled = !palette;
  if (!palette) return;
  for (const key of paletteKeys()) {
    if (typeof palette[key] === typeof defaults.overlay[key])
      cfg.overlay[key] = palette[key];
  }
  sync();
  changed();
}
function editPalette(remove = false) {
  const dlg = $("paletteDialog"),
    name = $("paletteName"),
    index = +$("palettes").value,
    confirm = $("confirmPalette");
  if (remove && index < 0) return;
  name.value = cfg.palettes[index]?.name || "";
  name.readOnly = remove;
  $("paletteTitle").textContent = remove ? "Удалить палитру?" : "Сохранить палитру";
  const find = () => cfg.palettes.findIndex(
    (p) => p.name.toLowerCase() === name.value.trim().toLowerCase());
  name.oninput = () => {
    confirm.disabled = !name.value.trim();
    confirm.textContent = remove ? "Удалить" : find() < 0 ? "Сохранить" : "Заменить";
  };
  name.oninput();
  dlg.querySelector("form").onsubmit = (e) => {
    e.preventDefault();
    if (confirm.disabled) return;
    if (remove) {
      cfg.palettes.splice(index, 1);
      listPalettes();
    } else {
      const palette = { name: name.value.trim() };
      for (const key of paletteKeys()) palette[key] = cfg.overlay[key];
      const target = find();
      const i = target < 0 ? cfg.palettes.length : target;
      cfg.palettes[i] = palette;
      listPalettes(i);
    }
    dlg.close();
    act("save");
  };
  dlg.showModal();
  if (!remove) name.select();
}
function pick(key) {
  const dlg = $("picker"),
    original = get(key),
    alpha = opacityKey(key),
    initialAlpha = alpha && get(alpha);
  dlg.innerHTML =
    '<div class="row between"><h3>Цвет · sRGB</h3><button id="eye">Пипетка</button></div><div id="plane"><i></i></div><div class="row"><select id="mode"><option>HSV</option><option>RGB</option></select><input id="hex" maxlength="7"><button id="original" title="Вернуть исходный цвет" style="height:34px;width:96px"></button></div>' +
    [0, 1, 2]
      .map(
        (i) =>
          '<div class="field component"><b></b><input type="range" min="0" max="100" step="0.1"><input type="number" min="0" max="100" step="0.1">%</div>',
      )
      .join("") +
    (alpha ? '<div class="field" id="alpha"><label for="alphaValue">Непрозрачность</label><input type="range" aria-label="Непрозрачность" min="0" max="100"><input type="number" id="alphaValue" min="0" max="100">%</div>' : "") +
    '<p id="linear"></p><div class="row between"><button id="cancel">Отмена</button><button class="primary" id="accept">Применить</button></div>';
  let hsv = [0, 0, 0],
    rgb = [];
  function fromHex(hex) {
    if (!/^#?[0-9a-f]{6}$/i.test(hex)) return;
    rgb = hex
      .slice(-6)
      .match(/../g)
      .map((x) => parseInt(x, 16) / 255);
    fromRgb();
  }
  function fromRgb() {
    const [r, g, b] = rgb,
      v = Math.max(...rgb),
      d = v - Math.min(...rgb);
    hsv = [
      d
        ? ((v === r
            ? (g - b) / d
            : v === g
              ? (b - r) / d + 2
              : (r - g) / d + 4) /
            6 +
            1) %
          1
        : hsv[0],
      v ? d / v : 0,
      v,
    ];
    draw();
  }
  function convert([h, s, v]) {
    return [5, 3, 1].map((n) => {
      const k = (n + h * 6) % 6;
      return v * (1 - s * Math.max(0, Math.min(k, 4 - k, 1)));
    });
  }
  function draw() {
    rgb = convert(hsv);
    const hex =
      "#" +
      rgb
        .map((n) =>
          Math.round(n * 255)
            .toString(16)
            .padStart(2, "0"),
        )
        .join("");
    put(key, hex);
    document.querySelectorAll('[data-key="' + key + '"]').forEach(paint);
    if (alpha) {
      document.querySelectorAll('[data-key="' + alpha + '"]').forEach(paint);
      for (const el of $$("#alpha input"))
        if (el !== document.activeElement) el.value = get(alpha);
    }
    changed();
    if (document.activeElement !== $("hex")) $("hex").value = hex;
    $("hex").style.borderColor = hex;
    $("plane").style.background =
      "linear-gradient(transparent,#000),linear-gradient(90deg,#fff,transparent),hsl(" +
      360 * hsv[0] +
      " 100% 50%)";
    Object.assign($("plane").firstChild.style, {
      left: hsv[1] * 100 + "%",
      top: (1 - hsv[2]) * 100 + "%",
    });
    $("linear").textContent =
      "Linear RGB · " +
      rgb
        .map((c) =>
          (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4).toFixed(4),
        )
        .join("   ");
    $$("#picker .component").forEach((row, i) => {
      const mode = $("mode").value,
        vec = mode === "HSV" ? hsv : rgb;
      row.firstChild.textContent = mode[i];
      for (const el of row.querySelectorAll("input")) {
        if (el !== document.activeElement) el.value = (100 * vec[i]).toFixed(1);
        el.oninput = () => {
          if (el.value === "" || !el.validity.valid) return;
          vec[i] = +el.value / 100;
          mode === "HSV" ? draw() : fromRgb();
        };
      }
    });
  }
  function restore() {
    if (alpha) put(alpha, initialAlpha);
    fromHex(original);
  }
  for (const el of $$("#alpha input")) {
    el.oninput = () => {
      if (el.value === "" || !el.validity.valid) return;
      put(alpha, +el.value);
      draw();
    };
    el.onchange = () => el.value = get(alpha);
  }
  $("original").style.background = original;
  $("original").onclick = restore;
  $("mode").onchange = draw;
  $("hex").oninput = (e) => fromHex(e.target.value);
  const plane = $("plane");
  plane.onpointerdown = (e) => {
    plane.setPointerCapture(e.pointerId);
    plane.onpointermove(e);
  };
  plane.onpointermove = (e) => {
    if (!plane.hasPointerCapture(e.pointerId)) return;
    const r = plane.getBoundingClientRect(),
      limit = (n) => Math.max(0, Math.min(1, n));
    hsv[1] = limit((e.clientX - r.left) / r.width);
    hsv[2] = 1 - limit((e.clientY - r.top) / r.height);
    draw();
  };
  $("eye").onclick = async () => {
    try {
      fromHex((await new EyeDropper().open()).sRGBHex);
    } catch (e) {
      if (e.name !== "AbortError") {
        $("linear").textContent = "Щёлкните по экрану · Esc для отмены";
        act("eyedrop");
      }
    }
  };
  window.picked = fromHex;
  $("cancel").onclick = () => {
    restore();
    dlg.close();
  };
  dlg.oncancel = restore;
  $("accept").onclick = () => dlg.close();
  fromHex(original);
  dlg.showModal();
}
function smokeTest() {
  try {
    const result = { width: innerWidth, height: innerHeight, obs };
    const viewport = document.createElement("div");
    const layer = document.createElement("div");
    Object.assign(viewport.style, {
      position: "absolute", width: "220px", height: "180px", visibility: "hidden",
    });
    viewport.append(layer);
    document.body.append(viewport);
    const output = { ...cfg.overlay, position: "Справа снизу", animation: false };
    result.longChatWrap = [
      "Длинное сообщение от зрителя ".repeat(12),
      "https://example.com/" + "abc".repeat(120),
    ].every((text) => {
      renderChat(layer, output, [{ id: 1, user: "Viewer", text }]);
      const card = layer.firstElementChild;
      const range = document.createRange();
      range.selectNodeContents(card.lastElementChild);
      const lines = [...range.getClientRects()];
      const bounds = card.getBoundingClientRect();
      return lines.length > 1 &&
        lines.every((line) => line.left >= bounds.left && line.right <= bounds.right) &&
        bounds.height > viewport.clientHeight &&
        Math.abs(bounds.top - viewport.getBoundingClientRect().top - output.margin) < 1;
    });
    viewport.remove();
    result.update = $("update").innerText.trim();
    result.version = $("version").innerText;
    result.bound = typeof $("update").onclick === "function";
    checking(true);
    result.checking = $("update").disabled;
    checking(false);
    $("settings").click();
    result.trayDefault = $("closeToTray").checked;
    result.obsToggle = !$("obsStart").disabled && !$("obsStart").checked;
    result.settingsOpen = $("preferences").open;
    $("preferences").close();
    result.fonts = fontNames.length;
    result.overflows = [];
    for (let i = 0; i < 4; i++) {
      tab(i);
      $$("main>section:not([hidden]) details").forEach((d) => (d.open = true));
      for (const button of $$("button")) {
        if (
          button.offsetWidth &&
          (button.scrollWidth > button.clientWidth + 1 ||
            button.getBoundingClientRect().right > innerWidth + 1)
        )
          result.overflows.push(button.textContent);
      }
      if (i === 0 || i === 2) {
        const fc = document.querySelector(
          "main>section:not([hidden]) .fontButton",
        );
        fc.scrollIntoView({ block: "center" });
        openFonts(fc);
        result["all" + i] = list.childElementCount;
        search.value = "sitka";
        filterFonts();
        result["sitka" + i] = matches.length;
        search.value = "Segoe UI";
        filterFonts();
        list.children[highlighted].click();
        result["selected" + i] = get(fc.dataset.key);
      }
      if (i === 2) {
        pollPreview();
        const frame = $("voteFrame"),
          doc = frame.contentDocument;
        result.pollHeight = frame.clientHeight;
        result.pollOverflow =
          doc.documentElement.scrollHeight - frame.clientHeight;
        result.pollBackground = frame.contentWindow.getComputedStyle(
          doc.documentElement,
        ).backgroundColor;
      }
      result["tab" + i] =
        document.querySelector("main").scrollWidth -
        document.querySelector("main").clientWidth;
    }
    tab(0);
    preset("Неон");
    pick("overlay.nick_color");
    $("alphaValue").value = 37;
    $("alphaValue").oninput();
    $("cancel").click();
    result.cancelAlpha = cfg.overlay.nick_opacity;
    pick("overlay.text_color");
    $("alphaValue").value = 65;
    $("alphaValue").oninput();
    $("accept").click();
    editPalette();
    $("paletteName").value = "Smoke";
    $("paletteName").oninput();
    $("confirmPalette").click();
    preset("OBS");
    applyPalette();
    result.palette = [cfg.overlay.text_opacity, cfg.overlay.gradient, cfg.overlay.stripe_color];
    Object.assign(cfg.overlay, {
      position: "Справа снизу", order: "Новые сверху", count: 3,
      duration: 10, speed: 200, animation: true, overflow: "Замена старых",
    });
    const seen = new Set(), animated = new Set();
    const observer = new MutationObserver(() => {
      for (const el of $("stack").children) {
        if (el.dataset.id === "sample") continue;
        seen.add(el.dataset.id);
        if (el.getAnimations().length) animated.add(el.dataset.id);
      }
    });
    observer.observe($("stack"), { childList: true });
    $("testChat").click();
    $("demo").click();
    setTimeout(() => {
      result.count = $("stack").children.length;
      result.arrivals = seen.size;
      result.animated = animated.size;
      result.order = [...$("stack").children].map((el) => el.dataset.id);
      const rect = $("stack").getBoundingClientRect(), bounds = $("scene").getBoundingClientRect();
      result.fits = rect.top >= bounds.top && rect.bottom <= bounds.bottom &&
        rect.left >= bounds.left && rect.right <= bounds.right;
      result.textColor = getComputedStyle($("stack")).color;
      observer.disconnect();
      result.demo = lastPoll?.total;
      result.frame =
        $("voteFrame").contentDocument.querySelectorAll(".option").length;
      result.fields = $$("[data-key]").length;
      post({ cmd: "done", result });
    }, 3200);
  } catch (e) {
    post({ cmd: "done", error: String(e) });
  }
}
if (window.smoke)
  window.onerror = (message, url, line) => post({ cmd: "done", message, line });
post({ cmd: "ready" });
