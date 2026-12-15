"use strict";

// The cursor follows actual timestamps. Missing data starts a new path.
const cursors = new WeakMap();
function graph(id, label) {
  return `<div class="graph" dir="ltr" tabindex="0" role="slider" aria-label="${label}" aria-valuemin="0" aria-valuemax="0" aria-valuenow="0">
 <canvas id="${id}" aria-hidden="true"></canvas><span class="guide" hidden></span>
 <span class="readout" hidden></span></div>`;
}

function pathSeries(c, points, bottom, color, dashed) {
  if (!points.length) return;
  const path = new Path2D();
  path.moveTo(...points[0]);
  for (let j = 1; j < points.length; j++) {
    const [px, py] = points[j - 1],
      [x, y] = points[j];
    const bend = (x - px) * 0.34;
    path.bezierCurveTo(px + bend, py, x - bend, y, x, y);
  }
  c.save();
  c.strokeStyle = color;
  c.lineWidth = 2.15;
  if (dashed) c.setLineDash([6, 4]);
  c.lineJoin = "round";
  c.lineCap = "round";
  c.stroke(path);
  const [x, y] = points.at(-1);
  path.lineTo(x, bottom);
  path.lineTo(points[0][0], bottom);
  path.closePath();
  const wash = c.createLinearGradient(0, 0, 0, bottom);
  wash.addColorStop(0, color);
  wash.addColorStop(1, "transparent");
  c.globalAlpha = 0.32;
  c.fillStyle = wash;
  c.fill(path);
  c.globalAlpha = 0.2;
  c.fillStyle = color;
  for (const radius of [6, 3]) {
    c.beginPath();
    c.arc(x, y, radius, 0, tau);
    c.fill();
    c.globalAlpha = 1;
  }
  c.restore();
}

function chartCursor(canvas) {
  const box = canvas.parentElement;
  if (cursors.has(box)) return cursors.get(box);
  const guide = box.querySelector(".guide"),
    tip = box.querySelector(".readout");
  let selected = null,
    pinned = false,
    rows = [],
    format,
    markers,
    position;
  function display() {
    const i = rows.indexOf(selected);
    if (i < 0) {
      pinned = false;
      selected = null;
    }
    tip.hidden = guide.hidden = !selected;
    box.dataset.pinned = String(pinned);
    box.setAttribute("aria-valuemax", Math.max(rows.length - 1, 0));
    box.setAttribute("aria-valuenow", i < 0 ? Math.max(rows.length - 1, 0) : i);
    box.setAttribute(
      "aria-valuetext",
      rows.length ? format(selected || rows.at(-1)) : t("No data", "بدون داده"),
    );
    if (!selected) return;
    const x = position(selected[0]);
    guide.style.left = x + "px";
    guide.innerHTML = markers(selected);
    tip.innerHTML = (pinned ? icon("Pin") : "") + esc(format(selected));
    tip.style.left =
      Math.min(Math.max(0, x - tip.offsetWidth / 2), Math.max(0, box.clientWidth - tip.offsetWidth)) + "px";
  }
  function inspect(e) {
    if (!rows.length) return;
    const x = e.clientX - canvas.getBoundingClientRect().left;
    const distance = (r) => Math.abs(position(r[0]) - x);
    const nearest = rows.reduce((a, b) => (distance(a) < distance(b) ? a : b));
    if (nearest === selected && box.dataset.pinned === String(pinned)) return;
    selected = nearest;
    display();
  }
  function clear() {
    pinned = false;
    selected = null;
    display();
  }
  box.onpointermove = (e) => {
    if (!pinned) inspect(e);
  };
  box.onpointerleave = () => {
    if (!pinned) clear();
  };
  box.onclick = (e) => {
    if (pinned) {
      clear();
      return;
    }
    pinned = true;
    inspect(e);
  };
  box.onfocus = () => {
    if (!selected) {
      selected = rows.at(-1);
      display();
    }
  };
  box.onblur = clear;
  box.onkeydown = (e) => {
    if (e.key === "Escape") {
      clear();
      return;
    }
    if (!rows.length) return;
    const i = selected ? rows.indexOf(selected) : rows.length - 1;
    const next = {
      Home: 0,
      End: rows.length - 1,
      ArrowLeft: i - 1,
      ArrowRight: i + 1,
      ArrowUp: i + 1,
      ArrowDown: i - 1,
    }[e.key];
    if (e.key === "Enter" || e.key === " ") {
      pinned = !pinned;
      selected = pinned ? selected || rows.at(-1) : null;
    } else if (next != null) selected = rows[Math.min(rows.length - 1, Math.max(0, next))];
    else return;
    e.preventDefault();
    display();
  };
  const sync = (data, sx, describe, dots) => {
    markers = dots;
    rows = data;
    position = sx;
    format = describe;
    display();
  };
  cursors.set(box, sync);
  return sync;
}

