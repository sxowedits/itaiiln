/* Extra motion. The page is complete without this file, and it does nothing for people who ask for less motion. */
if (!matchMedia('(prefers-reduced-motion:reduce)').matches) {
const $ = id => document.getElementById(id);
const cover = $('cover'), hero = $('hero');

/* Photos and headings reveal as they arrive */
const ro = new IntersectionObserver(list => {
  let n = 0;
  for (const e of list) if (e.isIntersecting) {
    e.target.style.setProperty('--wait', n++ * .07 + 's');
    e.target.classList.remove('off'); ro.unobserve(e.target);
  }
}, { rootMargin: '0px 0px -6% 0px' });
const hide = el => { el.classList.add('off'); ro.observe(el); };
const gallery = () => { ro.disconnect(); document.querySelectorAll('#grid button,.rise.off').forEach(hide); };
for (const h of document.querySelectorAll('.rise')) {
  h.innerHTML = h.textContent.split(' ').map((w, i) => `<span class="w"><span style="--wait:${i * .08}s">${w}</span></span>`).join(' ');
  h.classList.add('off');
}
gallery(); addEventListener('gallery', gallery);

/* Client names light up with the scroll */
$('clients').replaceChildren(...CLIENTS.flatMap((c, i) => {
  const s = document.createElement('span'); s.textContent = c + (i < CLIENTS.length - 1 ? ',' : '');
  return [s, ' '];
}));
const names = [...$('clients').children];

/* The letters of "Let's dance." do */
const dance = $('dance');
dance.innerHTML = [...dance.textContent].map((c, i) => `<span style="--wait:${i * .06}s">${c}</span>`).join('');
const dancing = new IntersectionObserver(([e]) => dance.classList.toggle('go', e.isIntersecting), { threshold: 1 });
dancing.observe(dance);

/* Rippling waves, drawn live over the still picture */
const cv = $('waves'), gl = cv.getContext('webgl2', { antialias: false, alpha: false });
let U = null;
if (gl) {
  const sh = (t, s) => { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); return o; };
  const pr = gl.createProgram();
  gl.attachShader(pr, sh(gl.VERTEX_SHADER, `#version 300 es
in vec2 p; void main(){ gl_Position = vec4(p, 0., 1.); }`));
  gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, `#version 300 es
precision highp float;
uniform vec2 size, mouse; uniform float t, unit; out vec4 o;
void main(){
  vec2 v = (gl_FragCoord.xy - size * .5) / unit - mouse * vec2(150., 90.); v.y = -v.y;
  float r = length(v), s = atan(v.y, v.x) - 1.5707963;
  float k = 1. + (.13 + .03 * sin(t * .5)) * cos(9. * s + .5 * sin(t * .31)) + .07 * cos(14. * s + .6 * sin(s) - .8 * sin(t * .23)) + .05 * cos(4. * s + sin(t * .4));
  float q = max(r / k, 1.), g = max(length(vec2(dFdx(q), dFdy(q))), 1e-4);
  float n = log(q / 210.) / .239 - t * .16;
  float d = abs(n - round(n)) * .239 * q / g / unit;
  float calm = clamp((q - 230.) / 200., 0., 1.), near = clamp(1. - (r - 260.) / 620., 0., 1.);
  vec3 c = mix(vec3(206., 28., 22.), vec3(150., 10., 16.), clamp((r - 420.) / 900., 0., 1.));
  vec3 l = mix(vec3(255., 112., 62.), vec3(255., 214., 160.), near);
  c = mix(c, vec3(255., 112., 62.), .3 * exp(-r * r / 108900.));
  c = mix(c, l, .22 * calm * exp(-d / 16.));
  c = mix(c, l, .62 * calm * exp(-d * d / 10.24));
  c += fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) * 6. - 3.;
  o = vec4(c / 255., 1.);
}`));
  gl.linkProgram(pr);
  if (gl.getProgramParameter(pr, gl.LINK_STATUS)) {
    gl.useProgram(pr);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(pr, 'p'); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    U = Object.fromEntries(['size', 'mouse', 't', 'unit'].map(n => [n, gl.getUniformLocation(pr, n)]));
    cv.addEventListener('webglcontextlost', () => { U = null; cv.classList.remove('on'); });
  }
}
let mx = 0, my = 0, tx = 0, ty = 0, time = 0, last = 0, speed = 0, top = scrollY, drawn = 0;
cover.addEventListener('pointermove', e => { if (e.pointerType === 'mouse') { tx = e.clientX / innerWidth - .5; ty = .5 - e.clientY / innerHeight; } });
function waves() {
  const k = Math.min(devicePixelRatio, 1.5), w = Math.round(cover.clientWidth * k), h = Math.round(cover.clientHeight * k);
  if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; gl.viewport(0, 0, w, h); }
  gl.uniform2f(U.size, w, h); gl.uniform2f(U.mouse, mx, my); gl.uniform1f(U.t, time); gl.uniform1f(U.unit, Math.max(w / 2400, h / 930));
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  if (!drawn++) cv.classList.add('on');
}

const band = cover.querySelector('.marquee'), word = $('word');
function scrolled() {
  const H = innerHeight, y = scrollY;
  band.style.setProperty('--drop', Math.min(y, H) * .35 + 'px');
  // "Selected work" climbs into place as its screen arrives
  const p = Math.max(0, Math.min(1, 1 - hero.getBoundingClientRect().top / H));
  word.style.transform = p < 1 ? `translateY(${(1 - p) * 26}%)` : '';
  const b = $('clients').getBoundingClientRect(), lit = (H * .82 - b.top) / b.height * names.length;
  names.forEach((s, i) => s.classList.toggle('dim', i > lit));
}
addEventListener('scroll', scrolled, { passive: true }); addEventListener('resize', scrolled); scrolled();

requestAnimationFrame(function tick(now) {
  requestAnimationFrame(tick);
  const dt = Math.min(now - last, 50); last = now;
  const v = (scrollY - top) / Math.max(dt, 1); top = scrollY;
  if (cover.classList.contains('held') || $('view').open || !dt) return;
  time += dt / 1000; mx += (tx - mx) * dt / 400; my += (ty - my) * dt / 400;
  speed += (Math.max(-4, Math.min(4, v)) - speed) * Math.min(1, dt / 120);
  // the name races and leans while you scroll
  const run = band.firstElementChild.getAnimations()[0];
  if (run) run.playbackRate = 1 + Math.abs(speed) * 2.5;
  band.style.setProperty('--lean', (-speed * 5).toFixed(2) + 'deg');
  if (U) waves();
});
}
