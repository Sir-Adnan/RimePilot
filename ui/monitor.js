"use strict";

// Only Windows usage goes into these short, in-memory trends.
let resources = {},
  probe = "";
const usageTrail = [];

function batterySymbol(percent, ac) {
  return `<svg viewBox="0 0 30 22" aria-hidden="true" fill="none">
 <rect x="1.5" y="3" width="23" height="16" rx="4.2" stroke="currentColor"/>
 <path d="M27.5 8v6" stroke="currentColor" stroke-linecap="round" stroke-width="2.5"/>
 ${percent != null ? `<rect x="4" y="5.5" width="${(18 * percent) / 100}" height="11" rx="2" fill="currentColor"/>` : ""}
 ${ac ? '<path d="M14.5 1 8 12h5l-1.5 9L19 9h-6Z" fill="var(--ink)" stroke="var(--tile)" stroke-linejoin="round" stroke-width="1.6"/>' : ""}</svg>`;
}
function batteryDial() {
  const ticks = Array.from(
    { length: 41 },
    (_, i) => `<path transform="rotate(${-140 + i * 7} 60 60)" d="M60 2v${i % 5 === 0 ? 6 : 3}" />`,
  ).join("");
  return `<button id="battery-dial" aria-pressed="false" aria-describedby="charge-info" type="button">
 <svg viewBox="0 0 120 120" class="power-ring" aria-hidden="true">
 <defs><linearGradient id="battery-paint" x1="0%" y1="100%" x2="100%" y2="0%"><stop stop-color="var(--accent)"/><stop offset=".8" stop-color="currentColor"/></linearGradient></defs>
 <g stroke="currentColor" opacity=".5" stroke-width="1.5">${ticks}</g>
 <g transform="rotate(130 60 60)" fill="none" stroke-width="8" stroke-linecap="round">
 <circle cx="60" cy="60" r="43" pathLength="360" stroke="var(--line)" stroke-dasharray="280 360"/>
 <circle id="charge-level" cx="60" cy="60" r="43" pathLength="360" stroke="url(#battery-paint)" stroke-dasharray="0 360"/></g></svg>
 <span id="charge-symbol"></span><span id="charge-info" class="readout"></span></button>`;
}
function usagePanel() {
  const cards = [
    ["Cpu", t("CPU load", "مصرف پردازنده")],
    ["Memory", t("Memory", "حافظهٔ رم")],
    ["Zap", t("Battery", "باتری")],
  ]
    .map(([glyph, label], i) =>
      block(`<div class="rp-row spread"><div class="rp-row chip"><span class="metric-icon">${icon(glyph)}</span>${label}</div>
 ${i < 2 ? `<span class="fine">${t("60 s", "۶۰ ثانیه")}</span>` : ""}</div>
 <div class="metric"><strong data-usage="${i}"></strong>
 <div class="fine" data-detail="${i}"></div></div>
 ${i === 2 ? batteryDial() : graph("trend-" + i, label)}`),
    )
    .join("");
  return `<div class="usage">${cards}</div>`;
}

function updateBattery(ac, battery) {
  const dial = q("#battery-dial");
  if (!dial) return;
  const values = usageTrail.map((a) => a[3]).filter(Number.isFinite);
  const signature = [ac, battery, Math.min(...values), Math.max(...values)].join("/");
  if (dial.dataset.signature === signature) return;
  dial.dataset.signature = signature;
  dial.dataset.low = String(battery != null && battery <= 20 && ac !== true);
  const level = q("#charge-level");
  level.style.strokeDasharray = `${(battery ?? 0) * 2.8} 360`;
  level.style.opacity = battery ? "1" : "0";
  q("#charge-symbol").innerHTML = batterySymbol(battery, ac);
  dial.setAttribute("aria-label", t("Battery details", "جزئیات باتری"));

  q("#charge-info").innerHTML =
    powerLabel(ac) +
    (values.length
      ? `<br>${t("Last 60 s", "۶۰ ثانیهٔ اخیر")} · ${num(Math.min(...values), "%")} – ${num(Math.max(...values), "%")}`
      : "");
  dial.onclick = () =>
    dial.setAttribute("aria-pressed", String(dial.getAttribute("aria-pressed") !== "true"));
  dial.onblur = () => dial.setAttribute("aria-pressed", "false");
  dial.onkeydown = (e) => {
    if (e.key === "Escape") {
      dial.blur();
    }
  };
}

