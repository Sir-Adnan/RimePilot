"use strict";

const root = document.getElementById("app"),
  q = (s) => root.querySelector(s),
  all = (s) => Array.from(root.querySelectorAll(s));
const host = location.protocol === "file:" ? null : window.chrome?.webview,
  demo = !host,
  reduced = matchMedia("(prefers-reduced-motion: reduce)");
const PI = Math.PI,
  tau = 2 * PI;
const themes = {
  ice: ["#0b1019", "#141c28", "#2a3444", "#65ddff", "یخ", "Ice"],
  forest: ["#071714", "#102621", "#26413a", "#63e4b1", "جنگل", "Forest"],
  violet: ["#120f1e", "#201b30", "#37304a", "#bfa2ff", "بنفش", "Violet"],
  ember: ["#191110", "#281b19", "#48302a", "#ffab7d", "اخگر", "Ember"],
  carbon: ["#08090a", "#151619", "#303136", "#e4ebf4", "کربن", "Carbon"],
  snow: ["#edf2f8", "#ffffff", "#d4dfeb", "#79dafa", "برف", "Snow"],
};
let prefs = { lang: "en", theme: "ice", accent: themes.ice[3], dynamic: true, motion: true, games: [] };
let state = null,
  caps = {},
  device = {},
  page = "overview",
  mini = false,
  visible = true,
  telemetry = { samples: [], duty: [], allowed: false };
const historyData = [],
  profiles = ["eco", "balanced", "turbo", "manual"];
const fa = () => prefs.lang === "fa",
  t = (en, faText) => (fa() ? faText : en);
const still = () => !prefs.motion || reduced.matches || !visible || document.hidden;
const modeName = (m) =>
  ({
    eco: t("Eco", "اقتصادی"),
    balanced: t("Balanced", "متعادل"),
    turbo: t("Turbo", "توربو"),
    manual: t("Manual", "دستی"),
  })[m];
