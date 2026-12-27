// The confetti of the 200 stars strip: once per visit and with the strip's button, and a little of it out of every
// button that is pressed. Nothing moves by itself for people who asked their system for less motion. To end the
// party, delete this file, stars.js, the strip in index.html and its styles.
(() => {
  const more = document.getElementById("throw");
  if (!more) return;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const colors = ["#ffd35c", "#ff2d9b", "#ff9cc9", "#ff8a3d", "#b04ce0", "#5be3d0"];
  const r = Math.random;
  let pieces = [], canvas = null, g = null;

  // a piece: `at` seconds after its birth it is at [x, y, size], or null when it is gone
  function add(count, make) {
    const born = performance.now();
    for (let i = 0; i < count; i++) {
      pieces.push({ born, color: colors[i % colors.length], turn: 2 + r() * 5, flip: 4 + r() * 6, from: r() * 6.3, w: 8 + r() * 6, h: 12 + r() * 8, ...make() });
    }
    if (canvas) return;
    canvas = document.createElement("canvas");
    canvas.className = "confetti";
    canvas.setAttribute("aria-hidden", "true");
    document.body.append(canvas);
    const scale = Math.min(devicePixelRatio || 1, 2);
    canvas.width = innerWidth * scale;
    canvas.height = innerHeight * scale;
    g = canvas.getContext("2d");
    g.scale(scale, scale);
    requestAnimationFrame(draw);
  }

  function draw(now) {
    g.clearRect(0, 0, innerWidth, innerHeight);
    pieces = pieces.filter((p) => {
      const t = (now - p.born) / 1000 - (p.wait || 0);
      if (t < 0) return true;
      const at = p.at(t);
      if (!at) return false;
      g.save();
      g.translate(at[0], at[1]);
      g.rotate(t * p.turn + p.from);
      g.scale(at[2], at[2] * Math.cos(t * p.flip + p.from));
      g.fillStyle = p.color;
      g.fillRect(-p.w / 2, -p.h / 2, p.w, p.h);
      g.restore();
      return true;
    });
    if (pieces.length) return requestAnimationFrame(draw);
    canvas.remove();
    canvas = null;
  }

  function rain() {
    if (pieces.some((p) => p.rain)) return;
    const w = innerWidth, h = innerHeight;
    add(Math.min(170, 60 + w / 8), () => {
      const x = r() * w, speed = 190 + r() * 210, sway = 14 + r() * 26, pace = 1.5 + r() * 2, from = r() * 6.3;
      return { rain: true, wait: r() * 2, at: (t) => (speed * t > h + 40 ? null : [x + Math.sin(t * pace + from) * sway, speed * t - 20, 1]) };
    });
  }

  function pop(button) {
    const b = button.getBoundingClientRect(), long = 0.9;
    add(18, () => {
      const side = r() * 2 - 1, x = b.left + b.width / 2 + side * b.width * 0.4, y = b.top + b.height * 0.2;
      const vx = side * 90 + (r() - 0.5) * 80, vy = -130 - r() * 130;
      return { w: 5 + r() * 3, h: 6 + r() * 5, flip: 12, turn: 7, at: (t) => (t > long ? null : [x + vx * t, y + vy * t + 280 * t * t, Math.min(1, (long - t) / 0.35)]) };
    });
  }

  document.addEventListener("click", (e) => {
    const button = e.target.closest?.("button, .btn");
    if (button === more) rain();
    else if (button && !button.disabled && !calm.matches) pop(button);
  }, true);

  let seen = false;
  try {
    seen = sessionStorage.getItem("party200") === "1";
    sessionStorage.setItem("party200", "1");
  } catch { /* storage is blocked: the confetti just comes each time */ }
  if (!seen && !calm.matches) rain();
})();
