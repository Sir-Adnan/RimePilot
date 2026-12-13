"use strict";
function paint(canvas) {
  const w = canvas.clientWidth,
    h = canvas.clientHeight,
    s = Math.min(devicePixelRatio || 1, 2);
  if (!w || !h) return;
  if (canvas.width !== Math.round(w * s) || canvas.height !== Math.round(h * s)) {
    canvas.width = Math.round(w * s);
    canvas.height = Math.round(h * s);
  }
  const c = canvas.getContext("2d");
  c.setTransform(s, 0, 0, s, 0, 0);
  c.clearRect(0, 0, w, h);
  return [c, w, h];
}
function ribbon() {
  const p = paint(q(".field"));
  if (!p) return;
  const [c, w, h] = p,
    fx = w < 530 ? 0.84 : 0.77,
    scale = Math.min(w, h * 3.35),
    ink = tone.map(Math.round).join(","),
    tint = (a) => "rgba(" + ink + "," + a + ")";
  c.translate(fx * w, h * 0.5);
  c.scale(scale, h);
  const halo = c.createRadialGradient(0, 0, 0, 0, 0, 0.54);
  halo.addColorStop(0, tint(0.26));
  halo.addColorStop(0.5, tint(0.065));
  halo.addColorStop(1, tint(0));
  c.fillStyle = halo;
  c.fillRect(-1, -1, 2, 2);
  c.setTransform(canvasRatio(p), 0, 0, canvasRatio(p), 0, 0);
  c.translate(fx * w, h * 0.5);
  let seed = 72;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < 520; i++) {
    let x = (rand() - 0.56) * scale,
      y = (rand() - 0.5) * h,
      r = rand() * 1.35;
    c.fillStyle = tint(rand() * 0.6);
    c.fillRect(x, y, r, r);
  }
  c.globalCompositeOperation = "lighter";
  const phase = (progress - 1) * 0.085;
  for (let band = 0; band < 2; band++) {
    const size = band ? 44 : 84;
    for (let j = 0; j <= size; j++) {
      const t = j / size;
      c.beginPath();
      for (let i = 0; i <= 154; i++) {
        const u = i / 154 - 0.63,
          x = u * scale;
        const bell = (at, s) => Math.exp(-(((u - at) / s) ** 2));
        const y =
          band === 0
            ? 0.22 +
              0.21 * (t - 0.5) -
              (0.54 + 0.11 * t) * bell(0.045 + 0.12 * (t - 0.5) + phase, 0.133 + 0.053 * t) +
              0.18 * bell(-0.19 + 0.1 * t, 0.12) -
              0.15 * bell(0.36, 0.115)
            : 0.27 -
              0.48 * t +
              (0.16 + 0.14 * t) * Math.sin(10 * u + 0.56 + t * 1.1 - phase * 8) +
              0.12 * Math.sin(5 * u + 2 * t);
        if (i === 0) c.moveTo(x, y * h);
        else c.lineTo(x, y * h);
      }
      c.lineWidth = j % 9 === 0 ? 1.3 : 0.75;
      c.strokeStyle = tint((band ? 0.115 : 0.19) + 0.13 * Math.pow(Math.cos(t * PI * 2), 6));
      if (j === 0 || j === size) {
        c.strokeStyle = tint(0.64);
        c.shadowBlur = 9;
        c.shadowColor = tint(0.95);
      }
      c.stroke();
      c.shadowBlur = 0;
    }
  }
  c.globalCompositeOperation = "source-over";
}
function canvasRatio(p) {
  return p[0].canvas.width / p[1];
}
function rotor(canvas, amount) {
  const p = paint(canvas);
  if (!p) return;
  const [c, w, h] = p,
    ink = "rgb(" + tone.map(Math.round).join(",") + ")";
  c.translate(w / 2, h / 2);
  c.scale(w / 120, h / 120);
  const circle = (r, fill) => {
    c.beginPath();
    c.arc(0, 0, r, 0, tau);
    c.fillStyle = fill;
    c.fill();
  };
  const steel = c.createLinearGradient(-32, -39, 29, 46);
  ["#78889e", "#283546", "#101a28", "#49596e"].forEach((v, i) => steel.addColorStop(i / 3, v));
  circle(59, "#0b1019");
  circle(53, steel);
  circle(51, "#050b11");
  c.save();
  c.rotate(angle);
  for (let i = 0; i < 27; i++) {
    c.rotate(tau / 27);
    const blade = c.createLinearGradient(0, -9, 17, -45);
    blade.addColorStop(0, "#142130");
    blade.addColorStop(0.43, "#344253");
    blade.addColorStop(0.81, "#526276");
    blade.addColorStop(1, "#16212d");
    c.beginPath();
    c.moveTo(-2, -12);
    c.bezierCurveTo(1, -19, 9, -39, 23, -42);
    c.quadraticCurveTo(29, -38, 30, -36);
    c.bezierCurveTo(16, -35, 7, -23, 2, -12);
    c.closePath();
    c.fillStyle = blade;
    c.fill();
    c.strokeStyle = "#94abc557";
    c.lineWidth = 0.55;
    c.stroke();
  }
  c.restore();
  circle(15, steel);
  circle(13, "#0f1620");
  circle(10, steel);
  circle(8.8, "#202c3b");
  circle(3, ink);
  for (let j = 0; j < 72; j++) {
    c.save();
    c.rotate((j * tau) / 72);
    c.fillStyle = j < Math.round((72 * amount) / 100) ? ink : "#455263";
    c.fillRect(-1, -58, 2, 4);
    c.restore();
  }
}
function draw() {
  if (page !== "overview" || !visible || mini) return;
  ribbon();
  all(".dial").forEach((d) => rotor(d, shown[+d.dataset.index]));
}
