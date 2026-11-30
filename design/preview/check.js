// Checks that the mockups agree with themselves. Usage: node design/preview/check.js
// It reads the rendered pages, not the data they were built from. A track has to carry the same number, name,
// colour, light, selection and arm state in the playlist, the channel rack and the mixer, in the same order;
// the selected track's plug-ins and sends have to be the same list wherever they are shown; and the floating
// windows must not hide a track row or run off the 1920 x 1080 frame. The tracks close-up and the component sheet
// are read too, because the wide strip is only drawn there. On all four pages a level meter has to turn yellow and
// amber where its scale says, however high its bar stands. Exits 1 if anything fails.
const { chromium } = require("playwright");
const path = require("path");
const { pathToFileURL } = require("url");

// Runs in the page. `root` is the element that holds one mixer window (or the whole document).
function read(rootSelector) {
  const root = rootSelector ? document.querySelector(rootSelector) : document;
  const hue = (el) => el ? ((el.getAttribute("style") || "").match(/track-([a-z]+)/) || [])[1] || "" : "";
  const text = (el) => el ? el.textContent.trim() : "";
  const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
  const rows = [...document.querySelectorAll("#heads .trk")].map((el) => ({
    num: text(el.querySelector(".num")), name: text(el.querySelector(".nm")), hue: hue(el), on: !!el.querySelector(".tag .led.on"),
    sel: el.classList.contains("sel"), armed: !!el.querySelector(".tag .rec.on"), bottom: box(el).bottom,
    fx: [...el.querySelectorAll(".ins .slot b")].map(text), more: !!el.querySelector(".ins .slot.more"),
    sends: [...el.querySelectorAll(".snd .send")].map((s) => `${text(s.querySelector("b"))} ${text(s.querySelector("u"))}`),
    cut: [...el.querySelectorAll(".slot b, .send b")].filter((b) => b.scrollWidth > b.clientWidth).map(text) }));
  const strips = [...root.querySelectorAll(".strip:not(.scale):not(.add)")].map((el) => ({
    num: text(el.querySelector(".hd")), name: text(el.querySelector(".plate")), hue: hue(el.querySelector(".cap")),
    on: !!el.querySelector(":scope > .led.on"), sel: el.classList.contains("sel"), armed: !!el.querySelector(".rec.on"),
    cut: el.querySelector(".plate").scrollHeight > el.querySelector(".plate").clientHeight + 1,
    lit: !!el.querySelector(".rcv .key.on"), knob: !!el.querySelector(".rcv .knob") }));
  const chans = [...document.querySelectorAll("#rack .ch")].map((el) => ({
    num: text(el.querySelector(".num")), name: text(el.querySelector(".name")), hue: hue(el.querySelector(".name")),
    on: !!el.querySelector(".led.on"), sel: el.classList.contains("sel") }));
  const lines = [...root.querySelectorAll(".panel .prow")];
  const panel = {
    title: text(root.querySelector(".bar .dim")),
    fx: lines.filter((l) => l.querySelector(".led")).map((l) => text(l.querySelector(".nm"))),
    sends: lines.filter((l) => l.querySelector(".chip") && l.querySelector(".ix")).map((l) => `${text(l.querySelector(".nm"))} ${text(l.querySelector(".mono"))}`) };
  const fits = (id) => { const el = document.getElementById(id); return !el || el.scrollWidth <= el.clientWidth; };
  const win = (id) => document.getElementById(id) ? box(document.getElementById(id)) : null;
  return { rows, strips, chans, panel, rack: win("rack"), mixer: win("mixer"), work: win("work"),
    bars: { transport: fits("transport"), menu: fits("menu"), playlistBar: !document.querySelector("#playlist .bar") || document.querySelector("#playlist .bar").scrollWidth <= document.querySelector("#playlist .bar").clientWidth } };
}

// Runs in the page. Every slot, send, panel line or strip name that does not fit its box.
function cutNames() {
  const text = (el) => el.textContent.trim();
  const wide = [...document.querySelectorAll(".slot b, .send b, .prow .nm, .strip.wide .nm")].filter((el) => el.scrollWidth > el.clientWidth);
  const tall = [...document.querySelectorAll(".strip .plate")].filter((el) => el.scrollHeight > el.clientHeight + 1);
  return [...wide, ...tall].map(text);
}

