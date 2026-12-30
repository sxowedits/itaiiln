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
    b.type = 'button'; i.src = src(p); i.alt = ''; i.loading = 'lazy';
    c.textContent = p.client; s.textContent = p.title;
    b.append(i, c, s); b.onclick = () => open(p, shown);
    return b;
  }));
}
filter('All');

/* Full-size viewer */
let list = PROJECTS, at = 0;
function show(n) {
  at = (n + list.length) % list.length;
  const p = list[at];
  $('vi').src = p.moving && !calm ? `work/${p.file}.gif` : src(p); $('vi').alt = `${p.client}: ${p.title}`;
  $('vt').textContent = p.client; $('vs').textContent = p.title + (p.photo ? `. Photographer: ${p.photo}` : '');
}
function open(p, from) { list = from; show(from.indexOf(p)); $('view').showModal(); }
$('close').onclick = () => $('view').close();
$('prev').onclick = () => show(at - 1);
$('next').onclick = () => show(at + 1);
$('view').onkeydown = e => { if (e.key === 'ArrowLeft') show(at - 1); if (e.key === 'ArrowRight') show(at + 1); };

/* Curved ribbon */
const box = $('ribbon');
function flat() {
  box.classList.add('flat'); $('pause').hidden = true;
  box.replaceChildren(...PROJECTS.map(p => Object.assign(new Image(), { src: src(p), alt: p.client, onclick: () => open(p, PROJECTS) })));
}
// Blob URLs keep the pictures usable by WebGL inside sandboxed previews.
async function picture(p) {
  const i = new Image();
  try { i.src = URL.createObjectURL(await (await fetch(src(p))).blob()); } catch { i.src = src(p); }
  await i.decode();
  return i;
}
async function ribbon() {
  const gl = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  const pics = await Promise.all(PROJECTS.map(picture));
  gl.setPixelRatio(Math.min(devicePixelRatio, 2));
  box.append(gl.domElement);
  const scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(58, 1, .1, 60), band = new THREE.Group();
  scene.add(band);

  const SEG = 28, GAP = .07, R = 2.5;
  let total = 0;
  const cards = pics.map((img, n) => {
    const w = img.naturalWidth / img.naturalHeight, tex = new THREE.Texture(img);
    tex.minFilter = THREE.LinearFilter; tex.generateMipmaps = false;
    tex.anisotropy = gl.capabilities.getMaxAnisotropy(); tex.needsUpdate = true;
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, 1, SEG, 1),
      new THREE.MeshBasicMaterial({ map: tex, side: THREE.DoubleSide, vertexColors: true }));
    m.geometry.setAttribute('color', new THREE.BufferAttribute(new Float32Array((SEG + 1) * 6), 3));
    m.frustumCulled = false; m.userData = { x: total, w, p: PROJECTS[n] };
    total += w + GAP; band.add(m);
    return m;
  });

  // The band wraps the inside of a drum: far in the middle, sweeping past the viewer at both sides.
  function bend(shift) {
    let best = 9, mid = null;
    for (const m of cards) {
      const { x, w, p } = m.userData;
      let c = (((x + w / 2 - shift) % total) + total) % total;
      if (c > total / 2) c -= total;
      m.visible = Math.abs(c) < R * 2.1;
      if (Math.abs(c) < best) { best = Math.abs(c); mid = p; }
      if (!m.visible) continue;
      const pos = m.geometry.attributes.position, col = m.geometry.attributes.color;
      for (let r = 0; r < 2; r++) for (let i = 0; i <= SEG; i++) {
        const k = r * (SEG + 1) + i, a = (c - w / 2 + w * i / SEG) / R, y = r ? -.5 : .5;
        const lean = .08 * Math.sin(a * 1.4);
        pos.setXYZ(k, R * Math.sin(a), y + .2 * Math.sin(a * 1.5), -R * Math.cos(a) + y * lean * 2);
        const l = Math.max(.12, 1 - .3 * Math.pow(Math.abs(a), 2));
        col.setXYZ(k, l, l, l);
      }
      pos.needsUpdate = col.needsUpdate = true;
      m.geometry.computeBoundingSphere();
    }
    if (mid) $('now').textContent = mid.client;
  }

  function size() {
    const w = box.clientWidth, h = box.clientHeight;
    if (!w || !h) return;
    gl.setSize(w, h); cam.aspect = w / h;
    // Fill the height on wide screens; on phones step back so whole ads fit.
    const tan = Math.tan(cam.fov * Math.PI / 360);
    const d = Math.max(1 / (tan * 2 * .56), 1.25 / (tan * 2 * cam.aspect));
    cam.position.set(0, 0, d - R);
    band.rotation.z = -.05;
    cam.updateProjectionMatrix(); dirty = true;
  }

  let pos = cards[0].userData.w / 2, speed = 0, playing = !calm, dirty = true, seen = true, last = 0, held = null, moved = 0;
  const label = () => { $('pause').textContent = playing ? 'Pause' : 'Play'; };
  label();
  $('pause').onclick = () => { playing = !playing; label(); };
  const unit = () => .56 * box.clientHeight;   // pixels per ribbon unit at the centre, roughly

  box.onpointerdown = e => { if (e.button) return; held = { id: e.pointerId, x: e.clientX }; moved = 0; speed = 0; };
  addEventListener('pointermove', e => {
    if (!held || e.pointerId !== held.id) return;
    const dx = e.clientX - held.x; held.x = e.clientX; moved += Math.abs(dx);
    if (moved > 5) box.classList.add('drag');
    pos -= dx / unit(); speed = -dx / unit() * 60; dirty = true;
  });
  const drop = () => { held = null; box.classList.remove('drag'); if (calm) speed = 0; };
  addEventListener('pointerup', drop); addEventListener('pointercancel', drop);

  const ray = new THREE.Raycaster();
  box.onclick = e => {
    if (moved > 5) return;
    const b = box.getBoundingClientRect();
    ray.setFromCamera({ x: (e.clientX - b.left) / b.width * 2 - 1, y: 1 - (e.clientY - b.top) / b.height * 2 }, cam);
    const hit = ray.intersectObjects(cards.filter(m => m.visible))[0];
    if (hit) open(hit.object.userData.p, PROJECTS);
  };
  box.onkeydown = e => {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!d) return;
    e.preventDefault();
    if (calm) { pos += d * .8; dirty = true; } else speed = d * 2.6;
  };
  box.addEventListener('wheel', e => {
    if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
    e.preventDefault(); pos += e.deltaX / unit(); dirty = true;
  }, { passive: false });

  const ro = new ResizeObserver(size); ro.observe(box);
  const io = new IntersectionObserver(([e]) => { seen = e.isIntersecting; }); io.observe(box);
  size();
  requestAnimationFrame(function tick(t) {
    requestAnimationFrame(tick);
    const dt = Math.min((t - last) / 1000, .05); last = t;
    if (!seen || $('view').open) return;
    if (!held) {
      speed *= Math.exp(-3 * dt);
      const v = speed + (playing ? .16 : 0);
      if (Math.abs(v) > .001) { pos += v * dt; dirty = true; }
    }
    if (!dirty) return;
    dirty = false; bend(pos); gl.render(scene, cam);
  });
}
ribbon().catch(flat);
}
