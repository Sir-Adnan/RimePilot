"use strict";

const desktopDefaults = { closeTray: true, minimizeTray: false, rememberSize: true };

function desktopSettings() {
  const options = { ...desktopDefaults, ...prefs };
  return `<section class="block low desktop">
    <div class="rp-row rp-heading">${icon("Monitor")}${t("Window & system tray", "پنجره و کنار ساعت")}</div>
    ${toggle(
      "closeTray",
      t("Close to tray", "با بستن، به کنار ساعت منتقل شود"),
      t(
        "Keep active fan curves running when you close the window.",
        "با بستن پنجره، منحنی‌های فعال فن به کار ادامه می‌دهند.",
      ),
      options.closeTray,
    )}
    ${toggle(
      "minimizeTray",
      t("Minimize to tray", "با کوچک‌کردن، به کنار ساعت منتقل شود"),
      t("Hide the taskbar button when minimized.", "دکمهٔ برنامه در نوار وظیفه پنهان می‌شود."),
      options.minimizeTray,
    )}
    ${toggle(
      "rememberSize",
      t("Remember window size", "اندازهٔ پنجره ذخیره شود"),
      t("Restore the last size or start maximized.", "برنامه با اندازهٔ قبلی یا در حالت بزرگ‌شده باز می‌شود."),
      options.rememberSize,
    )}
    <div class="desktop-actions">
      <button class="quiet" id="reset-window">${icon("RotateCcw")}${t("Reset window", "بازنشانی پنجره")}</button>
      <button class="quiet" id="to-tray">${icon("Tray")}${t("Hide to tray", "انتقال به کنار ساعت")}</button>
      <button class="quiet" id="quit">${icon("X")}${t("Exit RimePilot", "خروج از رایم‌پایلوت")}</button>
    </div>
    <p class="fine">${demo ? t("Preview only. Window and tray actions require the Windows app.", "این بخش نمایشی است. عملکرد پنجره و آیکون کنار ساعت در نسخهٔ ویندوز در دسترس است.") : t("Click the tray icon to reopen. Right-click for more actions.", "برای بازگشت روی آیکون کنار ساعت کلیک کنید. برای گزینه‌های بیشتر راست‌کلیک کنید.")}</p>
  </section>`;
}

function desktopAction(action) {
  if (demo) {
    toast(t("Available in the Windows app", "در نسخهٔ ویندوز در دسترس است"));
    return;
  }
  if (action === "exit") {
    confirmAction(
      t("Exit RimePilot?", "خروج از رایم‌پایلوت؟"),
      t(
        "This ends the session. To keep active curves running, hide to the tray instead.",
        "نشست برنامه پایان می‌یابد. برای ادامهٔ کار منحنی‌های فعال، برنامه را به کنار ساعت منتقل کنید.",
      ),
      () => send("exit", true),
      t("Exit", "خروج"),
    );
    return;
  }
  send(action, true);
}

root.addEventListener("click", (event) => {
  if (!state) return;
  switch (event.target.closest("button")?.id) {
    case "tray":
    case "to-tray":
      desktopAction("tray");
      break;
    case "reset-window":
      desktopAction("resetWindow");
      break;
    case "quit":
      desktopAction("exit");
      break;
  }
});

document.addEventListener("keydown", (event) => {
  if (!state || event.defaultPrevented || event.repeat || event.isComposing || q("dialog").open) return;
  if (event.code === "Escape" && mini) send("mini", false);
  if (!event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.code === "Comma" && !mini && !event.shiftKey) q("nav [data-page=settings]").click();
  else if (event.code === "KeyH" && event.shiftKey) desktopAction("tray");
  else if (event.code === "KeyM" && event.shiftKey && !device.readonly) send("mini", !mini);
  else return;
  event.preventDefault();
});

let frameEnabled = demo,
  maximized = false;
function setCaption(data) {
  if (frameEnabled === data.frame && maximized === data.maximized) return;
  frameEnabled = data.frame;
  maximized = data.maximized;
  renderCaption();
}
function renderCaption() {
  root.classList.toggle("custom-frame", frameEnabled);
  q(".caption").hidden = !frameEnabled;
  if (!frameEnabled) return;
  for (const [name, glyph, text] of [
    ["minimize", "WindowDown", t("Minimize", "کوچک کردن")],
    [
      "maximize",
      maximized ? "WindowBack" : "WindowFull",
      maximized ? t("Restore window", "اندازهٔ قبلی") : t("Maximize", "بزرگ کردن"),
    ],
    ["close", "X", t("Close", "بستن")],
  ]) {
    const button = q("#" + name);
    button.innerHTML = icon(glyph);
    button.title = text;
    button.setAttribute("aria-label", text);
    button.onclick = () => desktopAction(name);
  }
  q("#maximize").hidden = mini;
}