const pageNames = () => ({
  overview: [t("Overview", "نمای کلی"), "LayoutDashboard"],
  cooling: [t("Cooling", "خنک‌کننده"), "Fan"],
  performance: [t("Performance", "عملکرد"), "Gauge"],
  lighting: [t("Lighting", "نورپردازی"), "Keyboard"],
  system: [t("System", "سیستم"), "SlidersHorizontal"],
  settings: [t("Settings", "تنظیمات"), "Settings"],
});
const esc = (v) =>
  String(v ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const icon = (name) =>
  `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">${icons[name]}</svg>`;
const disabled = (flag) => (flag ? " disabled" : "");
const check = (flag) => (flag ? " checked" : "");
const num = (n, suffix = "") =>
  `<bdi dir="ltr">${n == null ? "—" : n.toLocaleString("en-US") + suffix}</bdi>`;
const heading = (text, action = "") =>
  `<div class="pageTitle rp-row spread"><div class="rp-heading">${text}</div>${action}</div>`;
const block = (html) => `<div class="block">${html}</div>`;
const row = (name, field, detail = "") =>
  `<div class="setting"><div>${name}${detail ? `<div class="fine">${detail}</div>` : ""}</div>${field}</div>`;
const toggle = (key, name, detail = "", val = state[key]) =>
  row(name, `<input aria-label="${name}" type="checkbox" data-setting="${key}"${check(val)}>`, detail);
const select = (key, name, options, current = state[key], detail = "") =>
  row(
    name,
    `<select aria-label="${name}" data-setting="${key}">${options.map(([value, label, off]) => `<option value="${value}" ${String(current) === String(value) ? "selected" : ""}${disabled(off)}>${label}</option>`).join("")}</select>`,
    detail,
  );
const slider = (key, name, value, min, max, step, unit = "", off = false) =>
  `<label class="range"><span class="rp-row spread">${name}<output dir="ltr">${value}${unit}</output></span><input type="range" dir="ltr" data-setting="${key}" data-unit="${unit}" min="${min}" max="${max}" step="${step}" value="${value}"${disabled(off)}></label>`;

let toastTimer;
function toast(message, error = false) {
  const element = q("#toast");
  element.hidden = false;
  element.classList.toggle("error", error);
  element.innerHTML = icon(error ? "TriangleAlert" : "Check") + `<span dir="auto">${esc(message)}</span>`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (element.hidden = true), error ? 7000 : 2300);
}
function confirmAction(title, detail, apply, label = t("Apply", "اعمال")) {
  const el = q("dialog");
  q("dialog h2").textContent = title;
  q(".question").textContent = detail;
  q("dialog .quiet").textContent = t("Cancel", "لغو");
  q("dialog .confirm").textContent = label;
  q("dialog .quiet").onclick = () => el.close();
  q("dialog .confirm").onclick = () => {
    el.close();
    apply();
  };
  el.showModal();
}
function theme() {
  const [base, tile, line] = themes[prefs.theme],
    light = prefs.theme === "snow";
  root.style.colorScheme = light ? "light" : "dark";
  const accent = prefs.accent;
  const rgb = [1, 3, 5].map((i) => parseInt(accent.slice(i, i + 2), 16));
  const luminance = rgb[0] * 0.21 + rgb[1] * 0.72 + rgb[2] * 0.07;
  const color = light
    ? `color-mix(in srgb,${accent} 46%,#062141)`
    : `color-mix(in srgb,${accent} ${luminance < 130 ? 48 : 100}%,white)`;
  for (const [key, value] of Object.entries({ base, tile, line, accent: color, aqua: accent }))
    root.style.setProperty("--" + key, value);
  document.documentElement.lang = prefs.lang;
  document.documentElement.dir = fa() ? "rtl" : "ltr";
  document.body.style.background = base;
  if (!demo && frameEnabled && visible && root.dataset.frameColor !== tile) {
    send("frameColor", tile);
    root.dataset.frameColor = tile;
  }
  root.dataset.still = String(still());
}
function savePrefs() {
  if (demo) {
    try {
      localStorage.setItem("fc-preview", JSON.stringify(prefs));
    } catch {
      toast(t("Cannot save preview", "ذخیرهٔ پیش‌نمایش ممکن نیست"), true);
    }
  } else host.postMessage(["prefs", prefs]);
}
function changePrefs(key, value) {
  prefs[key] = value;
  if (key === "theme") prefs.accent = themes[value][3];
  savePrefs();
  render(false);
}
function send(key, value) {
  if (demo) {
    simulate(key, value);
    return;
  }
  host.postMessage([key, value]);
}
function changeSetting(el) {
  const key = el.dataset.setting;
  const value = el.type === "checkbox" ? el.checked : el.type === "color" ? el.value : Number(el.value);
  if (Object.hasOwn(desktopDefaults, key) || ["motion", "dynamic", "accent"].includes(key)) {
    changePrefs(key, value);
    return;
  }
  if (key.startsWith("zone")) {
    send("zone", [Number(key.slice(4)), value]);
    return;
  }
  if (key.startsWith("pct")) {
    send("pct", [Number(key.slice(3)), value]);
    return;
  }
  if (key === "mux") {
    el.value = state.mux;
    if (demo)
      confirmAction(
        t("Switch graphics?", "تغییر گرافیک؟"),
        t("This takes effect after a restart.", "این تغییر پس از راه‌اندازی مجدد اعمال می‌شود."),
        () => send(key, value),
      );
    else send(key, value);
    return;
  }
  if (key === "oc" && state.mode !== "manual" && value !== 2) {
    el.value = state.oc;
    leaveProfile(() => send(key, value));
    return;
  }
  send(key, value);
}
function leaveProfile(apply) {
  if (state.mode === "manual") apply();
  else
    confirmAction(
      t(`Leave ${modeName(state.mode)}?`, `خروج از حالت ${modeName(state.mode)}؟`),
      t(
        "This switches to manual control and restores your other saved settings.",
        "کنترل دستی فعال می‌شود و سایر تنظیمات ذخیره‌شده برمی‌گردند.",
      ),
      apply,
    );
}
