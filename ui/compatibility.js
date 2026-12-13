"use strict";

// Keep diagnostics deliberately small. Never include preferences, game names or OS errors.
function compatibilityReport() {
  const { schema, version, vendor, series, model, family, bios, provider, level, readonly } = device;
  return JSON.stringify(
    { device: { schema, version, vendor, series, model, family, bios, provider, level, readonly }, caps },
    null,
    2,
  );
}
function deviceArt() {
  const lines = Array.from(
    { length: 19 },
    (_, n) =>
      `<path d="M50 ${99 + n * 3} C126 ${93 + n * 3},155 ${20 + n * 6},217 ${80 + n * 2} S307 ${128 - n * 4},370 ${57 + n * 4}" opacity="${0.22 + 0.035 * n}"/>`,
  ).join("");
  return `<svg class="device-art" viewBox="0 0 420 210" fill="none" aria-hidden="true">
 <defs><linearGradient id="edge" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="currentColor"/><stop offset=".42" stop-color="#475776"/><stop offset="1" stop-color="#b4cfe6"/></linearGradient>
 <clipPath id="glass"><rect x="83" y="26" width="254" height="148" rx="5"/></clipPath></defs>
 <g transform="translate(8,-3) skewX(-3)">
 <rect x="76" y="18" width="268" height="165" rx="10" fill="#0d1523" stroke="url(#edge)" stroke-width="2"/>
 <rect x="83" y="26" width="254" height="148" rx="5" fill="#091321"/>
 <g clip-path="url(#glass)" stroke="currentColor" stroke-width="1.4"><g class="signal">${lines}</g></g>
 <circle cx="210" cy="22" r="1.3" fill="#889ab6"/>
 <path d="M76 181H344L383 190H37Z" fill="#354259" stroke="url(#edge)"/>
 <path d="M38 191H382L368 196H52Z" fill="#131d29" stroke="url(#edge)"/>
 <path d="M183 191H237" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></g></svg>`;
}
function supportIntro() {
  const { canEnable, pending, error, level } = device;
  const label = canEnable
    ? t("Profile matched", "پروفایل پیدا شد")
    : level === "probe"
      ? t("Read-only probe", "بررسی فقط‌خواندنی")
      : level === "profile"
        ? t("Inspection mode", "حالت بررسی")
        : t("Identification only", "فقط شناسایی");
  const copy = canEnable
    ? t(
        "Control opens in a separate Windows administrator process. It checks the fan layout and restores your saved settings. Close other fan tools first.",
        "کنترل سخت‌افزار در پردازشی جدا با دسترسی مدیر اجرا می‌شود، چیدمان فن‌ها را بررسی می‌کند و تنظیمات ذخیره‌شده را برمی‌گرداند. ابتدا برنامه‌های دیگر کنترل فن را ببندید.",
      )
    : level === "profile"
      ? t(
          "Inspection keeps hardware locked. Open RimePilot normally to enable control.",
          "حالت بررسی دسترسی به کنترل سخت‌افزار ندارد. برای فعال‌سازی، برنامه را عادی اجرا کنید.",
        )
      : level === "probe"
        ? t(
            "This Acer family is recognized. Only read requests are available while the model awaits validation.",
            "خانوادهٔ ایسر شناسایی شد. تا زمان تأیید مدل، فقط خواندن اطلاعات مجاز است.",
          )
        : t(
            "No control profile is available for this model. You can review the local report and request support.",
            "برای این مدل پروفایل کنترل موجود نیست. می‌توانید گزارش محلی را بررسی و درخواست پشتیبانی کنید.",
          );
  const reason =
    error === "cancelled"
      ? t("Approval cancelled. Hardware remains locked.", "تأیید لغو شد. کنترل سخت‌افزار همچنان قفل است.")
      : error === "layout"
        ? t(
            "Fan layout or temperature sensors do not match this profile. Settings were not applied.",
            "چیدمان فن یا حسگرهای دما با پروفایل سازگار نیست. تنظیمات اعمال نشد.",
          )
        : error;
  return `<section class="access">
 <div><div class="rp-row eyebrow">${icon("Monitor")}${label}</div>
 <h1><bdi>${esc(device.model) || t("Unknown model", "مدل نامشخص")}</bdi></h1>
 <p>${copy}</p>
 ${canEnable ? `<button id="enable" class="confirm"${disabled(pending)}>${icon(pending ? "RefreshCw" : "Zap")}${pending ? t("Checking access…", "بررسی دسترسی…") : t("Enable hardware control", "فعال‌سازی کنترل سخت‌افزار")}</button>` : ""}
 ${reason ? `<div class="reason" role="alert" dir="auto">${esc(reason)}</div>` : ""}</div>${deviceArt()}</section>`;
}
function compatibility() {
  const { vendor, model, family, series, bios, provider, readonly } = device;
  const count = (v) => (Array.isArray(v) ? v.filter(Boolean).length : 0);
  const matrix = [
    ["Thermometer", t("Sensors", "حسگرها"), count(caps.sensors)],
    ["Fan", t("Fan groups", "گروه‌های فن"), count(caps.fans)],
    ["Keyboard", t("Lighting zones", "ناحیه‌های نور"), (caps.zones || 0).toString(2).split("1").length - 1],
    ["Gpu", t("GPU switch", "تغییر گرافیک"), caps.mux],
    ["Gauge", t("GPU overclock", "اورکلاک گرافیک"), caps.oc],
    ["Zap", "CoolBoost", caps.boost],
  ]
    .map(([glyph, title, value]) => {
      const status = !caps.sensors
        ? t("Unchecked", "بررسی نشده")
        : !value
          ? t("Not detected", "شناسایی نشد")
          : typeof value === "number"
            ? num(value)
            : t("Detected", "شناسایی شد");
      return row(
        `<span class="rp-row">${icon(glyph)}${title}</span>`,
        `<span class="support-value" data-found="${!!value}">${status}</span>`,
      );
    })
    .join("");
  const details = block(`<div class="rp-heading">${t("Device details", "اطلاعات دستگاه")}</div>
 ${[
   [t("Manufacturer", "سازنده"), vendor],
   [t("Series", "سری"), series || family],
   [t("Model", "مدل"), model],
   ["BIOS", bios],
   [t("Interface", "رابط"), provider],
   [
     t("Access", "دسترسی"),
     readonly
       ? t("Read only", "فقط خواندنی")
       : demo
         ? t("Preview", "نمایشی")
         : t("Control enabled", "کنترل فعال"),
   ],
 ]
   .map(([k, v]) => row(k, `<bdi>${esc(v) || "—"}</bdi>`))
   .join("")}`);
  return (
    (readonly ? supportIntro() : "") +
    `<div class="support-grid">${details}${block(`<div class="rp-heading">${t("Feature detection", "شناسایی قابلیت‌ها")}</div>${matrix}`)}</div>
 <div class="block low"><details><summary>${t("Local compatibility report", "گزارش محلی سازگاری")}</summary>
 <p class="fine">${t("Review the model and BIOS fields before sharing. Nothing is uploaded automatically.", "قبل از اشتراک‌گذاری مدل و نسخهٔ بایوس را بررسی کنید. چیزی به‌صورت خودکار ارسال نمی‌شود.")}</p>
 <textarea aria-label="JSON" dir="ltr" readonly rows="8">${esc(compatibilityReport())}</textarea>
 <button class="quiet low" id="select-report">${t("Select report", "انتخاب متن گزارش")}</button></details></div>`
  );
}
