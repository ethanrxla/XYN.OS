// Helpers shared by the static previews. No framework, no network.
const TRACK = ["red","orange","amber","lime","green","teal","cyan","sky","blue","violet","magenta","pink"];
const v = (name) => `var(--xyn-${name})`;
function polar(cx, cy, r, deg) { const a = (deg - 90) * Math.PI / 180; return [cx + r * Math.cos(a), cy + r * Math.sin(a)]; }
function arc(cx, cy, r, a0, a1) { const [x0, y0] = polar(cx, cy, r, a0), [x1, y1] = polar(cx, cy, r, a1); return `M${x0} ${y0}A${r} ${r} 0 ${Math.abs(a1 - a0) > 180 ? 1 : 0} ${a1 > a0 ? 1 : 0} ${x1} ${y1}`; }
// Vector knob: 270 degree sweep. bipolar=true draws the arc from 12 o'clock (pan, detune).
function knob(size, value, label, opts = {}) {
  const c = size / 2, sw = Math.max(2, size / 12), r = c - sw / 2 - 0.5, body = r - sw - 1;
  const ang = -135 + 270 * value, from = opts.bipolar ? 0 : -135;
  const [px, py] = polar(c, c, body - 2, ang), [qx, qy] = polar(c, c, body * 0.35, ang);
  const col = opts.color || v("color-accent-base");
  const val = Math.abs(ang - from) < 0.5 ? "" : `<path d="${arc(c, c, r, Math.min(from, ang), Math.max(from, ang))}" stroke="${col}" stroke-width="${sw}" fill="none" stroke-linecap="round"/>`;
  return `<div class="knob"><svg width="${size}" height="${size}">
    <path d="${arc(c, c, r, -135, 135)}" stroke="${v("color-bg-well")}" stroke-width="${sw}" fill="none" stroke-linecap="round"/>${val}
    <circle cx="${c}" cy="${c}" r="${body}" fill="${v("color-bg-control")}" stroke="${v("color-border-strong")}"/>
    <line x1="${qx}" y1="${qy}" x2="${px}" y2="${py}" stroke="${v("color-text-primary")}" stroke-width="${Math.max(1.5, size / 16)}" stroke-linecap="round"/>
  </svg>${label ? `<span class="micro">${label}</span>` : ""}${opts.readout ? `<span class="mono" style="font-size:10px">${opts.readout}</span>` : ""}</div>`;
}
function steps(pattern, now = -1) {
  let h = '<div class="steps">';
  for (let g = 0; g < pattern.length / 4; g++) {
    h += '<div class="g">';
    for (let i = g * 4; i < g * 4 + 4; i++) h += `<div class="step${g % 2 ? " alt" : ""}${pattern[i] === "x" ? " on" : pattern[i] === "o" ? " on soft" : ""}${i === now ? " now" : ""}"></div>`;
    h += "</div>";
  }
  return h + "</div>";
}
function meter(level, peak, h) { return `<div class="meter" style="height:${h}px;--lo:${h * 0.8 * 1}px;--hi:${h * 0.95}px"><i style="height:${level * 100}%"></i><b style="bottom:${peak * 100}%"></b></div>`; }
function strip(name, color, pos, lv, fx = [], flags = "") {
  const h = 160;
  return `<div class="strip">
    ${[0, 1, 2].map(i => `<div class="slot${fx[i] ? "" : " empty"}">${fx[i] || "+"}</div>`).join("")}
    ${knob(24, 0.5 + (name.length % 5 - 2) * 0.08, "", { bipolar: true, color: v("color-select-base") })}
    <div style="display:flex;gap:2px"><div class="btn compact mute${flags.includes("m") ? " on" : ""}">M</div><div class="btn compact solo${flags.includes("s") ? " on" : ""}">S</div><div class="btn compact rec${flags.includes("r") ? " on" : ""}">●</div></div>
    <div class="faderzone" style="--h:${h}px"><div class="scale"><span>+6</span><span>0</span><span>-6</span><span>-12</span><span>-24</span><span>-48</span><span>-∞</span></div><div class="fader"><u style="height:${pos * 100}%"></u><s style="top:${(1 - pos) * 100}%"></s></div>${meter(lv, Math.min(1, lv + 0.06), h)}${meter(lv * 0.93, Math.min(1, lv + 0.03), h)}</div>
    <div class="mono" style="font-size:10px;color:${v("color-text-secondary")}">${(pos > 0.75 ? "+" : "") + ((pos - 0.75) * 24).toFixed(1)}</div>
    <div class="name" style="background:${v("color-track-" + color)}">${name}</div></div>`;
}
