// ─────────────────────────────────────────────────────────────
// Paste the URL that should receive orders between the quotes.
// Orders are sent there as JSON with POST. While it is empty,
// the page says that nothing was sent.
const ORDER_URL = "";
// ─────────────────────────────────────────────────────────────

const PINT = 12;

// pieces: [zone, along 0–1, size, turn, out of focus]
// zones on a wide screen: tl tr bl br = above/below the name, left/right of the cone.
// On a phone the letter l or r picks the side and the order is top to bottom.
const FLAVORS = [
  { id: "raspberry", name: "Raspberry", halves: ["Rasp", "berry"], color: "#B3123C", text: "cream",
    pieces: [["tl", .30, 165, -14], ["bl", .62, 185, 12], ["tr", .16, 125, 24, 1], ["tr", .80, 175, 8], ["br", .34, 150, -20, 1]] },
  { id: "pistachio", name: "Pistachio", halves: ["Pista", "chio"], color: "#5F7A35", text: "cream",
    pieces: [["tl", .62, 170, 8], ["bl", .30, 150, -20, 1], ["tr", .24, 140, 30], ["tr", .86, 120, -16, 1], ["br", .52, 180, 6]] },
  { id: "lemon", name: "Lemon", halves: ["Lem", "on"], color: "#F4BD12", text: "brown",
    pieces: [["tl", .34, 180, -8], ["bl", .66, 150, 14, 1], ["tr", .22, 130, -10], ["tr", .78, 175, 16], ["br", .42, 150, 10, 1]] },
  { id: "chocolate", name: "Chocolate", halves: ["Choco", "late"], color: "#EBD6BB", text: "brown",
    pieces: [["tl", .56, 175, 10], ["bl", .26, 130, 18, 1], ["tr", .20, 150, -14], ["br", .66, 175, 20], ["tr", .84, 115, -30, 1]] },
  { id: "orange", name: "Blood orange", halves: ["Blood", "orange"], color: "#E2520F", text: "cream",
    pieces: [["tl", .32, 185, 0], ["bl", .60, 165, -18], ["tr", .18, 125, 14, 1], ["tr", .82, 165, -8], ["br", .38, 160, 12, 1]] },
];

// Shape of the shared cone crop: width / height, and how far it reaches
// left and right of its axis (in widths) in 20 steps from top to tip.
const ASPECT = 0.3421;
const PROFILE = [[0.074,0.172],[0.23,0.22],[0.45,0.342],[0.469,0.414],[0.459,0.455],[0.455,0.452],[0.44,0.457],[0.462,0.493],[0.462,0.49],[0.4,0.376],[0.251,0.285],[0.225,0.256],[0.199,0.23],[0.177,0.201],[0.153,0.177],[0.129,0.148],[0.108,0.124],[0.086,0.098],[0.065,0.074],[0.045,0.048]];

const STEP = 72;
const LAGS = [.04, .075, .055, .11, .09];          // seconds behind the wheel
const STAR = [[-29, .52, .15], [29, .80, .17], [-22, .86, .13], [23, .56, .13], [36, .33, .10]]; // angle, radius, size in the star
const DRIFT = 5;                                   // degrees per second in "All five"

const $ = (id) => document.getElementById(id);
const el = (tag, cls, parent) => { const n = document.createElement(tag); if (cls) n.className = cls; parent?.append(n); return n; };
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const rad = Math.PI / 180;
const stage = $("stage"), wheel = $("wheel");
const calm = matchMedia("(prefers-reduced-motion: reduce)");

/* ---------- a value that is the sum of its springs ---------- */
function springValue(start, damping, freq) {
  const wd = freq * Math.sqrt(1 - damping * damping);
  let base = start, springs = [];
  const step = (s) => s <= 0 ? 0 : 1 - Math.exp(-damping * freq * s) * (Math.cos(wd * s) + damping * freq / wd * Math.sin(wd * s));
  return {
    get goal() { return springs.reduce((a, s) => a + s.d, base); },
    push(d, t) { springs.push({ d, t }); },
    set(v) { base = v; springs = []; },
    at(t) { return springs.reduce((a, s) => a + s.d * step(t - s.t), base); },
    settle(t) { springs = springs.filter((s) => t - s.t < 2.5 || (base += s.d, false)); },
    get busy() { return springs.length > 0; },
  };
}
const turn = springValue(0, .68, 12);              // degrees
const zoom = springValue(0, .95, 9);               // 0 = one flavor, 1 = all five