function powerLabel(ac) {
  return ac == null
    ? t("Power unknown", "منبع برق نامشخص")
    : ac
      ? t("AC power", "متصل به برق")
      : t("On battery", "روی باتری");
}

function trackResources(data) {
  resources = data;
  const now = Date.now();
  usageTrail.push([now, data.cpu, data.memory?.percent, data.battery]);
  while (usageTrail.length > 31 || usageTrail[0][0] < now - 60000) usageTrail.shift();
  updateUsage();
}

function updateUsage() {
  const { cpu, memory, battery, ac } = resources;
  const labels = [
    cpu == null ? t("Awaiting a sample", "در انتظار داده") : t("System usage", "مصرف کل سیستم"),
    memory
      ? `<bdi dir="ltr">${(memory.used / 1024).toFixed(1)} / ${(memory.total / 1024).toFixed(1)} GiB</bdi>`
      : t("Reading unavailable", "داده در دسترس نیست"),
    powerLabel(ac),
  ];
  all("[data-usage]").forEach((el, i) => {
    const val = [cpu, memory?.percent, battery][i];
    if (el.dataset.last !== String(val)) {
      el.innerHTML = val == null ? "—" : `<bdi dir="ltr">${val}<small>%</small></bdi>`;

      el.dataset.last = String(val);
    }
    const label = q(`[data-detail="${i}"]`);
    if (label.innerHTML !== labels[i]) label.innerHTML = labels[i];
  });
  plotUsage();
  updateBattery(ac, battery);
  if (device.readonly) updatePower(ac, battery);
}

function probeNote() {
  const messages = {
    checking: t("Checking Acer sensors…", "در حال بررسی حسگرهای ایسر…"),
    slow: t(
      "Acer sensors are taking longer than expected. Windows readings are still available.",
      "پاسخ حسگرهای ایسر طول کشیده است. پایش ویندوز ادامه دارد.",
    ),
    unavailable: t(
      "Acer didn’t return sensor data at this access level. Windows monitoring is still active.",
      "با دسترسی فعلی داده‌ای از حسگرهای ایسر دریافت نشد. پایش ویندوز فعال است.",
    ),
    lost: t(
      "Sensor readings stopped. Check the connection and try again.",
      "دادهٔ حسگرها قطع شد. اتصال را بررسی و دوباره تلاش کنید.",
    ),
    inventory: t(
      "Acer features detected. Live temperatures need a verified sensor map.",
      "قابلیت‌های ایسر شناسایی شدند. نمایش دما به تأیید چیدمان حسگرها نیاز دارد.",
    ),
    mismatch: t(
      "The reported hardware layout differs from this profile. Thermal monitoring is unavailable.",
      "چیدمان سخت‌افزار با پروفایل سازگار نیست. پایش دما در دسترس نیست.",
    ),
  };
  if (!messages[probe]) return "";
  const retry = ["lost", "unavailable", "mismatch"].includes(probe);
  return `<div class="probe-note fine rp-row spread"><span>${messages[probe]}</span>${retry ? `<button class="go" id="retry-sensors">${icon("RefreshCw")}${t("Retry sensors", "تلاش دوباره")}</button>` : ""}</div>`;
}

function sensorPanel() {
  if (probe !== "stream") return probeNote();
  const rows = ["CPU", "GPU", t("System", "سیستم")]
    .map(
      (label, i) =>
        `<div class="sensor-row"><span class="rp-row">${icon(["Cpu", "Gpu", "Monitor"][i])}${label}</span>
     <strong data-temp="${i}"></strong>
     <span class="fine">${i === 2 ? t("Fan 3", "فن سوم") : t("Fan", "فن")} <bdi dir="ltr" data-rpm="${i}"></bdi></span></div>`,
    )
    .join("");
  return `<div class="low">${block(rows)}${historyPanel(false)}</div>`;
}

function monitorData(data) {
  if (data.resources) trackResources(data.resources);
  if (!device.readonly || !data.probe || !visible || device.pending) return;
  const changed = probe !== data.probe;
  probe = data.probe;
  if (data.features) {
    caps = data.features;
    if (q("#feature-list")) q("#feature-list").innerHTML = featureList();
    if (q(".extra-features")) q(".extra-features").innerHTML = featureList(true);
    if (q("textarea")) q("textarea").value = compatibilityReport();
  }
  if (changed && q("#sensor-panel")) q("#sensor-panel").innerHTML = sensorPanel();
}
