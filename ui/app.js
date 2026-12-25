const $ = (id) => document.getElementById(id),
  $$ = (q) => [...document.querySelectorAll(q)];
let cfg,
  defaults,
  obs,
  lastPoll,
  connected = false,
  statuses = {},
  messages = [],
  testing = false,
  timer,
  frameReady = false;
const post = (v) => window.ipc.postMessage(JSON.stringify(v));
const act = (cmd, extra = {}) => post({ cmd, cfg, ...extra });
function toast(text) {
  $("toast").textContent = text;
  $("toast").hidden = false;
  clearTimeout(timer);
  timer = setTimeout(() => ($("toast").hidden = true), 3400);
}
function txt(el, s) {
  el.textContent = s;
  return el;
}
function tab(i) {
  $$("main>section").forEach((s, j) => {
    s.hidden = j !== i;
    $$("nav button")[j].classList.toggle("active", i === j);
  });
  document.querySelector("main").scrollTop = 0;
  preview();
  pollPreview();
}
const group = (name, body, open = false) =>
  "<details " +
  (open ? "open" : "") +
  "><summary>" +
  name +
  "</summary>" +
  body +
  "</details>";
const btn = (label, code, cls = "", id = "") =>
  '<button id="' +
  id +
  '" class="' +
  cls +
  '" onclick="' +
  code +
  '">' +
  label +
  "</button>";
function fields(scope, entries) {
  return entries
    .map(([key, label, type, a, b, step = 1]) => {
      const path = scope ? scope + "." + key : key,
        attr = ' data-key="' + path + '" aria-label="' + label + '"';
      let html = "";
      if (type === "switch")
        return (
          '<label class="switch">' +
          label +
          '<input type="checkbox"' +
          attr +
          "></label>"
        );
      if (type === "num") {
        const limits = ' min="' + a + '" max="' + b + '" step="' + step + '"';
        html =
          (b > 3600 ? "" : '<input type="range"' + attr + limits + ">") +
          '<input type="number"' +
          attr +
          limits +
          ">";
      } else if (type === "color")
        html = '<button class="swatch"' + attr + "><i></i><b></b><small></small></button>";
      else if (Array.isArray(type))
        html =
          "<select" +
          attr +
          ">" +
          type.map((x) => "<option>" + x + "</option>").join("") +
          "</select>";
      else if (type === "monitor")
        html = '<select id="monitor"' + attr + "></select>";
      else if (type === "font")
        html =
          '<button class="fontButton" aria-haspopup="listbox" aria-controls="fontList" aria-expanded="false"' +
          attr +
          "><span></span></button>";
      else html = "<input" + attr + ' maxlength="' + (a || 500) + '">';
      return '<div class="field"><span>' + label + "</span>" + html + "</div>";
    })
    .join("");
}
const o = (...a) => fields("overlay", a),
  p = (...a) => fields("voting", a),
  a = (...x) => fields("", x);
const sw = (key, label) => [key, label, "switch"],
  num = (key, label, lo, hi, step = 1) => [key, label, "num", lo, hi, step],
  col = (key, label) => [key, label, "color"];
const font = ["font_family", "Шрифт", "font"],
  size = num("font_size", "Размер, px", 10, 72),
  opacity = num("opacity", "Фон, %", 0, 100),
  radius = num("radius", "Скругление", 0, 50),
  bg = col("background", "Фон"),
  fg = col("text_color", "Текст");
