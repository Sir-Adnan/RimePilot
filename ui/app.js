"use strict";

function navigation() {
  renderCaption();
  const pages = pageNames();
  if (device.readonly) {
    delete pages.cooling;
    delete pages.lighting;
    delete pages.performance;
    delete pages.system;
  } else {
    if (!caps.fans.some(Boolean)) delete pages.cooling;
    if (!caps.effects) delete pages.lighting;
  }
  if (!pages[page]) page = "overview";
  q("#logo").innerHTML = icon("Snowflake");
  q("#lang").textContent = fa() ? "EN" : "فارسی";
  q("#compact").innerHTML = icon(mini ? "Maximize2" : "Minimize2");
  q("#compact").setAttribute("aria-label", mini ? t("Restore", "بازگشت") : t("Quick panel", "پنل سریع"));
  q("#compact").title = q("#compact").getAttribute("aria-label") + " · Ctrl+Shift+M";
  q("#tray").innerHTML = icon("Tray");
  q("#tray").title = t("Hide to system tray", "انتقال به کنار ساعت") + " · Ctrl+Shift+H";
  q("#tray").setAttribute("aria-label", q("#tray").title);
  q("#compact").hidden = !!device.readonly;
  q("nav").innerHTML =
    Object.entries(pages)
      .map(
        ([key, [text, glyph]]) =>
          `<button data-page="${key}" aria-pressed="${page === key}">${icon(glyph)}${text}</button>`,
      )
      .join("") + '<span class="marker"></span>';
  q("nav [data-page=settings]").title = t("Settings", "تنظیمات") + " · Ctrl+,";
  q("#connection").innerHTML =
    icon("Monitor") +
    `<bdi>${esc(device.model)}</bdi>` +
    (demo ? `<span class="demo">${t("DEMO", "نمایشی")}</span>` : "");
}
function layout() {
  const active = q("nav [aria-pressed=true]");
  if (active) {
    q(".marker").style.width = active.offsetWidth + "px";
    q(".marker").style.transform = `translateX(${active.offsetLeft}px)`;
  }
  if (q(".field")) draw();
  drawCurve();
  plotUsage();
  plotHistory();
}
function render(animate = true) {
  if (!state) return;
  const main = q("main"),
    focus = document.activeElement?.dataset.setting;
  cancelAnimationFrame(waveFrame);
  cancelAnimationFrame(frame);
  clearInterval(fanTimer);
  theme();
  root.classList.toggle("mini", mini);
  navigation();
  const pages = {
    overview,
    cooling,
    performance: performancePage,
    lighting,
    system: systemPage,
    settings: settingsPage,
  };
  main.innerHTML = mini ? quickPanel() : pages[page]();
  if (q("#curve")) bindCurve();
  if (q(".keys")) previewLight();
  if (q("#language")) q("#language").onchange = (e) => changePrefs("lang", e.target.value);
  if (q("#games"))
    q("#games").onsubmit = (e) => {
      e.preventDefault();
      const name = q("#games input").value.trim(),
        mode = q("#games select").value;
      if (!name || prefs.games.length >= 32) return;
      prefs.games = prefs.games.filter((g) => g.name !== name);
      prefs.games.push({ name, mode });
      savePrefs();
      render(false);
    };
  if (!device.readonly) animateMode(false);
  updateTargets();
  updateReadings();
  updateUsage();
  layout();
  spin();
  if (focus) q(`[data-setting="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
  if (animate && !still())
    main.animate(
      [
        { opacity: 0.35, transform: "translateY(7px)" },
        { opacity: 1, transform: "none" },
      ],
      { duration: 200, easing: "ease-out" },
    );
}
function updateTargets() {
  all("[data-target]").forEach(
    (el) =>
      (el.innerHTML = state.fallback ? t("Auto", "خودکار") : num(state.target[+el.dataset.target], "%")),
  );
  q("#warning").hidden = !state.fallback;
  q("#warning").textContent = t(
    "Temperature unavailable. Firmware is controlling the fans.",
    "دمای حسگر در دسترس نیست. کنترل فن‌ها به دستگاه سپرده شد.",
  );
}
function receive(data) {
  if ("frame" in data) setCaption(data);
  if (data.caps) {
    probe = "";
    telemetry = { samples: [], duty: [], allowed: false };
    if (data.device.readonly) {
      historyData.length = 0;
      draft = null;
      mini = false;
      page = "overview";
    }
    caps = data.caps;
    device = data.device;
    if (data.prefs) prefs = data.prefs;
  }
  if ("visible" in data) {
    visible = data.visible;
    if (!visible) {
      resources = {};
      usageTrail.length = 0;
      if (device.readonly) {
        telemetry = { samples: [], duty: [], allowed: false };
        if (state) updateReadings();
      }
      updateUsage();
    }
    if (state) {
      theme();
      spin();
      if (visible) layout();
    }
  }
  if (data.mini != null) {
    mini = data.mini;
    render();
  }
  if (data.ok) {
    if (data.ok === "curve") draft = null;
    toast(data.note || t("Changes saved", "تغییرات ذخیره شد"), !!data.note);
  }
  if (data.error && state) render(false);
  if (data.error)
    toast(
      data.error === "tray"
        ? t(
            "System tray unavailable. Try again shortly.",
            "آیکون کنار ساعت در دسترس نیست. کمی بعد دوباره تلاش کنید.",
          )
        : data.error === "save"
          ? t("Could not save changes", "ذخیرهٔ تغییرات ممکن نیست")
          : t("Unable to apply", "اعمال تغییر ممکن نیست") + " · " + data.error,
      true,
    );
  if (data.state) {
    const prev = state;
    state = data.state;
    if (!prev || data.caps) {
      render();
      if (!demo && data.test) host.postMessage(["mounted", document.querySelectorAll(".dial").length]);
    } else if (mini || page === "overview") {
      if (prev.mode !== state.mode) animateMode(true);
      updateTargets();
    } else if (
      Object.keys(state).some(
        (k) => k !== "target" && k !== "fallback" && JSON.stringify(state[k]) !== JSON.stringify(prev[k]),
      ) ||
      data.force ||
      data.error ||
      (page === "cooling" && !draft)
    )
      render(false);
    else updateTargets();
  }
  monitorData(data);
  if (data.samples && (!data.probe || (device.readonly && !device.pending && visible))) {
    telemetry = data;
    if (!device.readonly || data.probe === "stream" || data.probe === "lost")
      historyData.push([Date.now(), ...data.samples.slice(0, 2)]);
    if (historyData.length > 151) historyData.shift();
    if (state) updateReadings();
  }
  if (
    data.status &&
    !["Ready", "Settings restored"].includes(data.status) &&
    !data.status.startsWith("Fans:")
  ) {
    const messages = {
      "Turbo on": "توربو روشن شد",
      "Turbo off": "توربو خاموش شد",
      "Eco off": "حالت اقتصادی خاموش شد",
      "Balanced off": "حالت متعادل خاموش شد",
      "Overclocking resumed": "اورکلاک از سر گرفته شد",
      "Turbo stopped: on battery or low battery": "توربو به دلیل وضعیت برق یا شارژ باتری متوقف شد",
      "Overclocking paused: on battery or low battery": "اورکلاک به دلیل وضعیت برق یا شارژ باتری متوقف شد",
      "Turbo on (button)": "توربو با کلید دستگاه روشن شد",
      "Turbo off (button)": "توربو با کلید دستگاه خاموش شد",
    };
    toast(fa() ? messages[data.status] || data.status : data.status);
  }
}
root.addEventListener("click", (event) => {
  const b = event.target.closest("button");
  if (!b || b.disabled || !state) return;
  const d = b.dataset;
  if (b.id === "enable" && device.canEnable && !device.pending) send("enable", true);
  else if (b.id === "retry-sensors") send("retrySensors", true);
  else if (b.id === "select-report") {
    q("textarea").focus();
    q("textarea").select();
  } else if (d.page) {
    page = d.page;
    render();
    window.scrollTo(0, 0);
  } else if (d.mode) send("mode", state.mode === d.mode ? "manual" : d.mode);
  else if (d.fan) leaveProfile(() => send("fan", [+d.id, d.fan]));
  else if (d.game) send("mode", prefs.games[+d.game].mode);
  else if (d.delete)
    confirmAction(t("Remove profile?", "حذف پروفایل؟"), prefs.games[+d.delete].name, () => {
      prefs.games.splice(+d.delete, 1);
      savePrefs();
      render(false);
    });
  else if (d.theme) changePrefs("theme", d.theme);
  else if (b.id === "window-settings") {
    q(".desktop").scrollIntoView({ behavior: still() ? "instant" : "smooth", block: "center" });
    q("[data-setting=closeTray]").focus({ preventScroll: true });
  } else if (b.id === "lang") changePrefs("lang", fa() ? "en" : "fa");
  else if (b.id === "compact") send("mini", !mini);
  else if (b.id === "preview") previewLight();
  else if (b.id === "history") {
    q("#chart").hidden = !q("#chart").hidden;
    b.setAttribute("aria-expanded", String(!q("#chart").hidden));
    plotHistory();
    if (!q("#chart").hidden)
      q("#chart").scrollIntoView({ behavior: still() ? "instant" : "smooth", block: "nearest" });
  }
});
root.addEventListener("change", (e) => {
  if (e.target.dataset.setting) changeSetting(e.target);
});
root.addEventListener("input", (e) => {
  const el = e.target;
  if (el.type === "range") el.parentElement.querySelector("output").textContent = el.value + el.dataset.unit;
  if (q(".keys") && ["range", "color"].includes(el.type)) previewLight();
});
new ResizeObserver(layout).observe(root);
reduced.addEventListener("change", () => render(false));
document.addEventListener("visibilitychange", () => {
  if (state) {
    theme();
    spin();
  }
});
root.addEventListener("pointermove", (e) => {
  if (still()) return;
  const panel = e.target.closest(".block");
  if (!panel) return;
  const rect = panel.getBoundingClientRect();
  panel.style.setProperty("--x", e.clientX - rect.left + "px");
  panel.style.setProperty("--y", e.clientY - rect.top + "px");
});
if (demo) startDemo();
else {
  host.addEventListener("message", (event) => receive(event.data));
  host.postMessage(["ready", null]);
}
