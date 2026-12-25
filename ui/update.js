function checking(busy) {
  const button = $("update");
  button.disabled = busy;
  $("version").disabled = busy;
  button.querySelector("span").textContent = busy ? "Проверка…" : "Обновить";
  button.setAttribute("aria-busy", String(busy));
}
function updateLabel(label) {
  $("version").textContent = label;
  $("version").title = label + " · Проверить обновления";
}
