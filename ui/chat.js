function renderChat(stack, s, list, preview = false) {
  const px = (n) => n + "px",
    right = s.position.startsWith("Справа"),
    bottom = s.position.endsWith("снизу");
  const center = s.position.startsWith("По центру");
  const m = s.margin;
  const color = (part) => {
    const bg = part === "background";
    const hex = s[bg ? part : part + "_color"];
    const opacity = s[bg ? "opacity" : part + "_opacity"];
    return hex + Math.round(255 * Math.min(100, Math.max(0, opacity)) / 100)
      .toString(16).padStart(2, "0");
  };
  Object.assign(stack.style, {
    position: "absolute",
    display: "flex",
    flexDirection: "column",
    width: px(s.width),
    maxWidth: preview ? "none" : "calc(100% - " + 2 * m + "px)",
    gap: px(s.gap),
    fontFamily: fontStack(s.font_family),
    fontSize: px(s.font_size),
    fontWeight: s.weight,
    color: color("text"),
    lineHeight: s.line / 100,
    textAlign: { Слева: "left", "По центру": "center", Справа: "right" }[
      s.align
    ],
    right: right ? px(m) : "auto",
    left: center ? "50%" : right ? "auto" : px(m),
    transform: center ? "translateX(-50%)" : "none",
    top: preview && bottom ? "auto" : px(m),
    bottom: !preview || bottom ? px(m) : "auto",
    // Keep the first lines visible if the stack is taller than the output.
    justifyContent: bottom && !preview ? "safe flex-end" : "flex-start",
  });
  const messages = s.order === "Новые сверху" ? [...list].reverse() : list;
  const ids = new Set(messages.map((a) => String(a.id)));
  for (const el of [...stack.children])
    if (!ids.has(el.dataset.id)) el.remove();
  for (const [i, msg] of messages.entries()) {
    let el = [...stack.children].find((c) => c.dataset.id === String(msg.id));
    if (!el) {
      el = document.createElement("div");
      el.dataset.id = msg.id;
      el.append(document.createElement("span"), document.createElement("span"));
      if (s.animation)
        el.animate(
          [
            {
              opacity: 0,
              transform:
                {
                  Сверху: "translateY(-12px)",
                  Снизу: "translateY(12px)",
                  Сбоку: "translateX(24px)",
                  Масштаб: "scale(.9)",
                }[s.motion] || "none",
            },
            { opacity: 1, transform: "none" },
          ],
          { duration: s.speed, easing: "ease-out" },
        );
    }
    const [nick, body] = el.children;
    nick.textContent = msg.user + (s.inline ? "  " : "");
    body.textContent = msg.text;
    Object.assign(nick.style, {
      display: !s.show_nick ? "none" : s.inline ? "inline" : "block",
      fontSize: px(s.nick_size),
      fontWeight: s.nick_weight,
      color: color("nick"),
    });
    Object.assign(el.style, {
      boxSizing: "border-box",
      flexShrink: 0,
      minWidth: 0,
      whiteSpace: "break-spaces",
      overflowWrap: "anywhere",
      background: s.gradient
        ? "linear-gradient(" + s.gradient_turn / 100 + "turn," +
          color("background") +
          "," +
          color("gradient") +
          ")"
        : color("background"),
      border: s.border + "px solid " + color("border"),
      borderLeftColor: color(s.stripe ? "stripe" : "border"),
      borderLeftWidth: px(s.stripe || s.border),
      padding: px(s.padding),
      borderRadius: px(s.radius),
      boxShadow: s.shadow ? "0 3px " + px(s.shadow) + " " + color("shadow") : "none",
      webkitTextStroke: s.outline + "px " + color("outline"),
      paintOrder: "stroke fill",
    });
    if (stack.children[i] !== el)
      stack.insertBefore(el, stack.children[i] || null);
  }
}
