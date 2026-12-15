"use strict";

let angle = 0,
  progress = 1,
  shown = [0, 0],
  tone = [100, 223, 255],
  frame = 0,
  fanTimer = 0;
function modeColor() {
  const color = prefs.dynamic
    ? { eco: "#66ecb3", turbo: "#ffa473", manual: "#bfa8ff" }[state.mode] || prefs.accent
    : prefs.accent;
  return [1, 3, 5].map((i) => Math.max(60, parseInt(color.slice(i, i + 2), 16)));
}
function animateMode(animate) {
  cancelAnimationFrame(frame);
  const target = profiles.indexOf(state.mode),
    from = progress,
    next = modeColor(),
    startTone = tone,
    start = performance.now();
  const rgb = next.join(",");
  root.style.setProperty("--mode", `rgb(${rgb})`);
  root.style.setProperty(
    "--mode-ink",
    next[0] * 0.21 + next[1] * 0.72 + next[2] * 0.07 > 145 ? "#071421" : "white",
  );
  const glider = q(".glider");
  if (glider) {
    glider.style.transform = `translateX(${Math.min(target, 2) * (fa() ? -100 : 100)}%)`;
    glider.style.opacity = target === 3 ? 0 : 1;
  }
  all("[data-mode]").forEach((b) => b.setAttribute("aria-pressed", b.dataset.mode === state.mode));
  if (mini || page !== "overview" || device.readonly) return;
  q(".mode").textContent = modeName(state.mode);
  q(".desc").textContent = [
    t("Lower power, less heat", "مصرف انرژی و گرمای کمتر"),
    t("Full performance, quieter fans", "عملکرد کامل با صدای کمتر فن‌ها"),
    t("Maximum cooling and GPU boost", "حداکثر خنک‌سازی و تقویت گرافیک"),
    t("Individual fan and GPU settings", "تنظیم مستقل فن‌ها و گرافیک"),
  ][target];
  if (animate && !still())
    q(".mode").animate(
      [
        { opacity: 0.1, transform: "translateY(7px)" },
        { opacity: 1, transform: "none" },
      ],
      { duration: 250 },
    );
  function step(now) {
    const k = still() || !animate ? 1 : 1 - (1 - Math.min(1, (now - start) / 490)) ** 3;
    progress = from + (target - from) * k;
    tone = next.map((v, i) => startTone[i] + (v - startTone[i]) * k);
    draw();
    if (k < 1) frame = requestAnimationFrame(step);
  }
  step(start);
}
function spin() {
  clearInterval(fanTimer);
  if (still() || mini || page !== "overview" || device.readonly) return;
  const dials = all(".dial"),
    angles = [0, 0];
  if (!dials.length) return;
  fanTimer = setInterval(() => {
    dials.forEach((d) => {
      const i = Number(d.dataset.index),
        rpm = telemetry.samples[i + 3];
      if (!rpm || still()) return;
      angles[i] = (angles[i] + Math.min(rpm / 85000, 0.1)) % tau;
      angle = angles[i];
      rotor(d, shown[i]);
    });
  }, 50);
}
function modePicker() {
  return `<div class="modes"><span class="glider"></span>${profiles
    .slice(0, 3)
    .map(
      (m, i) =>
        `<button data-mode="${m}"${disabled(!caps[m] || (m === "turbo" && !telemetry.allowed))}>${icon(["Leaf", "Scale", "Zap"][i])}${modeName(m)}</button>`,
    )
    .join("")}</div><div class="batteryNote" hidden></div>`;
}
function overview() {
  if (device.readonly) return compatibility();
  const panels = ["CPU", "GPU"]
    .map((s, i) =>
      !caps.sensors[i] && !caps.sensors[i + 3]
        ? ""
        : block(`
 <div class="rp-row spread"><div><div class="chip rp-row">${icon(i ? "Gpu" : "Cpu")}${s}</div>
 <div class="degree" dir="ltr" data-temp="${i}"></div></div>${caps.sensors[i + 3] ? `<canvas class="dial" data-index="${i}" aria-hidden="true"></canvas>` : ""}</div>
 ${caps.sensors[i + 3] ? `<div class="read"><span class="rp-row">${icon("Fan")}${t(s + " fan", "فن " + s)}</span><span dir="ltr" data-rpm="${i}"></span></div>` : ""}`),
    )
    .join("");
  return `<section class="hero">
 <canvas class="field" aria-hidden="true"></canvas>
 <div class="eyebrow rp-row"><span class="led"></span>${t("Performance mode", "حالت عملکرد")}</div>
 <div aria-live="polite"><div class="mode"></div><div class="desc"></div></div>${modePicker()}</section>
 <div class="rp-row spread sectionline"><div class="rp-row"><span class="rp-heading">${t("Thermals", "وضعیت دما")}</span>
 ${caps.sensors[2] ? `<span class="fine">${t("System", "سیستم")} <span data-temp="2"></span></span>` : ""}</div>
 ${caps.fans.some(Boolean) ? `<button class="go" data-page="cooling">${t("Fan controls", "کنترل فن‌ها")}${icon("ArrowRight")}</button>` : ""}</div>
 <div class="pair">${panels}</div>${historyPanel(true)}<div class="low">${usagePanel()}</div>`;
}
function historyPanel(showFan) {
  return `<div class="rp-row spread low fine">
 <button class="go" id="history" aria-controls="chart" aria-expanded="false">${icon("Activity")}${t("Temperature history", "تاریخچهٔ دما")}${icon("ChevronDown")}</button>
 ${showFan && caps.sensors[5] ? `<span>${t("Fan 3", "فن سوم")} &nbsp; <span dir="ltr" data-rpm="2"></span></span>` : ""}</div>
 <div id="chart" class="block low" hidden><div class="rp-row spread fine"><div dir="ltr">CPU <span class="cpu-line">━━</span> &nbsp; GPU <span class="gpu-line">┅┅</span></div><div class="span-picker">${[60000, 300000].map((ms) => `<button data-span="${ms}" aria-pressed="${ms === thermalSpan}">${ms === 60000 ? t("1 min", "۱ دقیقه") : t("5 min", "۵ دقیقه")}</button>`).join("")}</div></div>${graph("history-chart", t("Temperature history", "تاریخچهٔ دما"))}<div class="fine chart-hint">${t("Hover to inspect · Click to pin · Esc to clear", "برای جزئیات نشانگر را حرکت دهید · کلیک برای ثابت کردن · Esc برای لغو")}</div><div id="stats"></div></div>`;
}
function quickPanel() {
  return `<div class="rp-row spread quick" dir="ltr">${["CPU", "GPU"].map((name, i) => `<div>${name} <b data-temp="${i}"></b><div class="fine" data-rpm="${i}"></div></div>`).join("")}</div>${modePicker()}`;
}
// A paused or missing sensor contributes no samples to the five-minute summary.
function temperatureStats(records, channel, now, span = 300000) {
  const values = records
    .filter(([time]) => time >= now - span && time <= now)
    .map((row) => row[channel + 1])
    .filter(Number.isFinite);
  if (!values.length) return [null, null, null];
  return [
    Math.min(...values),
    Math.round(values.reduce((sum, n) => sum + n, 0) / values.length),
    Math.max(...values),
  ];
}