/* the slow turn in "All five": stretches of time at constant speed */
let drifts = [];
const driftAt = (t) => drifts.reduce((a, d) => a + DRIFT * Math.max(0, Math.min(t, d.to) - d.from), 0);
const angleAt = (t) => turn.at(t) + driftAt(t);

/* ---------- build ---------- */
const disc = el("div", "disc", wheel);
const wedges = FLAVORS.map((f) => { const w = el("div", "wedge", disc); w.style.background = f.color; return w; });
const groups = FLAVORS.map((f) => {
  const node = el("div", "group" + (f.text === "brown" ? " dark" : ""), wheel);
  const cone = el("img", "cone", node); cone.src = `img/${f.id}.webp`; cone.alt = ""; cone.draggable = false;
  const halves = f.halves.map((h) => { const n = el("span", "half", node); n.textContent = h; return n; });
  return { node, cone, halves };
});
const pieces = FLAVORS.flatMap((f, k) => f.pieces.map(([zone, along, size, tilt, soft], i) => {
  const node = el("img", "piece", wheel); node.src = `img/${f.id}-${i + 1}.webp`; node.alt = ""; node.draggable = false;
  return { node, k, i, zone, along, size, tilt, soft, phase: k * 1.7 + i * 2.3 };
}));

const dots = FLAVORS.map((f, k) => {
  const b = el("button", "dot", $("picker")); b.type = "button"; b.style.setProperty("--c", f.color);
  b.setAttribute("aria-label", f.name); el("i", "", b); b.addEventListener("click", () => pick(k)); return b;
});
const all = el("button", "all", $("picker")); all.type = "button"; all.textContent = "All five";
all.addEventListener("click", showAll);

