"use strict";

function performancePage() {
  let html = heading(
    t("Performance", "عملکرد"),
    `<button data-page="overview" class="tag">${modeName(state.mode)}</button>`,
  );
  const muxLabel = (n) => (n === 1 ? t("Hybrid", "ترکیبی") : t("Discrete only", "فقط مجزا"));
  const note =
    state.mux !== state.running
      ? t(
          `Running ${muxLabel(state.running)} · Restart to switch`,
          `در حال اجرا با گرافیک ${muxLabel(state.running)} · تغییر پس از راه‌اندازی مجدد`,
        )
      : t("Requires a restart", "نیاز به راه‌اندازی مجدد دارد");
  html += block(
    (caps.oc
      ? select(
          "oc",
          t("GPU overclock", "اورکلاک گرافیک"),
          [
            [0, t("Normal", "عادی")],
            [1, t("Faster", "سریع‌تر")],
            [2, t("Turbo", "توربو")],
          ],
          state.oc,
          t(
            "Selecting Turbo also enables Turbo mode.",
            "انتخاب توربو، حالت توربوی دستگاه را هم فعال می‌کند.",
          ),
        )
      : "") +
      (caps.mux
        ? select(
            "mux",
            t("GPU mode", "حالت گرافیک"),
            [
              [1, muxLabel(1)],
              [2, muxLabel(2)],
            ],
            state.mux,
            note,
          )
        : "") +
      (caps.lcd ? toggle("lcd", t("LCD overdrive", "پاسخ سریع نمایشگر")) : "") +
      row(
        t("Eco GPU limit", "سقف فرکانس گرافیک در حالت اقتصادی"),
        state.cap ? num(state.cap, " MHz") : t("Off", "خاموش"),
      ) +
      `<div class="batteryNote" hidden></div>`,
  );
  const games = prefs.games
    .map(({ name, mode }, i) =>
      row(
        `<bdi>${esc(name)}</bdi>`,
        `<div class="rp-row"><button data-game="${i}" data-game-mode="${mode}" class="quiet">${icon("Play")}${modeName(mode)}</button><button class="remove" aria-label="${t("Delete", "حذف")}" data-delete="${i}">${icon("Trash2")}</button></div>`,
      ),
    )
    .join("");
  return (
    html +
    `<div class="block low"><div class="rp-heading rp-row">${icon("Gamepad2")}${t("Game profiles", "پروفایل بازی‌ها")}</div>
 <p class="fine">${t("Save a mode by game name and activate it here before playing.", "برای هر بازی یک حالت ذخیره کنید و پیش از بازی از همین‌جا فعالش کنید.")}</p>
 <form class="rp-row spread" id="games"><input type="text" maxlength="48" required placeholder="${t("Game name", "نام بازی")}" aria-label="${t("Game name", "نام بازی")}"><select aria-label="${t("Mode", "حالت")}">${[
   "balanced",
   "eco",
   "turbo",
 ]
   .filter((m) => caps[m])
   .map((m) => `<option value="${m}">${modeName(m)}</option>`)
   .join("")}</select>
 <button class="confirm"${disabled(prefs.games.length >= 32)}>${icon("Plus")}${t("Save", "ذخیره")}</button></form>${games}</div>`
  );
}
function systemPage() {
  const general =
    (caps.timeout
      ? select("timeout", t("Backlight idle timeout", "خاموشی نور هنگام بیکاری"), [
          [0, t("Never", "هرگز")],
          [30, t("30 seconds", "۳۰ ثانیه")],
          [60, t("1 minute", "۱ دقیقه")],
          [120, t("2 minutes", "۲ دقیقه")],
        ])
      : "") +
    (caps.win ? toggle("win", t("Windows key", "کلید ویندوز")) : "") +
    (caps.watch ? toggle("watch", t("Watch Turbo button", "پیگیری دکمهٔ توربو")) : "") +
    (caps.boot ? toggle("boot", t("Boot animation and sound", "انیمیشن و صدای راه‌اندازی")) : "") +
    (caps.usb
      ? select(
          "usb",
          t("USB charging when off", "شارژ USB در حالت خاموش"),
          [0, 10, 20, 30].map((n) => [n, n ? t(`Until ${n}%`, `تا ${n}٪`) : t("Off", "خاموش")]),
        )
      : "");
  return (
    heading(t("System", "سیستم")) +
    (general ? block(general) : "") +
    `<div class="low">${compatibility()}</div>`
  );
}
function settingsPage() {
  const swatches = Object.entries(themes)
    .map(
      ([key, [base, tile, line, accent, f, e]]) =>
        `<button data-theme="${key}" aria-pressed="${prefs.theme === key}" style="--preview:${base};--sample:${tile};--shine:${accent};--edge:${line}"><span></span>${t(e, f)}${prefs.theme === key ? icon("Check") : ""}</button>`,
    )
    .join("");
  return (
    heading(
      t("Settings", "تنظیمات"),
      `<button id="window-settings" class="go">${icon("Monitor")}${t("Window & tray", "پنجره و کنار ساعت")}</button>`,
    ) +
    block(
      `<div class="swatches">${swatches}</div>` +
        row(
          t("Accent color", "رنگ اصلی"),
          `<input aria-label="${t("Accent", "رنگ اصلی")}" type="color" data-setting="accent" value="${prefs.accent}">`,
        ) +
        toggle(
          "dynamic",
          t("Color by performance mode", "تغییر رنگ متناسب با عملکرد"),
          t("Green for Eco and amber for Turbo", "سبز برای اقتصادی و نارنجی برای توربو"),
          prefs.dynamic,
        ) +
        toggle(
          "motion",
          t("Motion effects", "جلوه‌های حرکتی"),
          t("Respects reduced motion in Windows", "هماهنگ با تنظیم کاهش حرکت ویندوز"),
          prefs.motion,
        ),
    ) +
    desktopSettings() +
    `<div class="block low">${row(t("Language", "زبان"), `<select id="language" aria-label="Language"><option value="fa"${fa() ? " selected" : ""}>فارسی</option><option value="en"${!fa() ? " selected" : ""}>English</option></select>`)}
 <details><summary>${t("Start at sign-in", "اجرا هنگام ورود به ویندوز")}</summary><p>${t("Use tools/install-autostart.ps1 from the release as administrator. To undo, use tools/uninstall-autostart.ps1.", "برای فعال‌سازی، اسکریپت tools/install-autostart.ps1 را از بستهٔ برنامه با دسترسی مدیر اجرا کنید. برای لغو از tools/uninstall-autostart.ps1 استفاده کنید.")}</p></details></div>
 <p class="fine">${t("Independent project. Not affiliated with Acer or ASUS.", "پروژهٔ مستقل و بدون وابستگی به ایسر یا ایسوس.")}</p>`
  );
}