const behavior = [
  "enabled",
  "desktop_enabled",
  "desktop_monitor",
  "duration",
  "count",
  "order",
  "overflow",
  "queue_limit",
  "queue_age",
];
const presets = {
  OBS: {},
  Неон: {
    background: "#110d23",
    gradient: true,
    gradient_color: "#36205a",
    stripe: 4,
    border_color: "#65efdb",
    nick_color: "#65efdb",
    opacity: 94,
    radius: 8,
    shadow: 14,
  },
  Светлый: {
    background: "#fafaff",
    text_color: "#161721",
    nick_color: "#6043bf",
    opacity: 96,
    radius: 18,
    shadow: 12,
  },
  Эфир: {
    background: "#101216",
    opacity: 90,
    nick_color: "#ffbe81",
    border_color: "#ff8b53",
    inline: true,
    stripe: 4,
    padding: 10,
    radius: 4,
    nick_size: 22,
  },
};
function links(poll = false) {
  return (
    '<article><div class="row between"><h3>Источник OBS</h3>' +
    btn("Открыть", "act('open',{poll:" + poll + "})", "link urlButton") +
    '</div><div class="row urlRow"><input readonly value="http://127.0.0.1:18765/' +
    (poll ? "poll" : "overlay") +
    '">' +
    btn("Копировать", "copyUrl(this)", "urlButton") +
    "</div><p>" +
    (obs
      ? "Добавьте источник «Браузер» с размером холста OBS."
      : "Порт 18765 занят. Закройте другую копию и перезапустите Twitch Ping.") +
    "</p></article>"
  );
}
function copyUrl(b) {
  const el = b.previousElementSibling;
  el.select();
  toast(document.execCommand("copy") ? "Ссылка скопирована" : "Нажмите Ctrl+C");
}
function openSettings() {
  if (!$("preferences").open) $("preferences").showModal();
}
function obsStartChanged(on) {
  $("obsStart").checked = on;
  $("obsStart").disabled = false;
}
function trayChanged(value) {
  cfg.close_to_tray = value;
  paint($("closeToTray"));
}
function init(data) {
  cfg = data.cfg;
  defaults = data.defaults;
  obs = data.obs;
  const names = ["Оверлей", "Звук", "Голосование", "Каналы"],
    icons = [
      "M3 4H21V17H3ZM8 21H16M12 17V21",
      "M3 9H7L12 5V19L7 15H3ZM16 9Q19 12 16 15M19 6Q25 12 19 18",
      "M4 20V10H7V20ZM11 20V4H14V20ZM18 20V13H21V20Z",
      "M3 18V6H21V18ZM8 10L9 14L11 9L13 14L15 10",
    ];
  document.querySelector("nav").innerHTML = names
    .map((x, i) =>
      btn(
        '<svg width="18" height="18" viewBox="0 0 24 24"><path d="' +
          icons[i] +
          '" stroke="currentColor" fill="none" stroke-width="1.7" stroke-linejoin="round"/></svg>' +
          x,
        "tab(" + i + ")",
      ),
    )
    .join("");
  document.querySelector("main").innerHTML =
    "<section><div>" +
    group(
      "Вывод сообщений",
      o(sw("enabled", "В OBS"), sw("desktop_enabled", "На рабочем столе"), [
        "desktop_monitor",
        "Монитор",
        "monitor",
      ]) + btn("Обновить мониторы и шрифты", "act('refresh')", "link"),
      true,
    ) +
    group(
      "Стиль карточки",
      '<div class="palette">' +
        Object.entries(presets)
          .map(([name, x]) =>
            btn(
              '<i style="background:' +
                (x.nick_color || "#86b4ff") +
                '"></i>' +
                name,
              "preset('" + name + "')",
            ),
          )
          .join("") +
        "</div>" +
        o(
          num("width", "Ширина, px", 160, 1920),
          opacity,
          radius,
          num("padding", "Внутри, px", 0, 60),
          num("gap", "Промежуток", 0, 50),
          [
            "position",
            "Положение",
            [
              "Справа сверху",
              "Слева сверху",
              "По центру сверху",
              "Справа снизу",
              "Слева снизу",
              "По центру снизу",
            ],
          ],
          num("margin", "От края, px", 0, 500),
        ),
      true,
    ) +
    group(
      "Шрифт и ник",
      o(
        font,
        size,
        ["weight", "Насыщенность", [300, 400, 500, 600, 700, 800, 900]],
        num("line", "Интервал, %", 100, 200),
        ["align", "По горизонтали", ["Слева", "По центру", "Справа"]],
        sw("show_nick", "Показывать ник"),
        sw("inline", "Ник в строке сообщения"),
        num("nick_size", "Размер ника", 10, 72),
        ["nick_weight", "Толщина ника", [300, 400, 500, 600, 700, 800, 900]],
      ),
    ) +
    group(
      "Цвета и эффекты",
      '<div class="row paletteRow"><select id="palettes" aria-label="Мои палитры" onchange="applyPalette()"></select>' +
      btn("Сохранить…", "editPalette()") +
      btn("Удалить", "editPalette(true)", "link", "removePalette") +
      "</div>" +
      o(
        fg,
        col("nick_color", "Ник"),
        bg,
        sw("gradient", "Градиент"),
        col("gradient_color", "Второй цвет"),
        num("gradient_turn", "Поворот, %", 0, 100, 0.01),
        col("border_color", "Цвет рамки"),
        num("border", "Рамка, px", 0, 10),
        col("stripe_color", "Цвет полосы"),
        num("stripe", "Полоса слева", 0, 16),
        col("shadow_color", "Цвет тени"),
        num("shadow", "Тень, px", 0, 36),
        col("outline_color", "Цвет обводки"),
        num("outline", "Обводка букв", 0, 4, 0.5),
      ),
    ) +
    group(
      "Появление и очередь",
      o(
        sw("animation", "Анимация"),
        [
          "motion",
          "Появление",
          ["Сверху", "Снизу", "Сбоку", "Масштаб", "Затухание"],
        ],
        num("speed", "Время, мс", 50, 1500, 10),
        num("duration", "Показ, с", 0.5, 3600, 0.1),
        num("count", "На экране", 1, 20),
        ["order", "Порядок", ["Новые снизу", "Новые сверху"]],
        ["overflow", "Переполнение", ["Замена старых", "Очередь"]],
        num("queue_limit", "Очередь", 1, 500),
        num("queue_age", "Ожидание, с", 1, 3600),
      ),
    ) +
    '<div class="row between">' +
    btn("Сбросить оформление", "resetGroup('style')", "link") +
    btn("Сбросить вывод", "resetGroup('behavior')", "link") +
    "</div><p>Правый клик по подписи сбрасывает отдельный параметр.</p></div>" +
    '<aside><article><div class="row between"><h3>Предпросмотр</h3>' +
    btn("Сменить фон", "$('scene').classList.toggle('grid')", "link") +
    '</div><div id="scene"><div id="canvas"><div id="stack"></div></div></div>' +
    '<div class="row between"><small id="scale"></small>' +
    btn(
      "Повторить анимацию",
      "$('stack').replaceChildren();preview()",
      "link",
    ) +
    "</div>" +
    o(["sample_text", "Пример"]) +
    '<div class="actions">' +
    btn("Тест 5 сообщений", "act('test')", "", "testChat") +
    btn("Очистить", "act('clear')", "", "clearChat") +
    '</div><p id="queue"></p></article>' +
    links() +
    "</aside></section>" +
    '<section class="single"><article><h3>Уведомления</h3>' +
    a(
      sw("sound_enabled", "Звук сообщений"),
      ["mode", "Режим", ["После тишины", "Не чаще интервала"]],
      num("seconds", "Интервал, с", 1, 86400, 0.1),
      num("volume", "Громкость, %", 0, 100, 0.1),
    ) +
    '<p>Таймер работает отдельно для каждого канала. Для своего звука при первом воспроизведении загружается FFmpeg.</p><hr><div class="row"><input placeholder="Встроенный сигнал" data-key="sound">' +
    btn("Выбрать", "act('choose')") +
    btn("Сбросить", "fileChosen('')") +
    "</div>" +
    a(
      sw("trim_enabled", "Обрезать с начала до заданной длины"),
      num("trim_seconds", "Длина, с", 0.1, 86400, 0.1),
    ) +
    '<div class="row between">' +
    btn("Прослушать", "act('sound')", "primary") +
    btn("Сбросить звук", "resetGroup('audio')", "link") +
    "</div></article></section>" +
    '<section><div><article><h3>Голосование</h3><fieldset id="editor">' +
    p(["question", "Вопрос", "text", 200]) +
    '<p>Каждый вариант с новой строки. От 2 до 10 вариантов.</p><textarea rows="5" data-key="voting.options"></textarea>' +
    p(
      num("duration", "Таймер, с", 0, 86400),
      sw("allow_change", "Разрешить смену ответа"),
    ) +
    '<p>0 — без таймера. Для голоса напишите в чат вариант целиком, регистр не важен.</p></fieldset><div class="actions">' +
    btn("Запустить", "act('start')", "primary", "start") +
    btn("Демо", "act('demo')", "", "demo") +
    btn("Завершить", "act('stop')", "", "stop") +
    '</div><div class="actions">' +
    btn("Экспорт CSV", "act('export')") +
    btn("Очистить результаты", "$('confirmBox').showModal()") +
    "</div></article>" +
    group(
      "Показ результатов",
      p(
        sw("show_app", "В приложении"),
        sw("show_web", "В OBS"),
        sw("show_answers", "Лента ответов"),
        sw("hide_results", "Скрывать до окончания"),
      ),
      true,
    ) +
    group(
      "Вид голосования",
      p(
        font,
        size,
        num("width", "Ширина", 240, 1920),
        opacity,
        radius,
        num("gap", "Промежуток", 0, 40),
        fg,
        bg,
        col("accent_color", "Акцент"),
        col("track_color", "Шкала"),
      ),
    ) +
    btn("Сбросить голосование", "resetGroup('poll')", "link", "pollReset") +
    '</div><aside><article><h3 id="pollTitle">Предпросмотр</h3><iframe title="Предпросмотр голосования" id="voteFrame"></iframe></article>' +
    links(true) +
    "</aside></section>" +
    '<section class="single"><article><h3>Дополнительные каналы</h3><p>До 9 каналов помимо основного. Один зритель имеет один голос во всех чатах.</p><div class="row"><input id="newChannel" placeholder="Логин или ссылка Twitch">' +
    btn(
      "Добавить",
      "act('add',{name:$('newChannel').value})",
      "primary",
      "add",
    ) +
    '</div><div id="channels"></div><hr>' +
    a(sw("vote_all_channels", "Принимать голоса со всех включённых каналов")) +
    "</article></section>";
  $("voteFrame").onload = () => {
    const frame = $("voteFrame"),
      doc = frame.contentDocument;
    doc.documentElement.classList.add("embedded");
    new ResizeObserver(() => fitPoll()).observe(doc.body);
    frameReady = true;
    pollPreview();
  };
  $("voteFrame").srcdoc = data.poll;
  $("newChannel").onkeydown = (e) => {
    if (e.key === "Enter") $("add").click();
  };
  $("channel").dataset.key = "channel";
  $("connect").onclick = () => act("toggle");
  $("save").onclick = () => act("save");
  $("version").onclick = $("update").onclick = () => act("check");
  $$("button.urlButton").forEach((b) => (b.disabled = !obs));
  devices(data);
  listPalettes();
  bind();
  $("closeToTray").addEventListener("change", () => act("save"));
  sync();
  tab(0);
  channels();
  new ResizeObserver(() => {
    preview();
  }).observe($("scene"));
  document.fonts.addEventListener("loadingdone", preview);
  if (window.smoke) setTimeout(smokeTest, 600);
}
function devices(d) {
  setFonts(d.fonts);
  $("monitor").replaceChildren(
    new Option("Основной", ""),
    ...d.monitors.map(([id, n]) => new Option(n, id)),
  );
  $("monitor").value = cfg.overlay.desktop_monitor;
}
function get(key, obj = cfg) {
  return key.split(".").reduce((v, k) => v[k], obj);
}
function put(key, v) {
  const path = key.split("."),
    k = path.pop();
  (path.length ? cfg[path[0]] : cfg)[k] = v;
}
function paint(el) {
  const val = get(el.dataset.key);
  if (el.type === "checkbox") el.checked = val;
  else if (el.classList.contains("fontButton")) {
    el.firstChild.textContent = val;
    el.title = val;
  } else if (el.classList.contains("swatch")) {
    const opacity = opacityKey(el.dataset.key);
    el.firstChild.style.background = val;
    el.children[1].textContent = val.toUpperCase();
    el.lastChild.textContent = opacity ? get(opacity) + "%" : "";
  } else el.value = Array.isArray(val) ? val.join("\n") : val;
}
function sync() {
  $$("[data-key]").forEach(paint);
  preview();
  pollPreview();
}
function changed() {
  preview();
  pollPreview();
  act("update");
}
function bind() {
  for (const el of $$("[data-key]")) {
    const key = el.dataset.key;
    if (el.classList.contains("fontButton")) el.onclick = () => openFonts(el);
    else if (el.classList.contains("swatch")) el.onclick = () => pick(key);
    else
      el.oninput = () => {
        let value = el.type === "checkbox" ? el.checked : el.value;
        if (typeof get(key, defaults) === "number") {
          if (value === "") return;
          value = Number(value);
          if (
            el.min &&
            (value < +el.min ||
              value > +el.max ||
              (el.step === "1" && !Number.isInteger(value)))
          )
            return;
        }
        if (key.endsWith("font_family") && !value.trim()) return;
        put(key, key === "voting.options" ? value.split("\n") : value);
        if (key === "overlay.opacity") paint(document.querySelector('[data-key="overlay.background"]'));
        $$('[data-key="' + key + '"]').forEach((x) => {
          if (el !== x) paint(x);
        });
        changed();
      };
    el.onchange = () => paint(el);
    const reset = (e) => {
      if (el.disabled || el.closest("fieldset:disabled")) return;
      e.preventDefault();
      put(key, get(key, defaults));
      const alpha = opacityKey(key);
      if (alpha) put(alpha, get(alpha, defaults));
      sync();
      changed();
      toast("Параметр сброшен");
    };
    const label = el.closest(".field,.switch");
    if (label)
      label.oncontextmenu = (e) => {
        if (
          !e.target.matches(
            "input[type=text],input:not([type]),input[type=number],textarea",
          )
        )
          reset(e);
      };
    el.addEventListener("contextmenu", (e) => {
      if (e.shiftKey) {
        e.stopPropagation();
        reset(e);
      }
    });
  }
  document.onkeydown = (e) => {
    if (e.ctrlKey && e.code === "KeyS") {
      e.preventDefault();
      act("save");
    }
  };
}
function resetGroup(which) {
  if (which === "poll") cfg.voting = structuredClone(defaults.voting);
  else if (which === "audio") {
    for (const k of [
      "sound",
      "seconds",
      "mode",
      "volume",
      "trim_seconds",
      "trim_enabled",
      "sound_enabled",
    ])
      cfg[k] = defaults[k];
  } else
    for (const k in defaults.overlay)
      if (behavior.includes(k) === (which === "behavior"))
        cfg.overlay[k] = defaults.overlay[k];
  sync();
  changed();
}
function preset(name) {
  const x = cfg.overlay;
  for (const key of [
    ...paletteKeys(),
    "radius",
    "shadow",
    "stripe",
    "padding",
    "border",
    "inline",
    "nick_size",
    "outline",
  ])
    x[key] = defaults.overlay[key];
  Object.assign(x, presets[name]);
  x.stripe_color = x.border_color;
  x.gradient_opacity = x.opacity;
  sync();
  changed();
}
function fileChosen(v) {
  cfg.sound = v;
  sync();
  changed();
}
function addChannel(name) {
  cfg.channels.push({ name, enabled: true });
  $("newChannel").value = "";
  channels();
  changed();
}
function channels() {
  $("channels").replaceChildren(
    ...cfg.channels.map((c, i) => {
      const row = document.createElement("div");
      row.className = "row";
      row.style.marginTop = "15px";
      row.innerHTML =
        '<input type="checkbox"><b></b><small style="flex:1;overflow-wrap:anywhere"></small><button>Удалить</button>';
      row.children[0].checked = c.enabled;
      row.children[0].onchange = (e) => {
        c.enabled = e.target.checked;
        channels();
        changed();
      };
      row.children[1].textContent = "#" + c.name;
      row.children[1].ondblclick = () => row.children[0].click();
      row.children[2].textContent = c.enabled
        ? statuses[c.name] || "Не подключён"
        : "Выключен";
      row.lastChild.onclick = () => {
        cfg.channels.splice(i, 1);
        channels();
        changed();
      };
      return row;
    }),
  );
}
function statusUpdate(v) {
  if (testing !== v.testing || messages.length !== v.messages.length ||
      messages.some((m, i) => m.id !== v.messages[i].id)) {
    messages = v.messages;
    testing = v.testing;
    preview();
  }
  connected = v.connected;
  $("channel").disabled = connected;
  $("connect").textContent = connected ? "Отключиться" : "Подключиться";
  const before = JSON.stringify(statuses);
  statuses = v.status;
  if (before !== JSON.stringify(statuses)) channels();
  const list = Object.values(statuses),
    live = list.filter((x) => x.startsWith("Слушаю")).length;
  $("dot").classList.toggle("live", live > 0);
  $("state").textContent = !connected
    ? "Не подключено"
    : list.length === 1
      ? list[0]
      : "Подключено каналов · " + live + " из " + list.length;
  $("state").title = list.join("\n");
  $("queue").textContent =
    "В очереди · " + v.queued + "     /     Пропущено · " + v.dropped;
}
function showPoll(s) {
  lastPoll = s;
  for (const id of ["start", "demo", "editor", "pollReset"])
    $(id).disabled = s.active;
  $("stop").disabled = !s.active;
  pollPreview();
}
function fitPoll() {
  const frame = $("voteFrame");
  if (!frameReady || !frame.clientWidth) return;
  const height = Math.ceil(
    frame.contentDocument.body.getBoundingClientRect().height,
  );
  if (height > 0 && frame.clientHeight !== height)
    frame.style.height = height + "px";
  const aside = frame.closest("aside");
  aside.classList.toggle(
    "tall",
    aside.offsetHeight > document.querySelector("main").clientHeight - 38,
  );
}
function pollPreview() {
  if (!frameReady || !cfg || !$("voteFrame").contentWindow.render) return;
  const p = cfg.voting,
    exists = lastPoll?.exists;
  $("pollTitle").textContent = exists
    ? lastPoll.active
      ? "Идёт голосование"
      : "Итоги"
    : "Предпросмотр";
  const data = exists
    ? lastPoll
    : {
        exists: true,
        active: true,
        demo: true,
        question: p.question,
        options: p.options.slice(0, 10),
        counts: p.options.map((_, i) => i + 1),
        total: (p.options.length * (p.options.length + 1)) / 2,
        winners: [],
        answers: [],
        remaining: p.duration || null,
      };
  $("voteFrame").hidden = !p.show_app;
  $("voteFrame").contentWindow.render({
    ...data,
    appearance: p,
    font_size: p.font_size,
    width: p.width,
    show_web: p.show_app,
    show_answers: exists && p.show_answers,
  });
  fitPoll();
}
function preview() {
  if (!cfg || !$("scene").clientWidth) return;
  const s = cfg.overlay,
    w = $("scene").clientWidth,
    h = $("scene").clientHeight;
  const user =
    cfg.channel
      .trim()
      .replace(/^.*twitch\.tv\//i, "")
      .replace(/^#/, "")
      .split(/[/?#]/)[0] || "Leshy";
  const stack = $("stack");
  const sample = !testing && !messages.length;
  const restoring = sample && stack.firstElementChild &&
    stack.firstElementChild.dataset.id !== "sample";
  renderChat(stack, restoring ? { ...s, animation: false } : s,
    sample ? [{ id: "sample", user, text: s.sample_text }] : messages, true);
  // Measure at the actual overlay width. Reserve the whole test stack up
  // front so the view doesn't zoom out on each successive arrival.
  const slots = testing ? Math.min(5, s.count) : 1;
  const fullHeight = (stack.firstElementChild?.offsetHeight || 0) * slots +
    (slots - 1) * s.gap;
  const k = Math.min(
    1,
    Math.max(1, w - 36) / (s.width + s.margin * 2),
    h / (Math.max(1, stack.offsetHeight, fullHeight) + 2 * s.margin + 2),
  );
  Object.assign($("canvas").style, {
    width: w / k + "px",
    height: h / k + "px",
    transform: "scale(" + k + ")",
  });
  $("scale").textContent =
    "Масштаб " + Math.round(k * 100) + "%  ·  " + s.width + " px";
}