/* ---------- layout: everything at rest, in pixels ---------- */
let G = null;
const ruler = document.createElement("canvas").getContext("2d");
function ink(text) {                               // per 1px of font size
  ruler.font = '200px "Bagel Fat One"';
  const m = ruler.measureText(text);
  return { left: m.actualBoundingBoxLeft / 200, right: m.actualBoundingBoxRight / 200, adv: m.width / 200,
    up: m.actualBoundingBoxAscent / 200, down: m.actualBoundingBoxDescent / 200,
    base: .5 + (m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 400 };
}

function layout() {
  const W = stage.clientWidth, H = stage.clientHeight, u = H / 900;
  const narrow = W / H < 1.15;
  document.body.classList.toggle("narrow", narrow);
  const box = stage.getBoundingClientRect();
  const rel = (node) => { const r = node.getBoundingClientRect(); return { top: r.top - box.top, bottom: r.bottom - box.top }; };
  const topBar = rel(document.querySelector(".top .btn")).bottom;
  const barTop = Math.min(rel($("picker")).top, rel($("buy")).top);
  // far enough down that one 72° wedge fills the bottom corners
  const depth = Math.max(1130 * u, W / 2 / Math.tan(36 * rad) * 1.02);
  const cy = H + depth;
  const pad = narrow ? 16 : 32;
  const g = G = { W, H, u, narrow, cy, cx: W / 2, halves: [], pieces: [] };

  /* names, then the cone */
  const inks = FLAVORS.map((f) => f.halves.map(ink));
  let coneTop, coneH;
  const reach = (y0, y1, side) => {                // cone half width between two heights
    let m = 0;
    PROFILE.forEach((p, i) => { const a = coneTop + i / 20 * coneH, b = a + coneH / 20; if (b > y0 && a < y1) m = Math.max(m, p[side]); });
    return m * coneH * ASPECT;
  };
  let nameBox;
  if (narrow) {
    const space = .24, room = W - pad * 2, line = Math.min(150 * u, W * .3);
    const fits = inks.map(([a, b], k) => { const gap = k === 4 ? space : 0; return Math.min(room / (a.adv + gap + b.adv), line); });
    const base = topBar + 14 * u + Math.max(...fits.map((s, k) => s * Math.max(inks[k][0].up, inks[k][1].up)));
    let low = base;
    nameBox = fits.map((s, k) => {
      const [a, b] = inks[k], gap = k === 4 ? space : 0, x0 = -(a.adv + gap + b.adv) * s / 2;
      g.halves.push([{ s, x: x0, y: base - a.base * s }, { s, x: x0 + (a.adv + gap) * s, y: base - b.base * s }]);
      low = Math.max(low, base + Math.max(a.down, b.down) * s);
      return [0, base + Math.max(a.down, b.down) * s];
    });
    coneTop = low + 14 * u;
    coneH = Math.min(barTop - 14 * u - coneTop, W * .52 / ASPECT);
    coneTop += (barTop - 14 * u - coneTop - coneH) / 2;
  } else {
    coneTop = 44 * u; coneH = 1150 * u;
    const mid = 440 * u, gap = 22 * u, floor = barTop - 90 * u;
    nameBox = inks.map(([a, b]) => {
      const up = Math.max(a.up, b.up), down = Math.max(a.down, b.down);
      let s = 420 * u;
      for (let n = 0; n < 300; n++) {               // shrink until both halves clear the cone and the edge
        const y0 = mid - up * s / 2, y1 = y0 + (up + down) * s;
        const l = W / 2 - pad - gap - reach(y0, y1, 0), r = W / 2 - pad - gap - reach(y0, y1, 1);
        const fit = Math.min(l / (a.left + a.right), r / (b.left + b.right), 400 * u);
        if (s <= fit && y1 <= floor) break;
        s *= .99;
      }
      const base = mid + up * s / 2, y0 = base - up * s, y1 = base + down * s;
      g.halves.push([
        { s, x: -reach(y0, y1, 0) - gap - a.right * s, y: base - a.base * s },
        { s, x: reach(y0, y1, 1) + gap + b.left * s, y: base - b.base * s }]);
      return [y0, y1];
    });
  }
  const coneW = coneH * ASPECT;
  g.cone = { w: coneW, h: coneH, y: coneTop + coneH / 2 - cy };

  /* loose pieces: each is held inside free space, clear of name, price and controls */
  const drift = 9 * u;
  const counts = {};
  g.pieces = pieces.map((p) => {
    const [n0, n1] = nameBox[p.k], right = p.zone[1] === "r", side = right ? 1 : 0;
    let y0, y1, size, x, y;
    if (narrow) {
      const key = p.k + p.zone[1], n = pieces.filter((q) => q.k === p.k && q.zone[1] === p.zone[1]);
      const at = counts[key] = (counts[key] ?? -1) + 1;
      y0 = n1 + 16 * u; y1 = barTop - 14 * u;
      const slot = (y1 - y0) / n.length;
      y = y0 + slot * (at + .5) + (right ? 1 : -1) * slot * .06;
      size = Math.min(p.size * .62 * u, slot * .8);
      const inner = reach(y - size / 2, y + size / 2, side) + 6;
      size = Math.min(size, W / 2 - inner - 8 - drift);
      const free = W / 2 - inner - 8 - size;
      x = inner + size / 2 + free * (.35 + .3 * p.along);
    } else {
      [y0, y1] = p.zone[0] === "t" ? [topBar + 14, n0 - 14 * u] : [n1 + 14 * u, barTop - 14 * u];
      size = Math.min(p.size * u, y1 - y0 - drift * 2);
      const inner = reach(y0, y1, side) + 24 * u, outer = W / 2 - pad;
      size = Math.min(size, (outer - inner) * (p.zone === "tr" ? .36 : .42));
      x = inner + size / 2 + (outer - inner - size) * (right ? p.along : 1 - p.along);
      const slack = Math.max(0, (y1 - y0 - size) / 2 - drift);
      y = (y0 + y1) / 2 + slack * Math.sin(p.phase * 3);
    }
    return { size: Math.max(size, 0), x: right ? x : -x, y: y - cy };
  });

  /* the star */
  const R = Math.min(W / 2 - 4, H / 2 - 12);
  const starTop = narrow ? topBar : 0, starBottom = narrow ? barTop : H;
  g.star = { cy: (starTop + starBottom) / 2, len: R * .92, mid: R * .54, R };

  /* write what does not move */
  const far = Math.ceil(Math.hypot(W, cy) * 1.1);
  wedges.forEach((w, k) => {
    w.style.width = w.style.height = far + "px";
    w.style.transform = `rotate(${k * STEP - 36}deg) skewY(${-(90 - STEP) + .06}deg)`;
  });
  groups.forEach((n, k) => {
    n.cone.style.width = coneW + "px"; n.cone.style.height = coneH + "px";
    n.cone.style.left = -coneW / 2 + "px"; n.cone.style.top = -coneH / 2 + "px";
    n.halves.forEach((h, i) => {
      const a = g.halves[k][i];
      h.style.fontSize = a.s + "px"; h.style.transform = `translate(${a.x}px,${a.y - cy}px)`;
    });
  });
  pieces.forEach((p, i) => {
    const s = g.pieces[i].size;
    Object.assign(p.node.style, { width: s + "px", height: s + "px", left: -s / 2 + "px", top: -s / 2 + "px",
      objectFit: "contain", filter: p.soft ? `blur(${(3.2 * u).toFixed(1)}px)` : "" });
  });
}

/* ---------- draw one moment ---------- */
const show = (node, on) => { if (node._on !== on) { node._on = on; node.style.visibility = on ? "" : "hidden"; } };
const off = (a) => Math.abs(((a % 360) + 540) % 360 - 180);  // distance from straight up
function draw(t) {
  if (!G) return;
  const g = G, z = zoom.at(t), th = angleAt(t);
  const cy = g.cy + (g.star.cy - g.cy) * z;
  const mix = (a, b) => a + (b - a) * z;
  disc.style.transform = `translate(${g.cx}px,${cy}px) rotate(${th}deg)`;
  const near = z < .01 ? 74 : 400, fade = clamp(1 - z * 3, 0, 1);
  const cs = mix(1, g.star.len / g.cone.h), coneY = mix(g.cone.y, -g.star.mid);
  groups.forEach((n, k) => {
    const a = th + k * STEP, on = off(a) < near;
    show(n.node, on); if (!on) return;
    n.node.style.transform = `translate(${g.cx}px,${cy}px) rotate(${a}deg)`;
    n.cone.style.transform = `translate(0,${coneY}px) scale(${cs})`;
    n.halves.forEach((h) => { h.style.opacity = fade; });
  });
  pieces.forEach((p, i) => {
    const a = angleAt(t - LAGS[p.i]) + p.k * STEP, on = off(a) < near;
    show(p.node, on); if (!on) return;
    const q = g.pieces[i], [sa, sr, ss] = STAR[p.i];
    const x = mix(q.x, Math.sin(sa * rad) * sr * g.star.R), y = mix(q.y, -Math.cos(sa * rad) * sr * g.star.R);
    const s = mix(1, ss * g.star.R * 1.3 / (q.size || 1));
    const f = calm.matches ? 0 : 1, amp = 6 * g.u * mix(1, .4);
    const fx = f * amp * Math.sin(t * .7 + p.phase), fy = f * amp * Math.cos(t * .9 + p.phase * 1.3);
    const c = Math.cos(a * rad), d = Math.sin(a * rad);
    p.node.style.transform = `translate(${g.cx + (x + fx) * c - (y + fy) * d}px,${cy + (x + fx) * d + (y + fy) * c}px) rotate(${a + p.tilt + f * 4 * Math.sin(t * .6 + p.phase)}deg) scale(${s})`;
  });
}

let visible = true, raf = 0;
const now = () => performance.now() / 1000;
function frame() {
  raf = 0;
  const t = now(); turn.settle(t); zoom.settle(t); draw(t);
  if (visible && !calm.matches) raf = requestAnimationFrame(frame);
}
const wake = () => { if (!raf) raf = requestAnimationFrame(frame); };
new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) wake(); }).observe(stage);
calm.addEventListener("change", () => {
  if (calm.matches) { freeze(now()); turn.set(turn.goal); zoom.set(zoom.goal); if (!allFive) turn.set(-chosen * STEP); }
  else if (allFive) drifts.push({ from: now(), to: Infinity });
  wake();
});

