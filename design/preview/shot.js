// Render the previews to PNG. Usage: node design/preview/shot.js
const { chromium } = require("playwright");
const path = require("path");
(async () => {
  const browser = await chromium.launch();
  for (const [file, width, height] of [["layout", 1920, 1080], ["components", 1280, 900]]) {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    await page.goto("file://" + path.join(__dirname, file + ".html"));
    await page.screenshot({ path: path.join(__dirname, file + ".png"), fullPage: file === "components" });
    await page.close();
  }
  await browser.close();
})();
