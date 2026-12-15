const { chromium } = require("playwright"),
  assert = require("node:assert/strict");
(async () => {
  const browser = await chromium.launch({
    channel: process.env.FC_BROWSER || "msedge",
    headless: true,
    args: ["--disable-background-networking"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 1090, height: 815 }, colorScheme: "dark" });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (e) => {
      console.error(e.stack);
      errors.push(e.message);
    });
    page.on("console", (m) => {
      if (m.type() === "error") console.log(m.text());
    });
    const shot = async (key) => {
      if (!process.env.FC_SHOTS) return;
      await page.waitForTimeout(850);
      await page.screenshot({ path: "target/" + key + ".png", fullPage: true });
    };
    const click = (sel) => page.locator(sel).first().click();
    await page.goto(require("url").pathToFileURL(process.cwd() + "/ui/index.html").href);
    assert.equal(await page.locator("html").getAttribute("lang"), "en");
    await shot("default");
    assert.equal(await page.locator(".caption button:visible").count(), 3);
    await page.evaluate(() => receive({ frame: true, maximized: true }));
    assert.equal(await page.locator("#maximize").getAttribute("aria-label"), "Restore window");
    await page.evaluate(() => receive({ frame: false, maximized: false }));
    assert(!(await page.isVisible(".caption")));
    await page.evaluate(() => receive({ frame: true, maximized: false }));
    const graph = page.locator(".usage .graph").first();
    await graph.hover({ position: { x: 100, y: 32 } });
    const tip = graph.locator(".readout");
    assert.match(await tip.textContent(), /\d\d:\d\d:\d\d.*CPU.*%/);
    await graph.click({ position: { x: 100, y: 32 } });
    const pinned = await tip.textContent();
    await page.mouse.move(0, 0);
    await page.evaluate(() => sample());
    assert(await tip.isVisible());
    assert.equal(await tip.textContent(), pinned);
    await graph.press("ArrowLeft");
    assert.notEqual(await tip.textContent(), pinned);
    await graph.press("Escape");
    assert(!(await tip.isVisible()));
    await click("#battery-dial");
    assert.equal(await page.locator("#battery-dial").getAttribute("aria-pressed"), "true");
    assert.match(await page.locator("#charge-info").textContent(), /76%/);
    await click("#history");
    await click("[data-span='60000']");
    assert.equal(await page.locator("[data-span='60000']").getAttribute("aria-pressed"), "true");
    await click("[data-span='300000']");
    await click("#history-chart");
    assert.match(await page.locator("#chart .readout").textContent(), /CPU.*°C.*GPU.*°C/);
    await page.evaluate(() => window.scrollTo(0, 0));
    await shot("charts");
    await click("#history");
    await page.evaluate(() => window.scrollTo(0, 0));
    await click("#lang");
    await page.reload();
    await page.evaluate(() => window.scrollTo(0, 0));
    await shot("fa");
    assert.equal(await page.locator("html").getAttribute("dir"), "rtl");
    await click("#history");
    assert(await page.isVisible("#chart"));
    assert.equal(await page.locator("#stats b").count(), 6);
    assert.deepEqual(
      await page.evaluate(() =>
        temperatureStats(
          [
            [0, 99],
            [1000, 44],
            [2000, null],
            [3000, 64],
          ],
          0,
          301000,
        ),
      ),
      [44, 54, 64],
    );
    assert.deepEqual(await page.evaluate(() => temperatureStats([], 1, 10000)), [null, null, null]);
    await page.keyboard.press("Control+Shift+m");
    assert(await page.isVisible(".quick"));
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+Comma");
    await click("#window-settings");
    assert(await page.isChecked("[data-setting=closeTray]"));
    assert(!(await page.isChecked("[data-setting=minimizeTray]")));
    await click("[data-setting=minimizeTray]");
    await click("[data-setting=closeTray]");
    await page.reload();
    await click("[data-page=settings]");
    assert(await page.isChecked("[data-setting=minimizeTray]"));
    assert(!(await page.isChecked("[data-setting=closeTray]")));
    await click("[data-setting=minimizeTray]");
    await click("[data-setting=closeTray]");
    await click("#tray");
    assert(await page.isVisible("#toast"));
    await click("[data-page=overview]");
    await click("[data-mode=turbo]");
    await click("[data-page=cooling]");
    await shot("cool");
    await click("[data-fan=custom]");
    await click("dialog .quiet");
    assert.equal(await page.locator("[data-setting=pct0]").count(), 0);
    await click("[data-fan=custom]");
    await click("dialog .confirm");
    await page.locator("[data-setting=pct0]").press("ArrowRight");
    await page.locator("#points button").first().press("ArrowUp");
    await click("#apply-curve");
    await click("[data-page=performance]");
    await page.fill("#games input", "Portal 2");
    await click("#games button");
    await click("[data-game]");
    await click("[data-page=lighting]");
    await page.selectOption("[data-setting=effect]", "3");
    await shot("lighting");
    await click("[data-page=settings]");
    for (const id of ["forest", "violet", "ember", "carbon", "ice", "snow"])
      await click("[data-theme=" + id + "]");
    await page.waitForTimeout(2300);
    await shot("settings");
    await click("#lang");
    await click("[data-page=overview]");
    await page.reload();
    assert.equal(await page.locator("html").getAttribute("dir"), "ltr");
    await shot("en");
    await click("#compact");
    await shot("mini");
    await click("#compact");
    for (const w of [1060, 966, 800, 610, 475, 360]) {
      await page.setViewportSize({ width: w, height: 800 });
      for (const name of ["overview", "cooling", "performance", "lighting", "system", "settings"]) {
        await click("nav [data-page=" + name + "]");
        const overflow = await page.evaluate(() =>
          [...document.querySelectorAll("#app *")]
            .filter((e) => e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 3 && e.tagName !== "TEXTAREA")
            .map((e) => [e.className, e.scrollWidth - e.clientWidth]),
        );
        assert.deepEqual(overflow, [], w + " " + name + " " + JSON.stringify(overflow));
      }
    }
    await click("nav [data-page=overview]");
    await page.evaluate(() => {
      receive({
        device: { readonly: true, vendor: "ASUS", model: "TUF", provider: "Windows", level: "identity" },
        caps: {},
        state: {},
        visible: true,
        force: true,
        samples: [],
        duty: [],
      });
    });
    await click("nav [data-page=overview]");
    assert.equal(await page.locator("[data-mode]").count(), 0);
    assert.equal(await page.locator("nav button").count(), 2);
    assert.equal(await page.locator("textarea").count(), 1);

    assert.equal(await page.locator("#enable").count(), 0);
    await page.keyboard.press("Control+Shift+m");
    assert(!(await page.isVisible(".quick")));
    assert(await page.isVisible("#tray"));
    await page.setViewportSize({ width: 1090, height: 815 });
    await page.evaluate(() => {
      receive({
        device: {
          readonly: true,
          vendor: "Acer",
          model: "Predator PT515-51",
          series: "Predator Triton",
          provider: "Acer WMI · PT515-51",
          level: "profile",
          canEnable: true,
          bios: "Example",
        },
        caps: {},
        state: {},
        samples: [],
        duty: [],
        ac: true,
        battery: 76,
      });
    });
    await page.evaluate(() => {
      const memory = { used: 11264, total: 16384, percent: 69 };
      for (let i = 30; i > 0; i--)
        usageTrail.push([
          Date.now() - i * 2000,
          40 + 11 * Math.sin(i * 0.42) + 6 * Math.cos(i * 2),
          66 + 3 * Math.cos(i * 0.5),
        ]);
      receive({ resources: { cpu: 0, memory, ac: false, battery: 0 } });
    });
    assert.deepEqual(await page.locator("[data-usage]").allTextContents(), ["0%", "69%", "0%"]);
    await page.evaluate(() => receive({ resources: { cpu: null, memory: null, battery: null, ac: null } }));
    assert.deepEqual(await page.locator("[data-usage]").allTextContents(), ["—", "—", "—"]);
    assert.match(await page.locator("#power").textContent(), /unknown/);
    await page.evaluate(() => {
      receive({
        resources: { cpu: 42, memory: { used: 11264, total: 16384, percent: 69 }, battery: 76, ac: true },
      });
      receive({ probe: "unavailable", features: {}, samples: [], duty: [] });
    });
    assert(await page.isVisible("#retry-sensors"));
    await click("#retry-sensors");
    assert.match(await page.locator("#sensor-panel").textContent(), /Checking/);
    await page.evaluate(() => {
      receive({
        probe: "stream",
        features: {
          fans: [true, true],
          sensors: Array(6).fill(true),
          mux: true,
          oc: true,
          boost: true,
          watch: true,
          led: true,
          zones: 7,
          boot: true,
          lcd: true,
          usb: true,
          effects: true,
          timeout: true,
          win: true,
        },
        samples: [77, 59, 62, 2960, 4274, 4062],
        duty: [38, 19, 18],
      });
    });
    assert.equal(await page.locator(".support-value").count(), 14);
    assert.match(await page.locator("[data-temp='0']").textContent(), /77/);
    assert.match(await page.locator("[data-rpm='1']").textContent(), /4,274/);
    assert.equal(await page.locator("[data-mode]").count(), 0);
    await page.evaluate(() => window.scrollTo(0, 0));
    await shot("compatibility");
    await click("#history");
    await page.evaluate(() =>
      receive({ probe: "stream", samples: [65, null, 55, 1234, null, 0], duty: [32, null, 0] }),
    );
    assert(await page.isVisible("#chart"));
    assert.equal(await page.locator("[data-temp='1']").textContent(), "—");
    assert.equal(await page.locator("#stats b").first().textContent(), "65°");
    await click("#history");
    await page.setViewportSize({ width: 360, height: 800 });
    await click("#lang");
    await page.evaluate(() => window.scrollTo(0, 0));
    await shot("monitor-fa");
    await click("details.block summary");
    assert.equal(
      await page.evaluate(
        () => document.querySelector("main").scrollWidth > document.querySelector("main").clientWidth,
      ),
      false,
    );
    await page.evaluate(() => receive({ probe: "lost", samples: [], duty: [] }));
    assert(await page.isVisible("#retry-sensors"));
    assert.equal(await page.locator("[data-temp]").count(), 0);
    await page.evaluate(() => receive({ visible: false }));
    assert.deepEqual(await page.locator("[data-usage]").allTextContents(), ["—", "—", "—"]);
    await page.evaluate(() => receive({ visible: true }));
    await click("#lang");
    await page.setViewportSize({ width: 1090, height: 815 });
    assert(await page.isEnabled("#enable"));
    await click("#lang");
    await page.evaluate(() => receive({ device: { ...device, pending: true }, caps: {}, state: {} }));
    assert(await page.isDisabled("#enable"));
    await page.evaluate(() =>
      receive({ device: { ...device, pending: false, error: "cancelled" }, caps: {}, state: {} }),
    );
    assert(await page.isEnabled("#enable"));
    await click(".block > details summary");
    await click("#select-report");
    const report = JSON.parse(await page.inputValue("textarea"));
    assert.equal(report.device.model, "Predator PT515-51");
    assert(!("error" in report.device));
    assert(!("prefs" in report));
    assert(!("resources" in report));
    assert(!("samples" in report));
    await page.setViewportSize({ width: 360, height: 800 });
    await shot("compatibility-fa");
    assert.equal(
      await page.evaluate(
        () => document.querySelector("main").scrollWidth > document.querySelector("main").clientWidth,
      ),
      false,
    );
    await page.evaluate(() => startDemo());
    assert(await page.isVisible("[data-mode=turbo]"));
    assert.deepEqual(errors, []);
    console.log("UI passed");
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