/* ---------- choosing ---------- */
let chosen = 0, allFive = false;
function freeze(t) {                               // stop the slow turn, keep the angle
  drifts.forEach((d) => { if (d.to === Infinity) d.to = Math.max(t, d.from); });
  drifts = drifts.filter((d) => t - d.to < 1 || (turn.push(DRIFT * (d.to - d.from), -9), false));
}
function pick(k) {
  if (k === chosen && !allFive) return;
  const t = now();
  freeze(t);
  const goal = turn.goal + driftAt(t);
  const d = ((-k * STEP - goal) % 360 + 540) % 360 - 180;   // the shorter way round
  if (calm.matches) { turn.set(turn.goal + d); zoom.set(0); }
  else { turn.push(d, t); if (zoom.goal) zoom.push(-zoom.goal, t); }
  chosen = k; allFive = false; ui(); wake();
}
function showAll() {
  if (allFive) return;
  const t = now();
  if (calm.matches) zoom.set(1);
  else { zoom.push(1 - zoom.goal, t); drifts.push({ from: t + .5, to: Infinity }); }
  allFive = true; ui(); wake();
}
function ui() {
  const f = FLAVORS[chosen];
  document.body.dataset.text = allFive ? "brown" : f.text;
  document.body.dataset.view = allFive ? "all" : "one";
  stage.style.background = f.color;
  dots.forEach((b, k) => b.setAttribute("aria-pressed", !allFive && k === chosen));
  all.setAttribute("aria-pressed", allFive);
  $("buy").inert = allFive;
  $("live").textContent = allFive ? "All five" : f.name;
}
const next = (n) => pick((chosen + n + 5) % 5);
addEventListener("keydown", (e) => {
  if (e.altKey || e.ctrlKey || e.metaKey || !visible || e.target.closest?.("select,input,.order")) return;
  if (e.key === "ArrowRight") next(1); else if (e.key === "ArrowLeft") next(-1); else return;
  e.preventDefault();
});
let from = null;
stage.addEventListener("pointerdown", (e) => { from = e.isPrimary ? { x: e.clientX, y: e.clientY } : null; });
addEventListener("pointercancel", () => { from = null; });
addEventListener("pointerup", (e) => {
  if (!from) return;
  const dx = e.clientX - from.x, dy = e.clientY - from.y; from = null;
  if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy) * 1.3) next(dx < 0 ? 1 : -1);
});

