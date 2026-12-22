// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

/* The Open Ontologies pixel intro, drawn in code.

   render(t, rgba) paints one 240 x 160 frame for time t in seconds. Three shots:
   the owl's eyes open in the dark and the moon rises behind it, it flies over a
   dawn landscape picking up three nodes that trail behind it on edges, and it
   lands on the title screen, on one edge of a graph between two nodes.

   The same function runs under Node (render.js writes the README animation and
   the still mark from it) and in a browser, on a canvas. */
(function (root, factory) {
  var api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  root.OOLogo = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  var W = 240, H = 160, FPS = 30, DUR = 11.5;
  var BAR = 20;                 // letterbox bars during the two cinematic shots
  var TB = 2.3, TC = 6.5;       // shot boundaries: flight starts, title starts

  // ---- palette (from the hand-drawn logo: cream disc, tan owl, teal nodes)
  var C = {
    black: [5, 6, 14], white: [255, 255, 255], sil: [7, 8, 20],
    star: [112, 126, 176], starHi: [236, 240, 255],
    moon: [245, 235, 212], moonSh: [226, 209, 176], glow: [34, 46, 92],
    teal: [94, 190, 182], tealHi: [200, 246, 238], tealMid: [64, 154, 148], tealLo: [34, 100, 104],
    txtTop: [255, 252, 234], txtMid: [252, 228, 170], txtLow: [234, 164, 88], txtOut: [30, 92, 100], txtSh: [6, 8, 22],
    sun: [255, 250, 222], sunGlow: [206, 232, 246],
    cloud: [255, 255, 255], cloudMid: [216, 234, 250], cloudLo: [178, 210, 242],
    mtn: [118, 146, 204], mtnLit: [150, 176, 224], mtnSnow: [238, 246, 255],
    hill: [84, 172, 112], hillLit: [150, 214, 128], hillLo: [56, 138, 104],
    tree: [20, 72, 68], treeLit: [36, 108, 86]
  };
  var SPR = {
    K: [26, 23, 36], O: [219, 150, 92], o: [176, 110, 62], C: [248, 236, 212], W: [255, 255, 255],
    T: [78, 172, 166], P: [18, 18, 26], B: [238, 134, 46], b: [196, 98, 30], m: [219, 150, 92],
    l: C.tealLo, t: C.tealMid, h: C.tealHi, G: C.teal
  };

  // ---- sprites drawn at 1x, then doubled with Scale2x for the big perched owl
  var OWL = [
    '...K................K...',
    '..KOK..............KOK..',
    '..KOOK............KOOK..',
    '..KOCOK..........KOCOK..',
    '..KOCOOKKKKKKKKKKOOCOK..',
    '..KOOOOOOOOOOOOOOOOOOK..',
    '.KOOOKKKKOOOOOOKKKKOOOK.',
    '.KOOKCCCCKOOOOKCCCCKOOK.',
    '.KOKCCTTCCKOOKCCTTCCKOK.',
    '.KOKCTTTTCKOOKCTTTTCKOK.',
    '.KOKCTTTTCKOOKCTTTTCKOK.',
    '.KOKCCTTCCKOOKCCTTCCKOK.',
    '.KOOKCCCCKBBBBKCCCCKOOK.',
    '.KOOOKKKKOKBBKOKKKKOOOK.',
    'KooOOOOCCCCbbCCCCOOOOooK',
    'KoooOOCCCCCCCCCCCCOOoooK',
    'KoooOCCCmCCmCCmCCCCOoooK',
    'KoooOCCCCCCCCCCCCCCOoooK',
    'KoooOCCCCmCCmCCmCCCOoooK',
    'KoooOCCCCCCCCCCCCCCOoooK',
    'KoooOCCCmCCmCCmCCCCOoooK',
    '.KooOOCCCCCCCCCCCCOOooK.',
    '.KoooOOCCCCCCCCCCOOoooK.',
    '..KKooOOOOOOOOOOOOooKK..',
    '....KKKBBKKKKKKBBKKK....',
    '......BBBB....BBBB......'
  ];
  var WING_UP = ['KK......', 'KoK.....', 'KooK....', '.KooK...', '.KoooK..', '..KoooK.', '..KooooK', '...KoooK', '....KKKK'];
  var WING_FLAT = ['........', '........', '........', 'KKKKK...', 'KooooKK.', '.KoooooK', '..KooooK', '...KKooK', '.....KKK'];
  var NODE = [
    '...llll...', '.llGGGGll.', '.lGhhGGGl.', 'lGhhGGGGGl', 'lGhGGGGGGl',
    'lGGGGGGGtl', 'lGGGGGGttl', '.lGGGGttl.', '.llttttll.', '...llll...'
  ];

  // ---- fonts
  var FBIG = {
    O: ['.#####.', '##...##', '##...##', '##...##', '##...##', '##...##', '##...##', '##...##', '.#####.'],
    P: ['######.', '##...##', '##...##', '##...##', '######.', '##.....', '##.....', '##.....', '##.....'],
    E: ['#######', '##.....', '##.....', '##.....', '#####..', '##.....', '##.....', '##.....', '#######'],
    N: ['##...##', '###..##', '###..##', '####.##', '##.####', '##..###', '##..###', '##...##', '##...##'],
    T: ['######', '..##..', '..##..', '..##..', '..##..', '..##..', '..##..', '..##..', '..##..'],
    L: ['##....', '##....', '##....', '##....', '##....', '##....', '##....', '##....', '######'],
    G: ['.#####.', '##...##', '##.....', '##.....', '##.####', '##...##', '##...##', '##...##', '.#####.'],
    I: ['####', '.##.', '.##.', '.##.', '.##.', '.##.', '.##.', '.##.', '####'],
    S: ['.#####.', '##...##', '##.....', '##.....', '.#####.', '.....##', '.....##', '##...##', '.#####.'],
    ' ': ['...', '...', '...', '...', '...', '...', '...', '...', '...']
  };
  var F57 = {
    A: ['.###.', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
    D: ['####.', '#...#', '#...#', '#...#', '#...#', '#...#', '####.'],
    E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####'],
    G: ['.###.', '#...#', '#....', '#.###', '#...#', '#...#', '.###.'],
    I: ['###', '.#.', '.#.', '.#.', '.#.', '.#.', '###'],
    L: ['#....', '#....', '#....', '#....', '#....', '#....', '#####'],
    N: ['#...#', '##..#', '#.#.#', '#.#.#', '#..##', '#...#', '#...#'],
    O: ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
    P: ['####.', '#...#', '#...#', '####.', '#....', '#....', '#....'],
    R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'],
    S: ['.####', '#....', '#....', '.###.', '....#', '....#', '####.'],
    T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'],
    U: ['#...#', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
    V: ['#...#', '#...#', '#...#', '#...#', '#...#', '.#.#.', '..#..'],
    Y: ['#...#', '#...#', '.#.#.', '..#..', '..#..', '..#..', '..#..'],
    '-': ['...', '...', '...', '###', '...', '...', '...'],
    ' ': ['...', '...', '...', '...', '...', '...', '...']
  };

  function check(rows, name) {
    for (var i = 1; i < rows.length; i++) if (rows[i].length !== rows[0].length) throw new Error(name + ' row ' + i + ' has width ' + rows[i].length);
  }
  check(OWL, 'OWL'); check(WING_UP, 'WING_UP'); check(WING_FLAT, 'WING_FLAT'); check(NODE, 'NODE');
  Object.keys(FBIG).forEach(function (k) { check(FBIG[k], 'FBIG ' + k); });
  Object.keys(F57).forEach(function (k) { check(F57[k], 'F57 ' + k); });

  // ---- small maths
  function clamp(v, a, b) { return v < a ? a : v > b ? b : v; }
  function easeOut(p) { p = clamp(p, 0, 1); return 1 - (1 - p) * (1 - p); }
  function easeBack(p) { p = clamp(p, 0, 1); var s = 1.9, q = p - 1; return 1 + q * q * ((s + 1) * q + s); }
  function hash(i, k) { var v = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return v - Math.floor(v); }
  function tri(u) { u = u - Math.floor(u); return 1 - Math.abs(2 * u - 1); }
  var BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
  function bay(x, y) { return (BAYER[y & 3][x & 3] + 0.5) / 16; }

  // ---- grids (arrays of char arrays), Scale2x, outlines, shape stamps
  function toGrid(rows) { return rows.map(function (r) { return r.split(''); }); }
  function blank(w, h) { var g = []; for (var y = 0; y < h; y++) { g.push([]); for (var x = 0; x < w; x++) g[y].push('.'); } return g; }
  function epx(g) {
    var h = g.length, w = g[0].length, o = blank(w * 2, h * 2);
    for (var y = 0; y < h; y++) for (var x = 0; x < w; x++) {
      var P = g[y][x], A = y > 0 ? g[y - 1][x] : '.', D = y < h - 1 ? g[y + 1][x] : '.', L = x > 0 ? g[y][x - 1] : '.', R = x < w - 1 ? g[y][x + 1] : '.';
      o[2 * y][2 * x] = (L === A && L !== D && A !== R) ? A : P;
      o[2 * y][2 * x + 1] = (A === R && A !== L && R !== D) ? R : P;
      o[2 * y + 1][2 * x] = (D === L && D !== R && L !== A) ? L : P;
      o[2 * y + 1][2 * x + 1] = (R === D && R !== A && D !== L) ? D : P;
    }
    return o;
  }
  function ell(cx, cy, rx, ry) { return function (x, y) { var a = (x - cx) / rx, b = (y - cy) / ry; return a * a + b * b <= 1; }; }
  function poly(p) {
    return function (x, y) {
      var inside = false;
      for (var i = 0, j = p.length - 1; i < p.length; j = i++) {
        if ((p[i][1] > y) !== (p[j][1] > y) && x < (p[j][0] - p[i][0]) * (y - p[i][1]) / (p[j][1] - p[i][1]) + p[i][0]) inside = !inside;
      }
      return inside;
    };
  }
  function both(a, b) { return function (x, y) { return a(x, y) && b(x, y); }; }
  function stamp(g, test, ch, outline) {
    var h = g.length, w = g[0].length, m = [], x, y;
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) m.push(test(x + 0.5, y + 0.5));
    if (outline) for (y = 0; y < h; y++) for (x = 0; x < w; x++) {
      if (!m[y * w + x] && ((x > 0 && m[y * w + x - 1]) || (x < w - 1 && m[y * w + x + 1]) || (y > 0 && m[(y - 1) * w + x]) || (y < h - 1 && m[(y + 1) * w + x]))) g[y][x] = 'K';
    }
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) if (m[y * w + x]) g[y][x] = ch;
  }
  function rim(g) {
    var h = g.length, w = g[0].length, add = [], x, y;
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) {
      if (g[y][x] === '.' && ((x > 0 && g[y][x - 1] !== '.') || (x < w - 1 && g[y][x + 1] !== '.') || (y > 0 && g[y - 1][x] !== '.') || (y < h - 1 && g[y + 1][x] !== '.'))) add.push([x, y]);
    }
    add.forEach(function (p) { g[p[1]][p[0]] = 'K'; });
    return g;
  }

  var OWL2 = epx(toGrid(OWL)), WING_UP2 = epx(toGrid(WING_UP)), WING_FLAT2 = epx(toGrid(WING_FLAT)), NODE2 = epx(toGrid(NODE));

  // the owl in flight, side on, built from shapes; anchor at (20, 20)
  function buildFly(pose) {
    var g = blank(46, 42);
    var body = ell(20, 20, 10.5, 7.5), head = ell(30, 14, 7.6, 7.6);
    stamp(g, poly([[2.5, 19], [12, 17], [13, 24], [3.5, 26.5]]), 'o', true);
    stamp(g, ell(17, 28, 1.9, 1.4), 'B', true); stamp(g, ell(22.5, 28.3, 1.9, 1.4), 'B', true);
    stamp(g, body, 'O', true);
    stamp(g, both(ell(22, 23.6, 8.6, 4.3), body), 'C', false);
    g[22][18] = 'm'; g[22][22] = 'm'; g[24][20] = 'm'; g[24][24] = 'm'; g[22][26] = 'm';
    stamp(g, poly([[24, 10.5], [25.8, 2.5], [30.5, 8]]), 'O', true);
    stamp(g, poly([[31, 8], [35.4, 3.2], [37, 11]]), 'O', true);
    stamp(g, head, 'O', true);
    stamp(g, both(ell(32.6, 14.6, 5.3, 5.3), head), 'C', false);
    stamp(g, ell(33, 14, 3.1, 3.1), 'T', true);
    g[13][33] = 'P'; g[13][34] = 'W'; g[14][33] = 'P'; g[14][34] = 'P';
    stamp(g, poly([[37.3, 14.2], [41.6, 16.6], [37.3, 18.4]]), 'B', true);
    if (pose === 0) {
      stamp(g, poly([[14, 19.5], [24.5, 19.5], [23.5, 11.5], [19.5, 4.5], [13, 0.6], [11.4, 7], [12.6, 13.5]]), 'o', true);
      stamp(g, poly([[16.5, 17.5], [22.5, 17.5], [21.8, 12], [18.6, 6.6], [15.4, 4.4], [14.6, 9.5]]), 'O', false);
    } else if (pose === 1) {
      stamp(g, poly([[11.5, 16.5], [25.5, 16.5], [26.5, 21], [13, 23.5], [5, 21]]), 'o', true);
      stamp(g, poly([[14, 18], [24, 18], [24.5, 20], [15, 21]]), 'O', false);
    } else {
      stamp(g, poly([[14, 20.5], [24.5, 20.5], [23.5, 28.5], [19.5, 35.5], [13, 39.4], [11.4, 33], [12.6, 26.5]]), 'o', true);
      stamp(g, poly([[16.5, 22.5], [22.5, 22.5], [21.8, 28], [18.6, 33.4], [15.4, 35.6], [14.6, 30.5]]), 'O', false);
    }
    return rim(g);
  }
  var FLY = [buildFly(0), buildFly(1), buildFly(2)];

  // title lettering: 1x letters doubled, plus a one-pixel outline
  var TITLE = 'OPEN ONTOLOGIES', SUB = 'AI-NATIVE ONTOLOGY ENGINE', PROMPT = 'LOAD YOUR ONTOLOGY TO START';
  var TITLE_G = (function () {
    var rows = [], r, i;
    for (r = 0; r < 9; r++) { var line = ''; for (i = 0; i < TITLE.length; i++) line += FBIG[TITLE[i]][r] + (i < TITLE.length - 1 ? '.' : ''); rows.push(line); }
    var g = epx(toGrid(rows)), h = g.length, w = g[0].length, o = blank(w + 2, h + 2), x, y, a, b;
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) if (g[y][x] === '#') {
      for (a = -1; a <= 1; a++) for (b = -1; b <= 1; b++) if (o[y + 1 + a][x + 1 + b] === '.') o[y + 1 + a][x + 1 + b] = 'k';
    }
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) if (g[y][x] === '#') o[y + 1][x + 1] = '#';
    return o;
  })();
  var TITLE_W = TITLE_G[0].length - 2, TITLE_X = Math.round((W - TITLE_W) / 2), TITLE_Y = 96;

  // ---- layout of the perch (shared by the night shot and the title)
  var MOON_X = 119.5, MOON_Y = 52, MOON_R = 38;
  var OX = 96, OY = 31;                  // 48 x 52 owl
  var WIRE_Y = 81, NODE_LX = 30, NODE_RX = 190, NODE_Y = 72;

  // ---- drawing primitives
  function px(fb, x, y, c) {
    if (x < 0 || y < 0 || x >= W || y >= H) return;
    var i = (y * W + x) * 4;
    fb[i] = c[0]; fb[i + 1] = c[1]; fb[i + 2] = c[2]; fb[i + 3] = 255;
  }
  function sprite(fb, g, x, y, flip, force) {
    var w = g[0].length;
    for (var r = 0; r < g.length; r++) for (var c = 0; c < w; c++) {
      var ch = g[r][flip ? w - 1 - c : c];
      if (ch !== '.') px(fb, x + c, y + r, force || SPR[ch]);
    }
  }
  function textWidth(str, font) {
    var w = 0;
    for (var i = 0; i < str.length; i++) w += font[str[i]][0].length + (i < str.length - 1 ? 1 : 0);
    return w;
  }
  function text(fb, str, x, y, font, colour, clipX) {
    var cx = x;
    for (var i = 0; i < str.length; i++) {
      var g = font[str[i]];
      for (var r = 0; r < g.length; r++) for (var c = 0; c < g[r].length; c++) {
        if (g[r][c] === '#' && (clipX === undefined || cx + c < clipX)) px(fb, cx + c, y + r, colour);
      }
      cx += g[0].length + 1;
    }
  }
  function line(fb, x0, y0, x1, y1, c) {
    x0 = Math.round(x0); y0 = Math.round(y0); x1 = Math.round(x1); y1 = Math.round(y1);
    var dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1, e = dx + dy, guard = 0;
    while (guard++ < 600) {
      px(fb, x0, y0, c);
      if (x0 === x1 && y0 === y1) break;
      var e2 = 2 * e;
      if (e2 >= dy) { e += dy; x0 += sx; }
      if (e2 <= dx) { e += dx; y0 += sy; }
    }
  }
  function fade(fb, a, c) {
    a = Math.round(clamp(a, 0, 1) * 8) / 8;          // eight steps, like a palette fade
    if (a <= 0) return;
    for (var i = 0; i < W * H * 4; i += 4) { fb[i] += (c[0] - fb[i]) * a; fb[i + 1] += (c[1] - fb[i + 1]) * a; fb[i + 2] += (c[2] - fb[i + 2]) * a; }
  }
  // banded vertical gradient with dithered seams, precomputed per row
  function makeSky(stops, bands) {
    var rows = [];
    for (var y = 0; y < H; y++) {
      var i = 0;
      while (i < stops.length - 2 && y >= stops[i + 1][0]) i++;
      var f = clamp((y - stops[i][0]) / (stops[i + 1][0] - stops[i][0]), 0, 0.9999), g = f * bands, b = Math.floor(g), fr = g - b;
      var mix = function (k) { var a = stops[i][1], c = stops[i + 1][1]; return [Math.round(a[0] + (c[0] - a[0]) * k), Math.round(a[1] + (c[1] - a[1]) * k), Math.round(a[2] + (c[2] - a[2]) * k)]; };
      rows.push([mix(b / bands), mix((b + 1) / bands), fr > 0.55 ? (fr - 0.55) / 0.45 : 0]);
    }
    return function (x, y) { var r = rows[y]; return bay(x, y) < r[2] ? r[1] : r[0]; };
  }
  var DUSK = makeSky([[0, [8, 10, 26]], [56, [15, 21, 52]], [108, [24, 40, 84]], [159, [36, 74, 112]]], 3);
  var DAWN = makeSky([[BAR, [38, 88, 196]], [58, [78, 142, 230]], [92, [150, 206, 244]], [114, [255, 232, 190]], [159, [255, 232, 190]]], 3);

  var STARS = (function () {
    var out = [], n = 0;
    while (out.length < 64 && n++ < 4000) {
      var x = 2 + Math.floor(hash(n, 1) * (W - 4)), y = 2 + Math.floor(hash(n, 2) * 90);
      var dx = x - MOON_X, dy = y - MOON_Y;
      if (dx * dx + dy * dy < (MOON_R + 7) * (MOON_R + 7)) continue;
      if (y > 64 && x > 22 && x < 218) continue;                    // keep the perch and the title clean
      var ok = true;
      for (var i = 0; i < out.length; i++) if (Math.abs(out[i].x - x) < 6 && Math.abs(out[i].y - y) < 6) ok = false;
      if (ok) out.push({ x: x, y: y, ph: hash(n, 3) * 7, big: hash(n, 4) < 0.2 });
    }
    return out;
  })();
  function stars(fb, t, still) {
    for (var i = 0; i < STARS.length; i++) {
      var s = STARS[i], hi = still ? s.big : (Math.floor((t + s.ph) * 3) % 7 === 0);
      px(fb, s.x, s.y, hi ? C.starHi : C.star);
      if (hi && s.big) { px(fb, s.x - 1, s.y, C.star); px(fb, s.x + 1, s.y, C.star); px(fb, s.x, s.y - 1, C.star); px(fb, s.x, s.y + 1, C.star); }
    }
  }
  function moon(fb, cx, cy, r, craters) {
    var x, y;
    for (y = Math.floor(cy - r - 6); y <= cy + r + 6; y++) for (x = Math.floor(cx - r - 6); x <= cx + r + 6; x++) {
      var dx = x - cx, dy = y - cy, d2 = dx * dx + dy * dy;
      if (d2 <= r * r) {
        px(fb, x, y, ((dx + 7) * (dx + 7) + (dy + 7) * (dy + 7) > (r - 3) * (r - 3)) ? C.moonSh : C.moon);
      } else if (d2 <= (r + 5) * (r + 5) && y >= 0 && x >= 0 && bay(x, y) < 0.62 - (Math.sqrt(d2) - r) / 8) px(fb, x, y, C.glow);
    }
    if (craters) {
      var cr = [[-31, -9, 2], [-29, 5, 1], [30, -16, 2], [-22, 22, 1], [12, -33, 2], [-9, 33, 2], [18, 31, 1], [-34, -1, 1]];
      for (var i = 0; i < cr.length; i++) for (y = 0; y < cr[i][2]; y++) for (x = 0; x < cr[i][2] + 1; x++) px(fb, Math.round(cx + cr[i][0]) + x, Math.round(cy + cr[i][1]) + y, C.moonSh);
    }
  }
  function twinkle(fb, x, y) {
    var i;
    for (i = -1; i <= 1; i++) { px(fb, x + i, y, C.white); px(fb, x, y + i, C.white); }
    for (i = 2; i <= 3; i++) { px(fb, x - i, y, C.tealHi); px(fb, x + i, y, C.tealHi); px(fb, x, y - i, C.tealHi); px(fb, x, y + i, C.tealHi); }
  }

  // the perched owl at 2x. o: { y, dx, dy, blink, wings, sil, slit }
  function perchOwl(fb, ox, oy, o) {
    if (o.wings) {
      var wg = o.wings === 'up' ? WING_UP2 : WING_FLAT2;
      sprite(fb, wg, ox - 12, oy + 14, false, o.sil ? C.sil : null);
      sprite(fb, wg, ox + 44, oy + 14, true, o.sil ? C.sil : null);
    }
    sprite(fb, OWL2, ox, oy, false, o.sil ? C.sil : null);
    if (o.eyes === false) return;
    for (var e = 0; e < 2; e++) {
      var ex = 10 + e * 20, ey = 16, i, j;       // 8 x 8 iris block inside the sprite
      if (o.blink) {
        if (!o.sil) {
          for (j = 0; j < 8; j++) for (i = 0; i < 8; i++) if (OWL2[ey + j][ex + i] === 'T') px(fb, ox + ex + i, oy + ey + j, SPR.C);
          for (j = 4; j < 6; j++) for (i = -1; i < 9; i++) px(fb, ox + ex + i, oy + ey + j, SPR.K);
        }
        continue;
      }
      if (o.sil) {
        for (j = 0; j < 8; j++) for (i = 0; i < 8; i++) if (OWL2[ey + j][ex + i] === 'T' && (!o.slit || j === 3 || j === 4)) px(fb, ox + ex + i, oy + ey + j, C.teal);
        if (o.slit) continue;
      }
      var pxl = ox + ex + 2 + o.dx * 2, pyl = oy + ey + 2 + o.dy * 2;
      for (j = 0; j < 4; j++) for (i = 0; i < 4; i++) px(fb, pxl + i, pyl + j, SPR.P);
      for (j = 0; j < 2; j++) for (i = 2; i < 4; i++) px(fb, pxl + i, pyl + j, SPR.W);
    }
  }
  function perch(fb, sil) {
    for (var x = NODE_LX + 10; x < NODE_RX + 10; x++) {
      px(fb, x, WIRE_Y, sil ? C.sil : C.teal); px(fb, x, WIRE_Y + 1, sil ? C.sil : C.teal); px(fb, x, WIRE_Y + 2, sil ? C.sil : C.tealLo);
    }
    sprite(fb, NODE2, NODE_LX, NODE_Y, false, sil ? C.sil : null);
    sprite(fb, NODE2, NODE_RX, NODE_Y, false, sil ? C.sil : null);
  }

  // ---- shot 1: eyes in the dark, moonrise, take-off
  function sceneNight(t, fb, f) {
    var x, y, k = clamp((t - 0.9) / 0.9, 0, 1), kq = Math.round(k * 6) / 6;
    for (y = 0; y < H; y++) for (x = 0; x < W; x++) {
      var sc = DUSK(x, y), si = (y * W + x) * 4;
      fb[si] = C.black[0] + (sc[0] - C.black[0]) * kq; fb[si + 1] = C.black[1] + (sc[1] - C.black[1]) * kq; fb[si + 2] = C.black[2] + (sc[2] - C.black[2]) * kq; fb[si + 3] = 255;
    }
    if (k > 0.6) stars(fb, t, false);
    if (k > 0) moon(fb, MOON_X, MOON_Y + (1 - easeOut(k)) * 122, MOON_R, k >= 1);
    perch(fb, true);
    var o = { sil: true, dx: 0, dy: 0, blink: false, wings: null, slit: false, eyes: true }, oy = OY;
    if (t < 0.35) o.eyes = false;
    else if (t < 0.45) o.slit = true;
    if (t >= 0.95 && t < 1.05) o.eyes = false;
    if (t >= 1.2 && t < 1.5) o.dx = -1;
    if (t >= 1.5 && t < 1.8) o.dx = 1;
    if (t >= 1.85) o.dy = -1;
    if (t >= 2.0 && t < 2.07) oy = OY + 2;
    if (t >= 2.07) { var q = t - 2.07; oy = OY - Math.round(1600 * q * q); o.wings = (f % 4) < 2 ? 'up' : 'flat'; }
    if (oy > -70) perchOwl(fb, OX, oy, o);
    fade(fb, (t - 2.13) / 0.17, C.white);
  }

  // ---- shot 2: dawn flight, towing a triple
  var HITS = [1.2, 2.0, 2.8];
  function owlX(s) { if (s < 0.7) return -30 + 126 * easeOut(s / 0.7); if (s < 3.5) return 96 + 14 * (s - 0.7) / 2.8; var q = (s - 3.5) / 0.7; return 110 + 440 * q * q; }
  function owlY(s) { s = Math.max(0, s); var a = Math.min(1, s / 0.7); return 64 + 44 * (1 - easeOut(a)) + 6 * Math.sin(s * 2.6) * a; }
  var CLOUDS = [
    { x: 30, y: 38, k: 1.0, v: 9 }, { x: 150, y: 30, k: 0.7, v: 6 }, { x: 250, y: 52, k: 1.25, v: 14 },
    { x: 360, y: 34, k: 0.85, v: 7 }, { x: 430, y: 62, k: 1.1, v: 12 }
  ];
  var PUFFS = [[0, 0, 8], [-9, 3, 5.5], [10, 2, 6.5], [18, 4, 4.5], [-16, 5, 3.6]];
  function cloud(fb, cx, cy, k) {
    for (var y = -9; y <= 7; y++) for (var x = -22; x <= 25; x++) {
      var inside = false;
      for (var i = 0; i < PUFFS.length && !inside; i++) { var dx = x / k - PUFFS[i][0], dy = y / k - PUFFS[i][1]; if (dx * dx + dy * dy <= PUFFS[i][2] * PUFFS[i][2]) inside = true; }
      if (inside && y / k <= 6) px(fb, Math.round(cx + x), Math.round(cy + y), y / k > 4.4 ? C.cloudLo : y / k > 1.5 ? C.cloudMid : C.cloud);
    }
  }
  function mtnH(wx) { return 5 + 17 * tri(wx / 97) + 9 * tri(wx / 41 + 0.37) + 4 * tri(wx / 19 + 0.71); }
  function hillH(wx) { return 11 + 8 * Math.sin(wx / 37) + 5 * Math.sin(wx / 19 + 1.3); }
  function sceneFlight(s, fb, f) {
    var x, y, i, k;
    for (y = BAR; y < H - BAR; y++) for (x = 0; x < W; x++) px(fb, x, y, DAWN(x, y));
    // sun and its glow
    for (y = 60; y < 114; y++) for (x = 158; x < 214; x++) {
      var sd = Math.sqrt((x - 185.5) * (x - 185.5) + (y - 87.5) * (y - 87.5));
      if (sd <= 13) px(fb, x, y, C.sun); else if (sd <= 17) px(fb, x, y, C.sunGlow); else if (sd <= 22 && bay(x, y) < 0.5) px(fb, x, y, C.sunGlow);
    }
    for (i = 0; i < CLOUDS.length; i++) { var cl = CLOUDS[i]; cloud(fb, ((cl.x - s * cl.v) % 520 + 520) % 520 - 40, cl.y, cl.k); }
    // far mountains, hills, near treetops: three scroll speeds
    for (x = 0; x < W; x++) {
      var wm = x + s * 14 + 60, mh = mtnH(wm), mtop = Math.round(113 - mh), lit = mtnH(wm + 2) < mh;
      for (y = mtop; y < 126; y++) px(fb, x, y, (mh > 23 && y - mtop < (mh - 23) * 0.55) ? C.mtnSnow : lit && y - mtop < 9 ? C.mtnLit : C.mtn);
      var wh = x + s * 34 + 20, htop = Math.round(125 - hillH(wh));
      for (y = htop; y < H - BAR; y++) px(fb, x, y, y - htop < 2 ? C.hillLit : (y - htop > 7 && bay(x, y) < (y - htop - 7) / 10) ? C.hillLo : C.hill);
      var wt = x + s * 96, cell = Math.floor(wt / 15);
      for (y = 118; y < H - BAR; y++) {
        var hit = y >= 137, litT = false;
        for (k = cell - 1; k <= cell + 1; k++) {
          var tcx = k * 15 + 7 + hash(k, 5) * 6, tcy = 134 + hash(k, 6) * 6 - 3, tr = 8.5 + hash(k, 7) * 4, ddx = wt - tcx, ddy = y - tcy;
          if (ddx * ddx + ddy * ddy <= tr * tr) { hit = true; if ((ddx + 3) * (ddx + 3) + (ddy + 3.5) * (ddy + 3.5) <= (tr - 3.5) * (tr - 3.5)) litT = true; }
        }
        if (hit) px(fb, x, y, litT ? C.treeLit : C.tree);
      }
    }
    // speed lines
    var nl = s > 3.3 ? 16 : s > 0.5 ? 5 : 0;
    for (i = 0; i < nl; i++) {
      var ly = BAR + 6 + Math.floor(hash(i, 8) * 86), lx = Math.round(((hash(i, 9) * 420 - s * (260 + hash(i, 10) * 160)) % 420 + 420) % 420) - 90, ll = 10 + Math.floor(hash(i, 11) * 22);
      for (x = 0; x < ll; x++) px(fb, lx + x, ly, C.white);
    }
    // nodes: float in from the right, get picked up, trail behind on edges
    var pts = [[owlX(s) - 7, owlY(s) + 8]], bursts = [];
    for (k = 0; k < HITS.length; k++) {
      var sk = HITS[k], hx = owlX(sk) + 16, hy = owlY(sk), nx, ny;
      if (s < sk) { nx = hx + (sk - s) * 110; ny = hy + 2 * Math.sin(s * 5 + k * 2); if (nx < W + 8) sprite(fb, toNode, Math.round(nx) - 5, Math.round(ny) - 5); }
      else {
        var p = easeOut((s - sk) / 0.25), tx = owlX(s) - 26 - 20 * k, ty = owlY(s - 0.12 * (k + 1)) + 8;
        pts.push([hx + (tx - hx) * p, hy + (ty - hy) * p]);
        if (s - sk < 0.2) bursts.push([hx, hy, 5 + (s - sk) / 0.2 * 11]);
      }
    }
    for (i = 0; i < pts.length - 1; i++) {
      line(fb, pts[i][0], pts[i][1] + 1, pts[i + 1][0], pts[i + 1][1] + 1, C.tealLo);
      line(fb, pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1], C.tealHi);
    }
    for (i = 1; i < pts.length; i++) sprite(fb, toNode, Math.round(pts[i][0]) - 5, Math.round(pts[i][1]) - 5);
    sprite(fb, FLY[[0, 1, 2, 1][Math.floor(f / (s > 3.5 ? 2 : 3)) % 4]], Math.round(owlX(s)) - 20, Math.round(owlY(s)) - 20);
    for (i = 0; i < bursts.length; i++) for (k = 0; k < 20; k++) {
      var an = k / 20 * Math.PI * 2;
      px(fb, Math.round(bursts[i][0] + Math.cos(an) * bursts[i][2]), Math.round(bursts[i][1] + Math.sin(an) * bursts[i][2]), C.white);
    }
    fade(fb, 1 - s / 0.2, C.white);
    fade(fb, (s - 3.88) / 0.32, C.white);
  }
  var toNode = toGrid(NODE);

  // ---- shot 3: the title screen
  function title(fb, yo, shine) {
    var h = TITLE_G.length, w = TITLE_G[0].length, x, y, ch;
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) if (TITLE_G[y][x] !== '.') { px(fb, TITLE_X - 1 + x + 1, TITLE_Y - 1 + y + yo + 2, C.txtSh); px(fb, TITLE_X - 1 + x + 2, TITLE_Y - 1 + y + yo + 2, C.txtSh); }
    for (y = 0; y < h; y++) for (x = 0; x < w; x++) {
      ch = TITLE_G[y][x];
      if (ch === '.') continue;
      var c = C.txtOut;
      if (ch === '#') {
        var r = y - 1, ax = TITLE_X - 1 + x, d = ax + r - shine;
        c = r < 2 ? C.txtTop : r < 7 ? (r === 6 && bay(ax, r) < 0.5 ? C.txtMid : C.txtTop) : r < 12 ? C.txtMid : r < 14 ? (bay(ax, r) < 0.5 ? C.txtLow : C.txtMid) : C.txtLow;
        if ((d >= 0 && d < 7) || (d >= 11 && d < 13)) c = C.white;
      }
      px(fb, TITLE_X - 1 + x, TITLE_Y - 1 + y + yo, c);
    }
  }
  function sceneTitle(u, fb, still) {
    var x, y;
    for (y = 0; y < H; y++) for (x = 0; x < W; x++) px(fb, x, y, DUSK(x, y));
    stars(fb, u, still);
    moon(fb, MOON_X, MOON_Y, MOON_R, true);
    perch(fb, false);
    if (!still) {
      if (u >= 2.3 && u < 2.44) twinkle(fb, NODE_RX + 5, NODE_Y + 5);
      if (u >= 3.5 && u < 3.64) twinkle(fb, NODE_LX + 5, NODE_Y + 5);
    }
    var o = { sil: false, dx: 0, dy: 0, blink: false, wings: null }, oy = OY;
    if (!still) {
      if (u >= 0.5 && u < 1.7) o.dy = 1;
      if (u >= 0.95 && u < 1.08) { oy = OY - 2; o.blink = true; }
      if ((u >= 2.6 && u < 2.7) || (u >= 2.85 && u < 2.95)) o.blink = true;
      if (u >= 3.4 && u < 3.75) o.dx = 1;
    }
    perchOwl(fb, OX, oy, o);

    if (still) title(fb, 0, -99);
    else if (u >= 0.5) {
      var yo = Math.round(74 * (1 - easeBack((u - 0.5) / 0.5)));
      var sh = (u >= 1.35 && u < 1.9) ? TITLE_X - 20 + (u - 1.35) / 0.55 * (TITLE_W + 40) : (u >= 3.7 && u < 4.25) ? TITLE_X - 20 + (u - 3.7) / 0.55 * (TITLE_W + 40) : -99;
      title(fb, yo, sh);
    }
    var sw = textWidth(SUB, F57), sx = Math.round((W - sw) / 2);
    if (still || u >= 1.7) {
      var clip = still ? undefined : sx + (u - 1.7) / 0.45 * sw;
      text(fb, SUB, sx + 1, TITLE_Y + 26, F57, C.txtSh, clip === undefined ? undefined : clip + 1);
      text(fb, SUB, sx, TITLE_Y + 25, F57, C.teal, clip);
    }
    if (!still && u >= 2.3 && (Math.floor((u - 2.3) / 0.375) % 2 === 0)) {
      var pw = textWidth(PROMPT, F57), pxx = Math.round((W - pw) / 2);
      text(fb, PROMPT, pxx + 1, 143, F57, C.txtSh);
      text(fb, PROMPT, pxx, 142, F57, C.txtTop);
    }
    if (!still) fade(fb, 1 - u / 0.35, C.white);
  }

  // ---- one frame
  function render(t, fb, opts) {
    opts = opts || {};
    if (opts.still) { sceneTitle(99, fb, true); return fb; }
    var f = Math.floor(t * FPS + 1e-6), x, y;
    t = f / FPS;
    if (t < TB) sceneNight(t, fb, f);
    else if (t < TC) sceneFlight(t - TB, fb, f);
    else sceneTitle(t - TC, fb, false);
    if (t < TC) for (y = 0; y < H; y++) if (y < BAR || y >= H - BAR) for (x = 0; x < W; x++) px(fb, x, y, C.black);
    if (t >= DUR - 0.3) fade(fb, (t - (DUR - 0.3)) / 0.3 + 0.125, C.black);
    return fb;
  }

  // ---- sound: the event list render.js turns into the video's audio track
  var SFX = (function () {
    var out = [], i, j;
    var hz = function (m) { return 440 * Math.pow(2, (m - 69) / 12); };
    var add = function (t, m, d, v, w, m1) { out.push({ t: t, f0: w === 'noise' ? 0 : hz(m), f1: w === 'noise' ? 0 : hz(m1 === undefined ? m : m1), d: d, v: v, w: w || 'square' }); };
    // night: blips for the eyes, a rising drone for the moon, a whoosh for the take-off
    add(0.35, 88, 0.06, 0.10); add(0.45, 95, 0.08, 0.10); add(0.97, 91, 0.04, 0.06);
    add(0.9, 50, 1.1, 0.26, 'triangle', 57);
    add(1.2, 74, 0.18, 0.06); add(1.4, 81, 0.18, 0.06); add(1.6, 86, 0.22, 0.07);
    add(2.05, 62, 0.24, 0.12, 'square', 86); add(2.05, 0, 0.3, 0.10, 'noise'); add(2.2, 0, 0.35, 0.14, 'noise');
    // flight: seven chords, four eighth-notes each
    var e = 0.15, t0 = TB + 0.1;
    var bass = [50, 49, 47, 43, 42, 43, 45];
    var lead = [[78, 81, 86, 81], [76, 81, 85, 81], [74, 78, 83, 78], [74, 79, 83, 79], [78, 81, 86, 90], [79, 83, 86, 91], [81, 85, 88, 93]];
    for (i = 0; i < 7; i++) for (j = 0; j < 4; j++) {
      var tt = t0 + (i * 4 + j) * e;
      add(tt, bass[i] + (j % 2 ? 12 : 0), 0.14, 0.30, 'triangle');
      add(tt, lead[i][j], 0.14, 0.10);
      if (j % 2 === 0) add(tt, 46, 0.07, 0.16, 'square', 30); else add(tt, 0, 0.025, 0.05, 'noise');
    }
    for (i = 0; i < HITS.length; i++) { add(TB + HITS[i], 95, 0.05, 0.12); add(TB + HITS[i] + 0.05, 100, 0.09, 0.12); }
    add(TB + 3.6, 0, 0.5, 0.12, 'noise'); add(TC - 0.05, 0, 0.6, 0.16, 'noise');
    // title: the logo lands, then a short fanfare
    var u0 = TC + 1.0;
    add(u0 - 0.05, 38, 0.2, 0.26, 'square', 26);
    [81, 86, 90].forEach(function (m, n) { add(u0 + n * 0.1, m, 0.1, 0.12); });
    add(u0 + 0.3, 93, 0.5, 0.12); add(u0, 74, 0.8, 0.07); add(u0, 78, 0.8, 0.07); add(u0, 50, 0.8, 0.30, 'triangle');
    add(u0 + 0.9, 83, 0.14, 0.11); add(u0 + 1.05, 86, 0.14, 0.11); add(u0 + 1.2, 91, 0.42, 0.12); add(u0 + 0.9, 43, 0.72, 0.30, 'triangle'); add(u0 + 0.9, 79, 0.72, 0.06);
    add(u0 + 1.65, 85, 0.14, 0.11); add(u0 + 1.8, 88, 0.14, 0.11); add(u0 + 1.95, 93, 0.42, 0.12); add(u0 + 1.65, 45, 0.72, 0.30, 'triangle'); add(u0 + 1.65, 81, 0.72, 0.06);
    [86, 90, 93].forEach(function (m, n) { add(u0 + 2.4 + n * 0.1, m, 0.1, 0.12); });
    add(u0 + 2.7, 98, 1.3, 0.13); add(u0 + 2.4, 78, 1.6, 0.07); add(u0 + 2.4, 81, 1.6, 0.07); add(u0 + 2.4, 50, 1.6, 0.32, 'triangle'); add(u0 + 2.4, 38, 1.6, 0.20, 'triangle');
    return out;
  })();

  // ---- vector export: one path per colour, pixels merged into runs
  function toSVG(fb, w, y0, y1) {
    var groups = {}, x, y;
    for (y = y0; y < y1; y++) {
      x = 0;
      while (x < w) {
        var i = (y * w + x) * 4, key = fb[i] + ',' + fb[i + 1] + ',' + fb[i + 2], run = 1;
        while (x + run < w) { var j = (y * w + x + run) * 4; if (fb[j] + ',' + fb[j + 1] + ',' + fb[j + 2] !== key) break; run++; }
        (groups[key] = groups[key] || []).push('M' + x + ' ' + (y - y0) + 'h' + run + 'v1h-' + run + 'z');
        x += run;
      }
    }
    var hex = function (k) { return '#' + k.split(',').map(function (n) { return ('0' + (+n).toString(16)).slice(-2); }).join(''); };
    var out = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' + w + ' ' + (y1 - y0) + '" shape-rendering="crispEdges" role="img" aria-label="Open Ontologies pixel logo">';
    out += '<title>Open Ontologies</title>';
    Object.keys(groups).forEach(function (k) { out += '<path fill="' + hex(k) + '" d="' + groups[k].join('') + '"/>'; });
    return out + '</svg>';
  }

  return { W: W, H: H, FPS: FPS, DUR: DUR, SFX: SFX, render: render, toSVG: toSVG };
});
