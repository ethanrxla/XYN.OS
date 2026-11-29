// Helpers shared by the static previews. No framework, no network. Icons are original line drawings.
const TRACK = ["red","orange","amber","lime","green","teal","cyan","sky","blue","violet","magenta","pink"];
const v = (name) => `var(--xyn-${name})`;
const tc = (name, dim) => v(`color-track-${name}${dim ? "-dim" : ""}`);
// class="skin" on the body (or on one window) switches the Blender-rendered parts on; see preview.css.
// A page that mixes both sets SKIN itself before building each part.
let SKIN = document.body.classList.contains("skin");
const tok = (name) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--xyn-" + name));

const ICON = {
  draw: "M3 13l1-3 7-7 2 2-7 7-3 1z M10 4l2 2",
  paint: "M10 2l4 4-5 5-4-4z M5.5 8.5C3.5 8.5 2.5 10.5 2.5 13.5c3 0 5-1 5-3",
  erase: "M8 2a6 6 0 100 12A6 6 0 008 2z M4 12l8-8",
  mute: "M2 6h3l3-3v10l-3-3H2z M11 6l3 4 M14 6l-3 4",
  slip: "M2 8h12 M5 5L2 8l3 3 M11 5l3 3-3 3",
  slice: "M2 5h12v6H2z M5 8h6",
  select: "M3 3h2 M7 3h2 M11 3h2v2 M13 7v2 M13 11v2h-2 M9 13H7 M5 13H3v-2 M3 9V7 M3 5V3",
  zoom: "M7 2a5 5 0 100 10A5 5 0 007 2z M11 11l3 3",
  audition: "M2 6h3l3-3v10l-3-3H2z M11 5c1.5 1.5 1.5 4.5 0 6",
  playlist: "M2 4h7 M6 8h8 M3 12h6",
  pianoroll: "M2 3h12v10H2z M6 3v6 M10 3v6",
  rack: "M2 6h2.5v4H2z M5.5 6H8v4H5.5z M9 6h2.5v4H9z M12.5 6H15v4h-2.5z",
  mixer: "M4 2v12 M8 2v12 M12 2v12 M2.5 10h3 M6.5 5h3 M10.5 8h3",
  browser: "M2 4h4l1.5 2H14v7H2z",
  folder: "M2 4h4l1.5 2H14v7H2z",
  wave: "M2 8h.5 M4.5 6v4 M7 3.5v9 M9.5 6v4 M12 4.5v7 M14 8h.5",
  plug: "M6 2v4 M10 2v4 M4 6h8v3a4 4 0 01-8 0z M8 13v2",
  pattern: "M2 4h3v3H2z M6.5 4h3v3h-3z M11 4h3v3h-3z M2 9h3v3H2z M6.5 9h3v3h-3z M11 9h3v3h-3z",
  metro: "M5 14L7 2h2l2 12z M8 10l4-6",
  loop: "M5 5h6a3 3 0 010 6H5a3 3 0 010-6z M7 3L5 5l2 2",
  magnet: "M4 3v5a4 4 0 008 0V3h-3v5a1 1 0 01-2 0V3z",
  plus: "M8 3v10 M3 8h10",
  play: "M5 3l8 5-8 5z",
  stop: "M4 4h8v8H4z",
  rec: "M8 3a5 5 0 100 10A5 5 0 008 3z",
  clock: "M8 2a6 6 0 100 12A6 6 0 008 2z M8 5v3l2 2",
  graph: "M2 13V9 M5 13V5 M8 13V8 M11 13V3 M14 13V7",
  wait: "M4 2h8l-4 6 4 6H4l4-6z",
  overdub: "M8 3l6 3-6 3-6-3z M2 9.5l6 3 6-3",
  menu: "M6 4l5 4-5 4z",
};
const FILLED = new Set(["play", "stop", "rec", "rack", "menu"]);
function icon(name, size = 16) { return `<svg class="ico" viewBox="0 0 16 16" style="width:${size}px;height:${size}px${FILLED.has(name) ? ";fill:currentColor;stroke:none" : ""}"><path d="${ICON[name]}"/></svg>`; }

// The nine editing tools, shared by the playlist and the piano roll. Letter = proposed shortcut.
const TOOLS = [["draw", "Draw", "P"], ["paint", "Paint", "B"], ["erase", "Delete", "D"], ["mute", "Mute", "T"], ["slip", "Slip", "S"], ["slice", "Slice", "C"], ["select", "Select", "E"], ["zoom", "Zoom", "Z"], ["audition", "Audition", "Y"]];
function tools(active) { return `<span class="tools">${TOOLS.map(([id]) => `<span class="tool${id === active ? " on" : ""}">${icon(id)}</span>`).join("")}</span>`; }

