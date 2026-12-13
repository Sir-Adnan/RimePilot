"use strict";

// Standalone browser preview only. Excluded from the native document.
function startDemo() {
  try {
    const saved = JSON.parse(localStorage.getItem("fc-preview"));
    if (
      saved &&
      Object.hasOwn(themes, saved.theme) &&
      /^#[a-f0-9]{6}$/i.test(saved.accent) &&
      Array.isArray(saved.games) &&
      saved.games.every((g) => profiles.includes(g.mode))
    )
      prefs = saved;
  } catch {}
  receive({
    caps: {
      fans: [true, true],
      sensors: Array(6).fill(true),
      zones: 7,
      effects: true,
      timeout: true,
      watch: true,
      boot: true,
      lcd: true,
      usb: true,
      win: true,
      boost: true,
      oc: true,
      mux: true,
      balanced: true,
      turbo: true,
      eco: true,
    },
    device: {
      vendor: "Acer",
      model: "Predator PT515-51",
      family: "Predator Triton 500",
      provider: "Demo",
      readonly: false,
    },
    state: {
      mode: "balanced",
      fan: ["auto", "auto"],
      pct: [45, 45],
      target: [22, 15],
      oc: 0,
      cap: 1000,
      boost: false,
      watch: true,
      win: true,
      usb: 0,
      timeout: 30,
      lcd: true,
      boot: false,
      effect: 0,
      direction: 2,
      speed: 5,
      brightness: 100,
      color: "#68ddff",
      zones: ["#69ddff", "#9280ff", "#ff77db"],
      ...defaults,
      mux: 1,
      running: 1,
    },
  });
  sample();
  setInterval(() => {
    if (!document.hidden && !device.readonly) sample();
  }, 2000);
}
function sample() {
  const time = Date.now() / 6500;
  const duty = state.target;
  receive({
    samples: [
      Math.round(74 + 3 * Math.sin(time)),
      Math.round(68 + 4 * Math.cos(time)),
      47,
      ...[...duty, duty[1]].map((p, i) => (p ? Math.round(660 + p * (49 + i * 4)) : 0)),
    ],
    duty: [...duty, duty[1]],
    ac: true,
    allowed: true,
    battery: 76,
  });
}
function simulate(key, value) {
  if (key === "mini") {
    receive({ mini: value });
    return;
  }
  const s = structuredClone(state);
  if (["fan", "pct", "zone"].includes(key)) {
    s[key === "zone" ? "zones" : key][value[0]] = value[1];
    if (key === "fan") s.mode = "manual";
  } else if (key === "curve") s[value[0]] = value[1].split(",").map((p) => p.split(":").map(Number));
  else s[key] = value;
  if (key === "oc") s.mode = value === 2 ? "turbo" : "manual";
  if (key === "mode" || key === "fan") s.oc = s.mode === "turbo" ? 2 : 0;
  s.target =
    { balanced: [22, 15], eco: [15, 9], turbo: [100, 100] }[s.mode] ||
    s.fan.map((m, i) => (m === "custom" ? s.pct[i] : m === "auto" ? 34 : 100));
  receive({ state: s, ok: key, force: true });
  sample();
}