function summarizeHistory(now) {
  const labels = [t("Low", "کمینه"), t("Average", "میانگین"), t("Peak", "بیشینه")];
  q("#stats").innerHTML = ["CPU", "GPU"]
    .map(
      (name, i) =>
        `<div><strong class="${i ? "gpu" : "cpu"}-line">${name}</strong>${temperatureStats(
          historyData,
          i,
          now,
          thermalSpan,
        )
          .map((v, index) => `<span>${labels[index]} <b>${num(v, "°")}</b></span>`)
          .join("")}</div>`,
    )
    .join("");
}
function updateReadings() {
  const { samples, duty, battery, ac, allowed } = telemetry;
  shown = duty.map((n) => n ?? 0);
  all("[data-temp]").forEach((el) => {
    const v = samples[Number(el.dataset.temp)];
    if (el.dataset.last !== String(v) && el.dataset.last && !still())
      el.animate([{ opacity: 0.6 }, { opacity: 1 }], { duration: 260 });
    el.dataset.last = String(v);
    el.innerHTML = v == null ? "—" : `<bdi dir="ltr">${v}<small>°C</small></bdi>`;
    el.classList.toggle("hot", v >= 90);
  });
  all("[data-rpm]").forEach((el) => {
    const i = Number(el.dataset.rpm);
    el.innerHTML = `<b>${num(samples[i + 3])}</b> RPM ${duty[i] == null ? "" : ` · <b>${num(duty[i], "%")}</b>`}`;
  });
  all(".dial").forEach((canvas) => rotor(canvas, shown[+canvas.dataset.index] ?? 0));
  all("[data-mode=turbo],[data-game-mode=turbo]").forEach((el) => (el.disabled = !caps.turbo || !allowed));
  all("[data-setting=oc] option").forEach((el) => (el.disabled = +el.value > 0 && !allowed));
  all(".batteryNote").forEach((el) => {
    el.hidden = allowed || !caps.turbo;
    el.textContent = t(
      "Turbo requires AC and sufficient charge. Re-enable at 40%.",
      "توربو به برق و شارژ کافی نیاز دارد. با رسیدن شارژ به ۴۰٪ دوباره فعال می‌شود.",
    );
  });
  updatePower(device.readonly ? resources.ac : ac, device.readonly ? resources.battery : battery);
  plotHistory();
}
function updatePower(ac, battery) {
  const power = q("#power");
  const key = [prefs.lang, ac, battery].join("/");
  if (power.dataset.display === key) return;
  power.dataset.display = key;
  power.innerHTML = batterySymbol(battery, ac) + powerLabel(ac) + " " + num(battery, "%");
}