// Runs in the page. The sizes a slim strip, a wide strip and the track panel are drawn at here.
function partSizes() {
  const sizes = (sel) => [...new Set([...document.querySelectorAll(sel)].map((el) => { const r = el.getBoundingClientRect(); return `${r.width}x${r.height}`; }))];
  return { slim: sizes(".strip:not(.wide):not(.add)"), wide: sizes(".strip.wide"), panel: sizes(".panel") };
}

// Runs in the page. The plug-ins of track 7 as the tracks close-up lists them: playlist row, wide strip, panel.
function oneTrack() {
  const names = (sel) => [...document.querySelectorAll(sel)].map((el) => el.textContent.trim());
  return { row: names("#v1 .ins .slot b"), wide: names("#v4 .chain.ins .slot b"),
    panel: [...document.querySelectorAll("#v5 .prow")].filter((l) => l.querySelector(".led")).map((l) => l.querySelector(".nm").textContent.trim()) };
}

// Runs in the page. Every level meter: how tall it is, how tall the space in a playlist tag it should fill is, and
// where its bar turns yellow and then amber, in pixels above the foot. That is read from the colours the browser was
// given to paint the bar with, so it is what the page draws, not what the page was built from.
function meters() {
  return [...document.querySelectorAll(".meter")].map((el) => {
    const bar = el.querySelector("i"), style = getComputedStyle(bar), image = style.backgroundImage;
    const tall = el.getBoundingClientRect().height, over = bar.getBoundingClientRect().height, tag = el.closest(".trk .lvl");
    // The colours are painted over the bar from its foot. If a page paints them some other way this cannot read it.
    const read = image.startsWith("linear-gradient(to top,") && style.backgroundSize === "auto";
    const stops = [...image.matchAll(/(rgba?\([^)]*\)) ([\d.]+)(px|%)/g)].map(([, colour, at, unit]) => ({ colour, at: unit === "%" ? at / 100 * over : +at }));
    const turns = stops.filter((stop, i) => i > 0 && stop.colour !== stops[i - 1].colour).map((stop) => stop.at);
    return { tall, turns: read ? turns : [], room: tag ? tag.clientHeight : null };
  });
}

