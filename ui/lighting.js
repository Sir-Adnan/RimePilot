"use strict";

let waveFrame = 0;
function lighting() {
  const effects = [
    t("Static", "ثابت"),
    t("Breathing", "تنفسی"),
    t("Neon", "نئون"),
    t("Wave", "موج"),
    t("Shifting", "تغییر رنگ"),
    t("Zoom", "بزرگ‌نمایی"),
  ];
  const keyboard = ["~1234567890-=⌫", "⇥QWERTYUIOP[]", "⇪ASDFGHJKL;↵", "⇧ZXCVBNM,./⇧", "⌃⊞⌥ ⌥⌃←↑↓→"]
    .map(
      (row) =>
        `<div class="keyrow">${Array.from(row)
          .map((k) => `<span style="flex-grow:${k === " " ? 6 : "⇧⇥⌫↵⇪".includes(k) ? 1.7 : 1}">${k}</span>`)
          .join("")}</div>`,
    )
    .join("");
  const colors = state.zones
    .map((value, i) =>
      caps.zones & (1 << i)
        ? `<label class="zone">${i + 1}<input type="color" data-setting="zone${i}" value="${value}"></label>`
        : "",
    )
    .join("");
  let controls = select(
    "effect",
    t("Effect", "افکت"),
    effects.map((e, i) => [i, e]),
  );
  if (!state.effect)
    controls += row(t("Zone colors", "رنگ ناحیه‌ها"), `<div class="rp-row spread" dir="ltr">${colors}</div>`);
  if ([1, 2, 5].includes(state.effect))
    controls += row(
      t("Effect color", "رنگ افکت"),
      `<input aria-label="${t("Effect color", "رنگ افکت")}" type="color" data-setting="color" value="${state.color}">`,
    );
  if ([3, 5].includes(state.effect))
    controls += select("direction", t("Direction", "جهت"), [
      [1, t("Right to left", "راست به چپ")],
      [2, t("Left to right", "چپ به راست")],
    ]);
  controls += slider("brightness", t("Brightness", "روشنایی"), state.brightness, 0, 100, 25, "%");
  if (state.effect) controls += slider("speed", t("Speed", "سرعت"), state.speed, 1, 9, 1);
  return (
    heading(
      t("Keyboard lighting", "نورپردازی کیبورد"),
      state.effect
        ? `<button class="go" id="preview">${icon("Play")}${t("Replay", "تکرار پیش‌نمایش")}</button>`
        : "",
    ) +
    `<div class="keys" dir="ltr" aria-label="${t("Effect preview", "پیش‌نمایش افکت")}">${keyboard}</div><div class="block low">${controls}</div>`
  );
}
function previewLight() {
  cancelAnimationFrame(waveFrame);
  if (!q(".keys")) return;
  const keys = all(".keyrow span"),
    start = performance.now(),
    speed = Number(q("[data-setting=speed]")?.value ?? 5);
  const zones = all(".zone input").map((el) => el.value),
    color = q("[data-setting=color]")?.value ?? state.color;
  const positions = keys.map((k) => (k.offsetLeft + k.clientWidth / 2) / k.parentElement.clientWidth);
  const intensity = +q("[data-setting=brightness]").value / 100;
  q(".keys").style.opacity = 0.32 + 0.68 * intensity;
  function update(now) {
    const f = still() || !state.effect ? 1 : Math.min(1, (now - start) / (3300 - speed * 245));
    keys.forEach((k, i) => {
      const x = positions[i],
        position = state.direction === 1 ? 1 - x : x;
      const hue = (180 + 360 * f) % 360;
      const palette = [
        zones[Math.floor(x * zones.length)],
        color,
        color,
        `hsl(${hue - position * 190} 100% 73%)`,
        `hsl(${hue} 95% 70%)`,
        color,
      ];
      const opacity = [
        1,
        0.3 + 0.7 * Math.cos(f * PI) ** 2,
        0.55 + 0.45 * Math.sin(8 * PI * f) ** 2,
        1,
        1,
        0.3 + 0.7 * Math.cos((position - f) * PI) ** 2,
      ];
      k.style.color = intensity ? palette[state.effect] : "#677185";
      k.style.opacity = opacity[state.effect];
    });
    if (f < 1) waveFrame = requestAnimationFrame(update);
  }
  update(start);
}
