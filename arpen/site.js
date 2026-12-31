{
const $ = id => document.getElementById(id);
const src = p => `work/${p.file}.jpg`;
const calm = matchMedia('(prefers-reduced-motion:reduce)').matches;

$('yr').textContent = new Date().getFullYear();
$('clients').textContent = CLIENTS.join(', ');
$('agencies').textContent = AGENCIES.join(', ');
$('photographers').textContent = PHOTOGRAPHERS.join(', ');

/* Gallery and filters */
let shown = PROJECTS;
const types = ['All', ...new Set(PROJECTS.map(p => p.type))];
for (const t of types) {
  const b = document.createElement('button');
  b.type = 'button'; b.textContent = t;
  b.onclick = () => filter(t);
  $('filters').append(b);
}
function filter(t) {
  shown = PROJECTS.filter(p => t === 'All' || p.type === t);
  for (const b of $('filters').children) b.setAttribute('aria-pressed', b.textContent === t);
  $('grid').replaceChildren(...shown.map(p => {
    const b = document.createElement('button'), i = new Image(), c = document.createElement('strong'), s = document.createElement('span');
    b.type = 'button'; i.loading = 'lazy'; [i.width, i.height] = p.size || []; i.src = src(p); i.alt = '';
    c.textContent = p.client; s.textContent = p.title;
    const f = document.createElement('i'); f.className = 'ph'; f.append(i);
    if (p.moving && !calm) { b.onpointerenter = e => { if (e.pointerType === 'mouse') i.src = `work/${p.file}.gif`; }; b.onpointerleave = () => { i.src = src(p); }; }
    b.append(f, c, s); b.onclick = () => open(p, shown);
    return b;
  }));
  dispatchEvent(new Event('gallery'));
}
filter('All');

/* Full-size viewer */
let list = PROJECTS, at = 0;
function show(n) {
  const way = Math.sign(n - at);
  at = (n + list.length) % list.length;
  const p = list[at];
  $('vi').src = p.moving && !calm ? `work/${p.file}.gif` : src(p); $('vi').alt = `${p.client}: ${p.title}`;
  if (!calm) $('vi').animate([{ opacity: 0, transform: way ? `translateX(${way * 60}px)` : 'scale(.94)' }, { opacity: 1, transform: 'none' }], { duration: 380, easing: 'cubic-bezier(.22,1,.36,1)' });
  $('vt').textContent = p.client; $('vs').textContent = p.title + (p.photo ? `. Photographer: ${p.photo}` : '');
}
function open(p, from) { list = from; at = from.indexOf(p); show(at); $('view').showModal(); }
$('close').onclick = () => $('view').close();
$('prev').onclick = () => show(at - 1);
$('next').onclick = () => show(at + 1);
$('view').onkeydown = e => { if (e.key === 'ArrowLeft') show(at - 1); if (e.key === 'ArrowRight') show(at + 1); };

/* Cover: scrolling name, phone menu, and the header that appears once you pass it */
const root = document.documentElement;
const co = new IntersectionObserver(([e]) => { root.classList.toggle('oncover', e.isIntersecting); $('cover').classList.toggle('held', paused || !e.isIntersecting); }, { rootMargin: '-80px 0px 0px' });
let paused = false;
co.observe($('cover'));
$('still').onclick = () => { paused = !paused; $('cover').classList.toggle('held', paused); $('still').textContent = paused ? 'Play' : 'Pause'; };
function menu(on) {
  root.classList.toggle('menu', on); $('panel').inert = !on; $('burger').setAttribute('aria-expanded', on);
  if (on) $('shut').focus(); else $('burger').focus({ preventScroll: true });
}
$('burger').onclick = () => menu(true);
$('shut').onclick = $('shade').onclick = () => menu(false);
for (const a of $('panel').querySelectorAll('a')) a.addEventListener('click', () => menu(false));
addEventListener('keydown', e => { if (e.key === 'Escape' && root.classList.contains('menu')) menu(false); });

/* Spiral: tiles drift from the outer edge to the centre, forever. Scrolling pushes them along. */
const hero = $('hero'), TURNS = 3, END = .05;
const tiles = PROJECTS.filter(p => p.spiral !== false).map(p => {
  const el = document.createElement('button');
  el.className = 'tile'; el.type = 'button'; el.tabIndex = -1;
  el.style.backgroundImage = `url(tiles/${p.file}.jpg)`;
  el.onclick = () => open(p, PROJECTS);
  el.onpointerenter = e => { if (e.pointerType === 'mouse') { over = el; $('label').textContent = p.client; } };
  el.onpointerleave = () => { if (over === el) { over = null; $('label').textContent = tag; } };
  $('orbit').append(el);
  return el;
});
const tag = $('label').textContent;
let over = null, playing = !calm, seen = true, base = 0, push = 0, intro = calm ? 9e9 : 0, last = 0;
let cx, cy, R, size, mx = 0, my = 0, tx = 0, ty = 0;   // m: eased pointer position, t: its target
hero.addEventListener('pointermove', e => { if (e.pointerType === 'mouse' && !calm) { tx = e.clientX / innerWidth - .5; ty = e.clientY / innerHeight - .5; } });

function layout() {
  const w = hero.clientWidth, h = hero.clientHeight, phone = w < 820 && h > w, k = Math.max(Math.min(w / 1440, h / 900), .42);
  cx = w / 2; cy = h * (phone ? .47 : .45);
  R = phone ? Math.min(w * .66, h * .4) : 470 * k;
  size = phone ? Math.min(w * .17, 84) : 98 * k;
  for (const el of tiles) el.style.width = el.style.height = size + 'px';
  // The word fills the width, its baseline just under the bottom edge.
  const t = $('wordText'), pad = Math.max(8, w * .009);
  t.setAttribute('x', 0); t.setAttribute('y', 0); t.setAttribute('font-size', 100);
  const box = t.getBBox(), fs = Math.min(100 * (w - 2 * pad) / (t.getComputedTextLength() || 540), h * .5);
  t.setAttribute('font-size', fs); t.setAttribute('x', pad - box.x * fs / 100 - fs * .03); t.setAttribute('y', h + fs * .04);
  $('line1').style.bottom = fs * .72 + Math.max(2, 6 * k) + 'px';
}
function paint() {
  tiles.forEach((el, i) => {
    let d = (((base + i / tiles.length) % 1) + 1) % 1, o = Math.min(1, d * 10, (1 - d) * 10), s = 1;
    if (intro < 2000) {   // tiles appear from the outer edge inward
      const e = Math.sin(Math.max(0, Math.min(1, (intro - d * 1100) / 850)) * Math.PI / 2);
      d = Math.max(0, d - .024 * (1 - e)); o *= e; s = .85 + .15 * e;
    }
    // d is distance along the curve; solve for the turn so tiles stay evenly spaced
    const c = 1 - END, t = (1 - Math.sqrt(1 - d * (1 - END * END))) / c, a = t * TURNS * 2 * Math.PI, r = R * (1 - c * t);
    if (el === over) s = 1.35;
    el.style.transform = `translate(${cx + Math.cos(a) * r - size / 2 - mx * d * 130}px,${cy + Math.sin(a) * r - size / 2 - my * d * 130}px) rotate(${el === over ? 0 : 14 * Math.cos(a)}deg) scale(${s})`;
    el.style.opacity = o; el.style.zIndex = el === over ? 20 : 1 + Math.floor(d * 10);
  });
}
const name = () => { $('pause').textContent = playing ? 'Pause' : 'Play'; };
name();
$('pause').onclick = () => { playing = !playing; name(); };
let top = scrollY;
addEventListener('scroll', () => { if (!calm && playing) push += (scrollY - top) * .00011; top = scrollY; }, { passive: true });
const ro = new ResizeObserver(() => { layout(); paint(); }); ro.observe(hero);
const io = new IntersectionObserver(([e]) => { seen = e.isIntersecting; }); io.observe(hero);
layout(); paint();
document.fonts?.load('600 100px Inter').then(layout, () => {});
requestAnimationFrame(function tick(now) {
  requestAnimationFrame(tick);
  const dt = Math.min(now - last, 40); last = now;
  if (!seen || $('view').open) return;
  intro += dt;
  if (playing) { mx += (tx - mx) * dt / 300; my += (ty - my) * dt / 300; }
  if (playing && !over) base += .00001 * dt;
  const step = push * (1 - Math.exp(-dt / 110)); base += step; push -= step;
  paint();
});
}