function polar(cx, cy, r, deg) { const a = (deg - 90) * Math.PI / 180; return [cx + r * Math.cos(a), cy + r * Math.sin(a)]; }
function arc(cx, cy, r, a0, a1) { const [x0, y0] = polar(cx, cy, r, a0), [x1, y1] = polar(cx, cy, r, a1); return `M${x0} ${y0}A${r} ${r} 0 ${Math.abs(a1 - a0) > 180 ? 1 : 0} ${a1 > a0 ? 1 : 0} ${x1} ${y1}`; }
// Vector knob: 270 degree sweep. bipolar=true draws the arc from 12 o'clock (pan, detune).
function knob(size, value, label, opts = {}) {
  const c = size / 2, sw = Math.max(1.5, size / 12), r = c - sw / 2 - 0.5, body = r - sw - (size < 20 ? 0.5 : 1);
  const ang = -135 + 270 * value, from = opts.bipolar ? 0 : -135;
  const skin = SKIN && size >= 24; // below 24 px a rendered body is only a blur, so the tiny knobs stay vector
  const [px, py] = polar(c, c, skin ? size * 0.23 : body - 1.5, ang), [qx, qy] = polar(c, c, skin ? size * 0.07 : body * 0.3, ang);
  const col = opts.color || v("color-accent-base");
  const val = Math.abs(ang - from) < 0.5 ? "" : `<path d="${arc(c, c, r, Math.min(from, ang), Math.max(from, ang))}" stroke="${col}" stroke-width="${sw}" fill="none" stroke-linecap="round"/>`;
  return `<span class="knob"><svg width="${size}" height="${size}">
    <path d="${arc(c, c, r, -135, 135)}" stroke="${v("color-bg-well")}" stroke-width="${sw}" fill="none" stroke-linecap="round"/>${val}
    ${skin ? `<image href="../assets/skin/knob_body@3x.png" width="${size}" height="${size}"/>` : `<circle cx="${c}" cy="${c}" r="${body}" fill="${v("color-bg-raised")}" stroke="${v("color-border-strong")}"/>`}
    <line x1="${qx}" y1="${qy}" x2="${px}" y2="${py}" stroke="${v("color-text-primary")}" stroke-width="${Math.max(1.3, size / 16)}" stroke-linecap="round"/>
  </svg>${label ? `<span class="micro" style="font-size:9px">${label}</span>` : ""}${opts.readout ? `<span class="mono" style="font-size:10px">${opts.readout}</span>` : ""}</span>`;
}
// pattern: "x" lit, "o" soft (low velocity), "." off. Groups of four alternate between the A and B tints.
function steps(pattern) {
  let h = '<span class="steps">';
  for (let g = 0; g < pattern.length / 4; g++) {
    h += '<span class="g">';
    for (let i = g * 4; i < g * 4 + 4; i++) h += `<i class="step${g % 2 ? " b" : ""}${pattern[i] === "x" ? " on" : pattern[i] === "o" ? " soft" : ""}"></i>`;
    h += "</span>";
  }
  return h + "</span>";
}
// The mute light. Lit = on, hollow = muted ("m"), yellow with a ring = solo ("s").
function led(flags = "") { return `<span class="led${flags.includes("s") ? " solo" : flags.includes("m") ? "" : " on"}"></span>`; }
const STEPS_WIDTH = 16 * tok("size-step-width") + 12 * tok("size-step-gap") + 3 * tok("size-step-group-gap");
function meter(level, peak, h) { return `<div class="meter" style="height:${h}px;--lo:${h * 0.8}px;--hi:${h * 0.95}px"><i style="height:${level * 100}%"></i><b style="bottom:${peak * 100}%"></b></div>`; }
function fader(pos) { return `<div class="fader"><u style="height:${pos * 100}%"></u><s style="top:${(1 - pos) * 100}%"></s></div>`; }
const db = (pos) => pos <= 0 ? "-∞" : (pos > 0.75 ? "+" : "") + ((pos - 0.75) * 24).toFixed(1);
// Slim strip: the default mixer view.
function strip(num, name, color, pos, lv, flags = "") {
  return `<div class="strip${flags.includes("x") ? " sel" : ""}${/[me]/.test(flags) ? " off" : ""}"><div class="cap" style="background:${color ? tc(color) : v("color-bg-hover")}"></div>
    <span class="mono" style="font-size:9px;color:${v("color-text-secondary")}">${num}</span><div class="plate">${name}</div>
    ${led(flags)}${knob(16, 0.5 + ((name.length * 7) % 5 - 2) * 0.07, "", { bipolar: true, color: v("color-select-base") })}
    <div class="zone">${fader(pos)}${meter(lv, Math.min(1, lv + 0.06), 120)}${meter(lv * 0.93, Math.min(1, lv + 0.03), 120)}</div>
    <span class="val">${db(pos)}</span>
    <span class="btn compact rec${flags.includes("r") ? " on" : ""}">●</span>
    <div class="route${num === "M" ? "" : " on"}"></div></div>`;
}
// Wide strip: console view with inserts on the strip.
function wideStrip(name, color, pos, lv, fx = [], flags = "") {
  return `<div class="strip wide${flags.includes("m") ? " off" : ""}">
    ${[0, 1, 2].map(i => `<div class="slot${fx[i] ? "" : " empty"}">${fx[i] || "+"}</div>`).join("")}
    ${knob(24, 0.5, "", { bipolar: true, color: v("color-select-base") })}
    <div style="display:flex;gap:8px;align-items:center">${led(flags)}<span class="btn compact rec${flags.includes("r") ? " on" : ""}">●</span></div>
    <div class="zone">${fader(pos)}${meter(lv, Math.min(1, lv + 0.06), 120)}${meter(lv * 0.93, Math.min(1, lv + 0.03), 120)}</div>
    <span class="val">${db(pos)}</span><div class="nm" style="background:${tc(color)}">${name}</div></div>`;
}
// Deterministic fake waveform for previews.
function wave(seed, n, col, decay = 15) { let p = "", s = seed; for (let i = 0; i < n; i++) { s = (s * 9301 + 49297) % 233280; const a = (s / 233280) * Math.exp(-(i % decay) / (decay / 2.5)) * 46 + 2; p += `M${i * 2 + 1} ${50 - a}V${50 + a}`; } return `<svg viewBox="0 0 ${n * 2} 100" preserveAspectRatio="none" style="display:block;width:100%;height:100%"><path d="${p}" stroke="${col}" stroke-width="1.4"/></svg>`; }
// Tiny note preview: notes = [[start16th, length16th, row 0..7], ...] over `len` sixteenths.
function miniRoll(notes, len, col) { return `<svg viewBox="0 0 ${len * 4} 16" preserveAspectRatio="none" style="display:block;width:100%;height:100%">${notes.map(([s, l, r]) => `<rect x="${s * 4 + 0.3}" y="${13 - r * 1.6}" width="${l * 4 - 0.6}" height="1.8" fill="${col}"/>`).join("")}</svg>`; }
// One channel rack row. content is either a 16 character step pattern or {notes:[...]} for a note preview.
function channel(num, name, color, content, flags = "") {
  const body = typeof content === "string" ? steps(content) : `<span class="roll" style="width:${STEPS_WIDTH}px">${miniRoll(content.notes, 16, tc(color))}</span>`;
  return `<div class="ch${flags.includes("x") ? " sel" : ""}${flags.includes("m") ? " off" : ""}">${led(flags)}${knob(16, 0.5 + (num % 3 - 1) * 0.12, "", { bipolar: true, color: v("color-select-base") })}${knob(16, 0.78 - (num % 4) * 0.05, "")}<span class="num">${num}</span><span class="name lbl" style="--c:${color ? tc(color, 1) : v("color-bg-control")}">${name}</span><span class="pick"></span>${body}</div>`;
}
const RACK_DEMO = [
  [1, "Kick", "red", "x.....x...x....."], [2, "Clap", "orange", "........x......."], [3, "Hat", "amber", "x.x.x.xox.x.xxxo", "x"],
  [4, "Open hat", "amber", "..............x."], [5, "Snare", "orange", "........x......o"], [6, "Perc", "lime", "...x......x..x..", "m"],
  [7, "808", "teal", { notes: [[0, 5, 2], [6, 2, 2], [8, 3, 5], [11, 1, 4], [12, 4, 0]] }],
  [8, "Counter", "blue", { notes: [[0, 2, 5], [2, 2, 6], [4, 4, 4], [8, 2, 5], [10, 2, 7], [12, 4, 3]] }],
];
// The channel rack window body: header, rows, footer. Put it inside <div class="win hw">.
function rack(rows = RACK_DEMO) {
  return `<div class="bar"><span style="display:flex;color:${v("color-text-secondary")}">${icon("menu", 14)}</span><span class="dd" style="width:92px">All</span><span style="width:4px"></span>${icon("audition", 14)}Channel rack<span class="grow"></span><span class="dim" style="font-size:12px">Swing</span><span class="slider"><u style="width:20%"></u><i style="left:20%"></i></span><span style="width:2px"></span><span class="tools"><span class="tool lit">${icon("rack")}</span><span class="tool">${icon("graph")}</span></span></div>
    <div style="padding:6px 0 4px">${rows.map((r) => channel(...r)).join("")}</div>
    <div style="height:26px;display:flex;align-items:center;gap:6px;padding:0 10px;background:${v("color-bg-raised")};border-top:1px solid ${v("color-border-strong")}"><span style="width:${tok("size-led") + 16 * 2 + 26 + 18}px"></span><span class="btn" style="height:18px;width:${tok("size-channel-button-width")}px">${icon("plus", 12)}</span><span class="grow"></span><span style="width:${STEPS_WIDTH}px;height:6px;border-radius:3px;background:${v("color-bg-well")};border:1px solid ${v("color-border-strong")}"><span style="display:block;width:38%;height:100%;border-radius:3px;background:${v("color-bg-hover")}"></span></span></div>`;
}
const MIXER_DEMO = [["Kick", "red", .72, .7], ["Clap", "orange", .66, .5], ["Hat", "amber", .58, .42], ["Open hat", "amber", .55, .2], ["Snare", "orange", .64, .48], ["Perc", "lime", .5, 0, "m"], ["808", "teal", .78, .82, "x"], ["Counter", "blue", .52, .4], ["Melody", "violet", .6, .55], ["Vox", "pink", .62, .35], ["FX", "sky", .5, .15], ["Drum bus", "red", .7, .72], ["Reverb", "violet", .5, .3], ["Delay", "blue", .45, .22]];
// The mixer window body: slim strips, then the insert rack of the selected strip.
function mixer(tracks = MIXER_DEMO, spare = 2) {
  const strips = strip("M", "Master", "amber", .75, .8) + tracks.map(([n, c, p, l, f], i) => strip(i + 1, n, c, p, l, f || "")).join("") +
    Array.from({ length: spare }, (_, i) => strip(tracks.length + 1 + i, "Insert " + (tracks.length + 1 + i), "", .75, 0, "e")).join("");
  const side = `<div class="slotrow" style="background:${v("color-bg-raised")}"><span class="chip" style="background:${tc("teal")};height:12px;align-self:center"></span><b class="lbl">808</b><span class="grow"></span><span class="micro">Insert 7</span></div>
    <div class="slotrow"><span class="micro" style="width:22px">In</span><span class="dd grow" style="height:18px">(none)</span></div>` +
    [["Saturator", .8], ["EQ", 1], ["Compressor", .65], ["Limiter", 1], [0], [0], [0], [0]].map(([n, m], i) => `<div class="slotrow${n ? "" : " empty"}"><span class="led${n ? " on" : ""}"></span><span class="grow">${n || "Slot " + (i + 1)}</span>${n ? knob(14, m, "") : ""}</div>`).join("") +
    `<div style="flex:1;padding:6px"><svg viewBox="0 0 180 54" style="width:100%;height:54px;background:${v("color-bg-well")};border-radius:3px"><path d="M0 27H180" stroke="${v("color-grid-lane")}"/><path d="M0 30 C20 30 28 14 44 14 S70 30 96 28 S140 22 180 34" stroke="${v("color-accent-base")}" fill="none" stroke-width="1.5"/><circle cx="44" cy="14" r="3" fill="${v("color-accent-base")}"/><circle cx="96" cy="28" r="3" fill="${v("color-select-base")}"/><circle cx="150" cy="25" r="3" fill="${v("color-state-info")}"/></svg></div>
    <div class="slotrow" style="border-top:1px solid ${v("color-border-subtle")};border-bottom:0"><span class="micro" style="width:22px">Out</span><span class="dd grow" style="height:18px">Master</span></div>
    <div class="slotrow" style="border:0"><span class="micro grow">Latency</span><span class="mono" style="font-size:10px">64 smp</span></div>`;
  return `<div class="bar">${icon("mixer", 14)}Mixer<span class="dim">· 808</span><span class="dd">Slim</span><span class="grow"></span><span class="hint">Light on = unmuted · right-click the light = solo</span></div>
    <div style="display:flex"><div style="display:flex;border-top:0">${strips}</div><div style="width:196px;background:${v("color-bg-panel")};display:flex;flex-direction:column">${side}</div></div>`;
}
