function pick(key) {
  const dlg = $("picker"),
    original = get(key);
  dlg.innerHTML =
    '<div class="row between"><h3>Цвет · sRGB</h3><button id="eye">Пипетка</button></div><div id="plane"><i></i></div><div class="row"><select id="mode"><option>HSV</option><option>RGB</option></select><input id="hex" maxlength="7"><button id="original" title="Вернуть исходный цвет" style="height:34px;width:96px"></button></div>' +
    [0, 1, 2]
      .map(
        (i) =>
          '<div class="field"><b></b><input type="range" min="0" max="1" step="0.001"><input type="number" min="0" max="1" step="0.001"></div>',
      )
      .join("") +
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
    sync();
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
    $$("#picker .field").forEach((row, i) => {
      const mode = $("mode").value,
        vec = mode === "HSV" ? hsv : rgb;
      row.firstChild.textContent = mode[i];
      for (const el of row.querySelectorAll("input")) {
        if (el !== document.activeElement) el.value = vec[i].toFixed(3);
        el.oninput = () => {
          if (el.value === "" || !el.validity.valid) return;
          vec[i] = +el.value;
          mode === "HSV" ? draw() : fromRgb();
        };
      }
    });
  }
  $("original").style.background = original;
  $("original").onclick = () => fromHex(original);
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
    fromHex(original);
    dlg.close();
  };
  dlg.oncancel = () => fromHex(original);
  $("accept").onclick = () => dlg.close();
  fromHex(original);
  dlg.showModal();
}
function smokeTest() {
  try {
    const result = { width: innerWidth, height: innerHeight, obs };
    result.update = $("update").innerText.trim();
    result.version = $("version").innerText;
    result.bound = typeof $("update").onclick === "function";
    checking(true);
    result.checking = $("update").disabled;
    checking(false);
    $("settings").click();
    result.trayDefault = $("closeToTray").checked;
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
    $("cancel").click();
    act("test");
    $("demo").click();
    setTimeout(() => {
      result.count = $("stack").children.length;
      result.demo = lastPoll?.total;
      result.frame =
        $("voteFrame").contentDocument.querySelectorAll(".option").length;
      result.fields = $$("[data-key]").length;
      post({ cmd: "done", result });
    }, 2500);
  } catch (e) {
    post({ cmd: "done", error: String(e) });
  }
}
if (window.smoke)
  window.onerror = (message, url, line) => post({ cmd: "done", message, line });
post({ cmd: "ready" });
