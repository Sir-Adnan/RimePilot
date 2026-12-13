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
      await page.waitForTimeout(400);
      await page.screenshot({ path: "target/" + key + ".png", fullPage: true });
    };
    const click = (sel) => page.locator(sel).first().click();
    await page.goto(require("url").pathToFileURL(process.cwd() + "/ui/index.html").href);
    assert.equal(await page.locator("html").getAttribute("lang"), "en");
    await shot("default");
    await click("#lang");
    await page.reload();
    await shot("fa");
    assert.equal(await page.locator("html").getAttribute("dir"), "rtl");
    await click("#history");
    assert(await page.isVisible("#chart"));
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
        device: { readonly: true, vendor: "ASUS", model: "TUF", provider: "Windows" },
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
    await shot("compatibility");
    assert(await page.isEnabled("#enable"));
    await click("#lang");
    await page.evaluate(() => receive({ device: { ...device, pending: true }, caps: {}, state: {} }));
    assert(await page.isDisabled("#enable"));
    await page.evaluate(() =>
      receive({ device: { ...device, pending: false, error: "cancelled" }, caps: {}, state: {} }),
    );
    assert(await page.isEnabled("#enable"));
    await click("summary");
    await click("#select-report");
    const report = JSON.parse(await page.inputValue("textarea"));
    assert.equal(report.device.model, "Predator PT515-51");
    assert(!("error" in report.device));
    assert(!("prefs" in report));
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