(async () => {
  const browser = await chromium.launch();
  const load = async (file, width, height) => {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.goto(pathToFileURL(path.join(__dirname, file + ".html")).href);
    await page.evaluate(() => document.fonts.ready);
    return page;
  };
  let failed = 0;
  const check = (name, ok, detail = "") => { if (!ok) failed++; console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ": " + detail : ""}`); };
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const key = (t) => [t.num, t.name, t.hue, t.on, t.sel];

  const frame = await load("layout", 1920, 1080);
  const layout = await frame.evaluate(read, "#mixer");
  const { rows, strips, chans, panel } = layout;
  check("playlist rows have distinct numbers", new Set(rows.map((r) => r.num)).size === rows.length, `${rows.length} rows`);
  check("exactly one track is selected", rows.filter((r) => r.sel).length === 1);
  // The mixer shows the master first, then every track in playlist order, then the returns in their dock.
  const expected = [...rows.filter((r) => r.num === "M"), ...rows.filter((r) => !/^[RM]/.test(r.num)), ...rows.filter((r) => /^R/.test(r.num))];
  check("mixer strips are the playlist rows, same order", same(strips.map((s) => [...key(s), s.armed]), expected.map((r) => [...key(r), r.armed])), `${strips.length} strips`);
  const byNum = Object.fromEntries(rows.map((r) => [r.num, r]));
  check("channel rack rows are playlist rows", chans.every((c) => byNum[c.num] && same(key(c), key(byNum[c.num]))), `${chans.length} channels`);
  check("channel rack rows are in playlist order", same(chans.map((c) => c.num), rows.map((r) => r.num).filter((n) => chans.some((c) => c.num === n))));
  const sel = rows.find((r) => r.sel) || {};
  check("mixer title names the selected track", panel.title === `· ${sel.num} ${sel.name}`, panel.title);
  check("selected track: playlist inserts match the mixer panel", sel.more ? same(sel.fx, panel.fx.slice(0, sel.fx.length)) : same(sel.fx, panel.fx), panel.fx.join(", "));
  check("selected track: playlist sends match the mixer panel", same(sel.sends, panel.sends), panel.sends.join(", ") || "none");
  const out = strips.filter((s) => s.lit).map((s) => s.num);
  check("selected track's output is the only lit receive key", same(out, ["M"]) && !strips.some((s) => s.knob), out.join(", "));
  check("no strip name is cut", !strips.some((s) => s.cut), strips.filter((s) => s.cut).map((s) => s.name).join(", "));
  const cut = rows.flatMap((r) => r.cut);
  check("no slot or send name is cut in the playlist", cut.length === 0, cut.join(", "));
  const lastRow = Math.max(...rows.map((r) => r.bottom));
  const inside = (w) => w.left >= layout.work.left && w.right <= layout.work.right && w.bottom <= layout.work.bottom;
  check("rack and mixer are inside the work area", inside(layout.rack) && inside(layout.mixer));
  check("rack and mixer do not overlap", layout.rack.right <= layout.mixer.left || layout.mixer.right <= layout.rack.left, `${Math.round(layout.mixer.left - layout.rack.right)} px apart`);
  check("rack and mixer hide no track row", layout.rack.top >= lastRow && layout.mixer.top >= lastRow, `${Math.round(Math.min(layout.rack.top, layout.mixer.top) - lastRow)} px below the last row`);
  check("top bar and playlist title bar fit 1920", layout.bars.transport && layout.bars.menu && layout.bars.playlistBar);

  // The mixer close-up: its second window has Vox selected, which has two sends.
  const page = await load("mixer", 880, 300);
  const first = await page.evaluate(read, "#m"), second = await page.evaluate(read, "#m2");
  check("mixer close-up shows the same strips as the layout", same(first.strips, strips));
  const vox = byNum["10"] || {};
  check("Vox selected: lit receive keys are the master and its two returns", same(second.strips.filter((s) => s.lit).map((s) => s.num), ["M", "R1", "R2"]));
  check("Vox selected: only the sends have a level knob", same(second.strips.filter((s) => s.knob).map((s) => s.num), ["R1", "R2"]));
  check("Vox selected: the panel lists the sends of its playlist row", same(second.panel.sends, vox.sends), second.panel.sends.join(", "));
  check("Vox selected: the panel lists the inserts of its playlist row", same(second.panel.fx, vox.fx), second.panel.fx.join(", "));

  // The tracks close-up and the component sheet: the only pages that draw the wide strip.
  const close = await load("tracks", 1180, 600), sheet = await load("components", 1280, 900);
  const one = await close.evaluate(oneTrack);
  check("track 7 close-up: playlist row, wide strip and panel list the same plug-ins", one.row.length > 0 && same(one.row, one.wide) && same(one.row, one.panel), one.row.join(", "));
  const cutElsewhere = [...await close.evaluate(cutNames), ...await sheet.evaluate(cutNames)];
  check("no name is cut on the tracks close-up or the component sheet", cutElsewhere.length === 0, cutElsewhere.join(", "));
  // A page's own styles must not reach into a part: the same part is the same size on every page that draws it.
  const drawn = await Promise.all([frame, page, close, sheet].map((p) => p.evaluate(partSizes)));
  const each = (part) => [...new Set(drawn.flatMap((d) => d[part]))];
  check("a strip, a wide strip and the track panel are one size on every page", ["slim", "wide", "panel"].every((part) => each(part).length === 1), ["slim", "wide", "panel"].map((part) => each(part).join(" and ")).join(", "));

  // A meter's colours belong to its scale, 60 dB from foot to top: yellow starts 12 dB below the top and amber 3 dB
  // below, which is 80% and 95% of the meter's height however high its bar stands. Half a pixel of give for rounding.
  const bars = (await Promise.all([frame, page, close, sheet].map((p) => p.evaluate(meters)))).flat();
  const near = (a, b) => Math.abs(a - b) <= 0.5;
  const off = bars.filter((m) => m.turns.length !== 2 || !near(m.turns[0], 0.8 * m.tall) || !near(m.turns[1], 0.95 * m.tall));
  check("every meter turns yellow at 80% of its scale and amber at 95%", bars.length > 0 && off.length === 0,
    `${bars.length} meters, ${[...new Set(bars.map((m) => m.tall))].sort((a, b) => a - b).join(", ")} px tall`
    + (off.length ? `; ${off.length} are off, the first of them ${off[0].tall} px tall and turning at ${off[0].turns.map((at) => at.toFixed(1)).join(" and ") || "nowhere this can read"}` : ""));
  const loose = bars.filter((m) => m.room !== null && m.tall !== m.room);
  check("every playlist meter fills its tag", bars.some((m) => m.room !== null) && loose.length === 0,
    `${bars.filter((m) => m.room !== null).length} meters` + (loose.length ? `; ${loose.length} do not, the first of them ${loose[0].tall} px in ${loose[0].room}` : ""));

  await browser.close();
  console.log(failed ? `${failed} check(s) failed` : "all checks passed");
  process.exit(failed ? 1 : 0);
})();