/* ---------- the order ---------- */
const order = new Map();
const pints = () => [...order.values()].reduce((a, b) => a + b, 0);
function change(k, n) {
  const q = (order.get(k) || 0) + n;
  if (q > 0) order.set(k, q); else order.delete(k);
  $("status").textContent = ""; list();
}
function list() {
  $("count").textContent = pints();
  $("total").textContent = "$" + pints() * PINT;
  $("empty").hidden = order.size > 0;
  const ul = $("list"), active = document.activeElement?.dataset?.key;
  ul.replaceChildren(...[...order].map(([k, q]) => {
    const f = FLAVORS[k], li = el("li");
    const th = el("span", "thumb", li); th.style.setProperty("--c", f.color);
    const im = el("img", "", th); im.src = `img/${f.id}.webp`; im.alt = "";
    const mid = el("div", "", li); el("div", "name", mid).textContent = f.name;
    const button = (parent, cls, text, label, n) => {
      const b = el("button", cls, parent); b.type = "button"; b.textContent = text; b.dataset.key = k + text;
      b.setAttribute("aria-label", label); b.addEventListener("click", () => change(k, n));
    };
    button(mid, "remove", "Remove", `Remove ${f.name}`, -q);
    const qty = el("div", "qty", li);
    button(qty, "", "−", `One less ${f.name}`, -1);
    el("b", "", qty).textContent = q;
    button(qty, "", "+", `One more ${f.name}`, 1);
    el("div", "sum", li).textContent = "$" + q * PINT;
    return li;
  }));
  if (active) (ul.querySelector(`[data-key="${active}"]`) || ul.querySelector("button") || $("send")).focus();
}
$("add").addEventListener("click", () => {
  change(chosen, 1);
  $("live").textContent = `${FLAVORS[chosen].name}, ${pints()} in the order`;
});
for (let m = 12 * 60; m < 22 * 60; m += 30) {      // noon to 9:30 pm
  const h = Math.floor(m / 60), o = el("option", "", $("time"));
  o.value = `${h}:${String(m % 60).padStart(2, "0")}`;
  o.textContent = m === 720 ? "Noon" : `${(h + 11) % 12 + 1}:${String(m % 60).padStart(2, "0")} pm`;
}
$("form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const status = $("status"), send = $("send");
  if (!order.size) { status.textContent = "No pints yet"; return; }
  if (!ORDER_URL) { status.textContent = "Nothing was sent. This form is not connected yet."; return; }
  send.disabled = true; status.textContent = "Sending";
  try {
    const r = await fetch(ORDER_URL, { method: "POST", headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: JSON.stringify({ pints: [...order].map(([k, quantity]) => ({ flavor: FLAVORS[k].name, quantity })), total: pints() * PINT, pickup: $("time").value }) });
    if (!r.ok) throw new Error(r.status);
    order.clear(); list(); status.textContent = "Order sent.";
  } catch { status.textContent = "The order was not sent. Please try again."; }
  send.disabled = false;
});

/* ---------- start ---------- */
ui(); list(); layout(); wake();
document.fonts.load('100px "Bagel Fat One"').then(() => document.fonts.ready).then(() => { layout(); wake(); });
new ResizeObserver(() => { layout(); wake(); }).observe(stage);
