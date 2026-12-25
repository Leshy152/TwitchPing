// CSS family lookup handles ordinary families, while local() resolves a
// specific face such as "Sitka Display Semibold". No font files are uploaded.
let selectedFace;
function fontStack(name) {
  const primary = JSON.stringify(name);
  if (selectedFace?.name !== name) {
    if (selectedFace?.font) document.fonts.delete(selectedFace.font);
    selectedFace = { name };
    try {
      const font = new FontFace(
        "TwitchPingLocalFace",
        "local(" + primary + ")",
      );
      document.fonts.add(font);
      selectedFace.font = font;
    } catch {}
  }
  return primary + ', "TwitchPingLocalFace", sans-serif';
}