function timeSeries(canvas, records, channels, now, span, thermal = false) {
  const p = paint(canvas);
  if (!p) return;
  const [c, w, h] = p,
    left = thermal ? 34 : 7,
    right = w - (thermal ? 12 : 7),
    top = 9,
    bottom = h - (thermal ? 26 : 7);
  const rows = records.filter(([time]) => time >= now - span && time <= now);
  const sx = (time) => left + (right - left) * (1 - (now - time) / span);
  const values = rows.flatMap((row) => channels.map((line) => row[line.col])).filter(Number.isFinite);
  const low = thermal ? 0 : Math.max(0, Math.floor((Math.min(100, ...values) - 8) / 10) * 10);
  const high = thermal
    ? Math.max(120, Math.ceil(Math.max(0, ...values) / 20) * 20)
    : Math.min(100, Math.ceil((Math.max(0, ...values) + 8) / 10) * 10);
  const sy = (n) => bottom - ((bottom - top) * (n - low)) / Math.max(1, high - low);
  c.fillStyle = getComputedStyle(canvas).color;
  c.font = "12px Segoe UI";
  c.textAlign = "left";
  for (let i = 0; i <= 4; i++) {
    const y = top + ((bottom - top) * i) / 4;
    if (thermal) c.fillText(Math.round((high * (4 - i)) / 4) + "°", 0, y + 4);
    c.globalAlpha = 0.14;
    c.fillRect(left, y, right - left, 1);
    c.globalAlpha = 1;
  }
  if (thermal) {
    const ticks = w < 400 ? 2 : 5;
    for (let i = 0; i <= ticks; i++) {
      c.textAlign = i === ticks ? "right" : i === 0 ? "left" : "center";
      const seconds = Math.round((span * (ticks - i)) / ticks / 1000);
      c.fillText(
        seconds === 0 ? t("Now", "اکنون") : seconds % 60 ? "−" + seconds + "s" : "−" + seconds / 60 + "m",
        left + ((right - left) * i) / ticks,
        h - 3,
      );
    }
  }
  channels.forEach(({ col, color }, i) => {
    let points = [],
      last = 0;
    const finish = () => {
      pathSeries(c, points, bottom, color, i === 1);
      points = [];
    };
    for (const row of rows) {
      const time = row[0],
        value = row[col];
      if (!Number.isFinite(value) || time - last > 4500) finish();
      if (Number.isFinite(value)) points.push([sx(time), sy(value)]);
      last = time;
    }
    finish();
  });
  const format = (row) =>
    [
      new Date(row[0]).toTimeString().slice(0, 8),
      ...channels.map(
        ({ name, col }) => name + " " + (Number.isFinite(row[col]) ? row[col] + (thermal ? "°C" : "%") : "—"),
      ),
    ].join("   ·   ");
  const dots = (row) =>
    channels
      .map(({ col, color }) =>
        Number.isFinite(row[col]) ? `<i style="top:${sy(row[col])}px;background:${color}"></i>` : "",
      )
      .join("");
  chartCursor(canvas)(rows, sx, format, dots);
  if (values.length && !canvas.dataset.drawn) {
    canvas.dataset.drawn = "yes";
    if (!still())
      canvas.animate([{ clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0)" }], {
        duration: 520,
        easing: "cubic-bezier(.2,.7,.3,1)",
      });
  }
}
function plotUsage() {
  all(".usage canvas").forEach((el, i) => {
    const color = getComputedStyle(el.closest(".block").querySelector(".chip svg")).color;
    timeSeries(
      el,
      usageTrail,
      [{ col: i + 1, color, name: i ? "RAM" : "CPU" }],
      usageTrail.at(-1)?.[0] ?? Date.now(),
      60000,
    );
  });
}

let thermalSpan = 300000;
function plotHistory() {
  if (!q("#chart") || q("#chart").hidden) return;
  const now = Date.now();
  summarizeHistory(now);
  timeSeries(
    q("#history-chart"),
    historyData,
    ["CPU", "GPU"].map((name, i) => ({
      col: i + 1,
      name,
      color: getComputedStyle(q(i ? ".gpu-line" : ".cpu-line")).color,
    })),
    now,
    thermalSpan,
    true,
  );
}
root.addEventListener("click", (e) => {
  const control = e.target.closest("[data-span]");
  if (!control) return;
  thermalSpan = Number(control.dataset.span);
  all("[data-span]").forEach((b) => b.setAttribute("aria-pressed", String(b === control)));
  q("#history-chart").removeAttribute("data-drawn");
  plotHistory();
});
