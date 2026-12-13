"use strict";

const defaults = {
  balanced: [
    [60, 10],
    [70, 16],
    [80, 32],
    [87, 62],
    [92, 100],
  ],
  eco: [
    [65, 7],
    [75, 16],
    [85, 35],
    [90, 100],
  ],
};
let selectedCurve = "balanced",
  draft = null;
function cooling() {
  const names = { auto: t("Auto", "خودکار"), max: t("Max", "حداکثر"), custom: t("Custom", "دستی") };
  const panels = caps.fans
    .map((supported, i) => {
      if (!supported) return "";
      const manual = state.mode === "manual",
        curve = ["balanced", "eco"].includes(state.mode);
      const label = manual ? names[state.fan[i]] : modeName(state.mode);
      const editable = manual && state.fan[i] === "custom";
      return block(`<div class="rp-row spread"><span class="rp-heading">${i ? t("GPU fans", "فن‌های گرافیک") : t("CPU fan", "فن پردازنده")}</span><span class="tag">${label}</span></div>
  <div class="fanOptions">${Object.entries(names)
    .map(
      ([key, value]) =>
        `<button data-fan="${key}" data-id="${i}" aria-pressed="${manual && state.fan[i] === key}">${value}</button>`,
    )
    .join("")}</div>
  ${editable ? slider("pct" + i, t("Fan duty", "توان فن"), state.pct[i], 0, 100, 1, "%") : `<div class="rp-row spread fine">${curve ? t("Curve target", "هدف منحنی") : t("Measured speed", "سرعت فعلی")}<span dir="ltr" ${curve ? `data-target="${i}"` : `data-rpm="${i}"`}></span></div>`}`);
    })
    .join("");
  return (
    heading(
      t("Fan controls", "کنترل فن‌ها"),
      `<button class="tag" data-page="overview">${modeName(state.mode)}</button>`,
    ) +
    `<div class="pair">${panels}</div>
 ${caps.boost ? `<div class="block low">${toggle("boost", "CoolBoost", t("Stronger cooling in Auto mode", "خنک‌سازی قوی‌تر در حالت خودکار"))}</div>` : ""}
 <div class="block low"><div class="rp-row spread"><div class="rp-heading">${t("Fan curve", "منحنی فن")}</div>
 <select id="curveMode" aria-label="${t("Edit curve", "ویرایش منحنی")}">${["balanced", "eco"].map((m) => `<option value="${m}" ${m === selectedCurve ? "selected" : ""}>${modeName(m)}</option>`).join("")}</select></div>
 <div class="fine">${t("Drag a point or use arrow keys. The last point stays at 100%.", "نقطه‌ها را بکشید یا از کلیدهای جهت استفاده کنید. نقطهٔ آخر روی ۱۰۰٪ ثابت است.")}</div>
 <div id="plot" dir="ltr"><canvas id="curve"></canvas><div id="points"></div></div>
 <div class="rp-row spread"><button class="quiet" id="reset">${icon("RotateCcw")}${t("Defaults", "پیش‌فرض")}</button>
 <button class="confirm" id="apply-curve">${icon("Save")}${t("Save curve", "ذخیرهٔ منحنی")}</button></div></div>`
  );
}
function curveLayout() {
  const p = paint(q("#curve"));
  if (!p) return;
  const [c, w, h] = p,
    x = (n) => 40 + ((n - 40) / 55) * (w - 63),
    y = (n) => h - 32 - ((h - 62) * n) / 100;
  return { x, y, c, w, h };
}
function drawCurve() {
  if (!q("#curve") || !draft) return;
  const layout = curveLayout();
  if (!layout) return;
  const { x, y, c, w, h } = layout;
  c.fillStyle = getComputedStyle(q(".fine")).color;
  c.font = "12px Segoe UI";
  c.textAlign = "right";
  for (let n = 0; n <= 100; n += 25) {
    c.fillText(n + "%", 34, y(n) + 4);
    c.fillRect(40, y(n), w - 63, 0.35);
  }
  c.textAlign = "center";
  for (const n of [40, 55, 70, 85, 95]) c.fillText(n + "°", x(n), h - 7);

  c.strokeStyle = getComputedStyle(q(".tag")).color;
  c.lineWidth = 2;
  c.beginPath();
  c.moveTo(x(40), y(0));
  c.lineTo(x(draft[0][0]), y(0));
  draft.forEach(([temp, pct]) => c.lineTo(x(temp), y(pct)));
  c.lineTo(x(95), y(100));
  c.stroke();
  c.lineTo(x(95), y(0));
  c.closePath();
  const grad = c.createLinearGradient(0, 0, 0, h);
  grad.addColorStop(0, c.strokeStyle);
  grad.addColorStop(1, "transparent");
  c.fillStyle = grad;
  c.globalAlpha = 0.21;
  c.fill();
  c.globalAlpha = 1;
  all("#points button").forEach((el, i) => {
    const [a, b] = draft[i];
    el.style.left = x(a) + "px";
    el.style.top = y(b) + "px";
    const text = `${a}°C · ${b}%`;
    el.setAttribute("aria-label", text);
    el.dataset.value = text;
    el.classList.toggle("edge", x(a) > w - 55);
  });
  q("#apply-curve").disabled = JSON.stringify(draft) === JSON.stringify(state[selectedCurve]);
}
function adjustPoint(i, x, y) {
  const clamp = (v, min, max) => Math.max(min, Math.min(max, Math.round(v)));
  const prev = draft[i - 1],
    next = draft[i + 1];
  draft[i] = [
    clamp(x, (prev?.[0] ?? 39) + 1, (next?.[0] ?? 96) - 1),
    next ? clamp(y, prev?.[1] ?? 0, next[1]) : 100,
  ];
  drawCurve();
}
function bindCurve() {
  draft ??= structuredClone(state[selectedCurve]);
  q("#points").innerHTML = draft.map(() => "<button></button>").join("");
  all("#points button").forEach((el, i) => {
    el.onpointerdown = (e) => {
      el.setPointerCapture(e.pointerId);
      el.focus();
    };
    el.onpointermove = (e) => {
      if (!el.hasPointerCapture(e.pointerId)) return;
      const r = q("#curve").getBoundingClientRect();
      adjustPoint(
        i,
        40 + ((e.clientX - r.left - 40) * 55) / (r.width - 63),
        ((r.bottom - e.clientY - 32) * 100) / (r.height - 62),
      );
    };
    el.onkeydown = (e) => {
      const delta = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
      if (delta) {
        e.preventDefault();
        adjustPoint(i, draft[i][0] + delta[0], draft[i][1] + delta[1]);
      }
    };
  });
  q("#curveMode").onchange = (e) => {
    selectedCurve = e.target.value;
    draft = null;
    bindCurve();
  };
  q("#reset").onclick = () => {
    draft = structuredClone(defaults[selectedCurve]);
    bindCurve();
  };
  q("#apply-curve").onclick = () => send("curve", [selectedCurve, draft.map((p) => p.join(":")).join(",")]);
  drawCurve();
}
