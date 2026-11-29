// Render the previews to PNG. Usage: node design/preview/shot.js
const { chromium } = require("playwright");
const path = require("path");
const { pathToFileURL } = require("url");
(async () => {
  const browser = await chromium.launch();
  for (const [file, width, height] of [["layout", 1920, 1080], ["components", 1280, 900]]) {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    // pathToFileURL escapes characters such as "#" that would otherwise cut the path short.
    await page.goto(pathToFileURL(path.join(__dirname, file + ".html")).href);
    await page.screenshot({ path: path.join(__dirname, file + ".png"), fullPage: file === "components" });
    await page.close();
  }
  await browser.close();
})();
