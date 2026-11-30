(function () {
  var climb = document.getElementById('climber-scene');
  var garden = document.getElementById('gardener-scene');
  var next = Number(localStorage.getItem('leko-blocked-scene'));
  if (!Number.isFinite(next)) { next = Math.random() < 0.5 ? 0 : 1; }
  var index = next;
  localStorage.setItem('leko-blocked-scene', String(1 - index));
  if (index === 0) { climb.hidden = false; } else { garden.hidden = false; }

  function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function ease(t) { return -(Math.cos(Math.PI * t) - 1) / 2; }
  function solve(x1, y1, x2, y2, l1, l2, bend) {
    var dx = x2 - x1, dy = y2 - y1;
    var raw = Math.hypot(dx, dy) || 0.001;
    var d = clamp(raw, Math.abs(l1 - l2) + 0.05, (l1 + l2) * 0.995);
    var a = (l1 * l1 - l2 * l2 + d * d) / (2 * d);
    var h = Math.sqrt(Math.max(0, l1 * l1 - a * a));
    var ux = dx / raw, uy = dy / raw;
    var mx = x1 + a * ux, my = y1 + a * uy;
    return { jx: mx - bend * h * uy, jy: my + bend * h * ux, ex: x1 + ux * d, ey: y1 + uy * d };
  }
  function limb(x1, y1, jx, jy, ex, ey, tip) {
    var q1x = lerp(x1, jx, 0.82), q1y = lerp(y1, jy, 0.82);
    var q2x = lerp(ex, jx, 0.82), q2y = lerp(ey, jy, 0.82);
    var d = 'M ' + x1.toFixed(1) + ' ' + y1.toFixed(1) + ' L ' + q1x.toFixed(1) + ' ' + q1y.toFixed(1) +
      ' Q ' + jx.toFixed(1) + ' ' + jy.toFixed(1) + ' ' + q2x.toFixed(1) + ' ' + q2y.toFixed(1) +
      ' L ' + ex.toFixed(1) + ' ' + ey.toFixed(1);
    if (tip) { d += ' L ' + tip.x.toFixed(1) + ' ' + tip.y.toFixed(1); }
    return d;
  }

  var cliffMass = document.getElementById('cliff-mass');
  var cliffEdge = document.getElementById('cliff-edge');
  var ridgeOuter = document.getElementById('cliff-ridge-outer');
  var ridgeInner = document.getElementById('cliff-ridge-inner');
  var legFar = document.getElementById('leg-far');
  var legNear = document.getElementById('leg-near');
  var armFar = document.getElementById('arm-far');
  var armNear = document.getElementById('arm-near');
  var torso = document.getElementById('torso');
  var neck = document.getElementById('neck');
  var head = document.getElementById('head');
  var STEP = 9.5, THIGH = 16.5, SHIN = 16, UPPER = 14, FORE = 13.5, MOVE_MS = 1950;

  function cliffX(y) {
    return 15.5 + 2.4 * Math.sin(y * 0.048) + 1.3 * Math.cos(y * 0.115 + 0.7) + 0.7 * Math.sin(y * 0.21);
  }
  function drawCliff(cameraY) {
    var edge = [], outer = [], inner = [], sy, wy, ex;
    for (sy = -126; sy <= 126; sy += 6) {
      wy = sy + cameraY;
      ex = cliffX(wy);
      edge.push(ex.toFixed(1) + ' ' + sy.toFixed(1));
      outer.push((ex + 16 + 3.2 * Math.sin(wy * 0.062 + 1.1)).toFixed(1) + ' ' + sy.toFixed(1));
      inner.push((ex + 36 + 4 * Math.cos(wy * 0.051 + 2.3)).toFixed(1) + ' ' + sy.toFixed(1));
    }
    var d = 'M ' + edge.join(' L ');
    cliffEdge.setAttribute('d', d);
    cliffMass.setAttribute('d', d + ' L 118 126 L 118 -126 Z');
    ridgeOuter.setAttribute('d', 'M ' + outer.join(' L '));
    ridgeInner.setAttribute('d', 'M ' + inner.join(' L '));
  }
  var climbStart = performance.now();
  function renderClimb(now) {
    var total = (now - climbStart) / MOVE_MS;
    var move = Math.floor(total), phase = total - move;
    var left = move % 2 === 0;
    var stepU = ease(clamp((phase - 0.04) / 0.34, 0, 1));
    var rise = ease(clamp((phase - 0.28) / 0.66, 0, 1));
    var reachU = ease(clamp((phase - 0.49) / 0.47, 0, 1));
    var stepArc = Math.sin(Math.PI * stepU);
    var effort = Math.sin(Math.PI * rise);
    var reachArc = Math.sin(Math.PI * reachU);
    var cameraY = -total * STEP - 62;
    var bodyY = -(move + rise) * STEP;
    drawCliff(cameraY);
    var hipX = cliffX(bodyY) - 20 - 1.6 * stepArc + 1.2 * effort;
    var hipY = 5.5 + bodyY - cameraY + 1.1 * stepArc;
    var shoulderX = hipX + 2.2 + effort + 1.2 * reachArc;
    var shoulderY = hipY - 26.5 - reachArc;
    torso.setAttribute('d', 'M ' + hipX.toFixed(1) + ' ' + hipY.toFixed(1) + ' Q ' +
      lerp(hipX, shoulderX, 0.52).toFixed(1) + ' ' + lerp(hipY, shoulderY, 0.52).toFixed(1) + ' ' +
      shoulderX.toFixed(1) + ' ' + shoulderY.toFixed(1));
    var hx = shoulderX + 2.4 + reachArc, hy = shoulderY - 7 - 0.8 * reachArc;
    neck.setAttribute('d', 'M ' + shoulderX.toFixed(1) + ' ' + shoulderY.toFixed(1) + ' L ' +
      hx.toFixed(1) + ' ' + (hy + 2.2).toFixed(1));
    head.setAttribute('cx', hx.toFixed(1));
    head.setAttribute('cy', hy.toFixed(1));
    var anchorHandY = -move * STEP - 28;
    var reachHandY = lerp(anchorHandY + STEP, anchorHandY - STEP, reachU);
    var anchorFootY = -move * STEP + 19;
    var stepFootY = lerp(anchorFootY + STEP, anchorFootY - STEP, stepU);
    var ahx = cliffX(anchorHandY) - 0.8, ahy = anchorHandY - cameraY;
    var rhx = cliffX(reachHandY) - 0.8 - 5.8 * reachArc, rhy = reachHandY - cameraY;
    var afx = cliffX(anchorFootY) - 4.2, afy = anchorFootY - cameraY;
    var sfx = cliffX(stepFootY) - 4.2 - 4.4 * stepArc, sfy = stepFootY - cameraY;
    var aa = solve(shoulderX, shoulderY, ahx, ahy, UPPER, FORE, 1);
    var ra = solve(shoulderX, shoulderY, rhx, rhy, UPPER, FORE, 1);
    var al = solve(hipX, hipY, afx, afy, THIGH, SHIN, -1);
    var sl = solve(hipX, hipY, sfx, sfy, THIGH, SHIN, -1);
    var ap = limb(shoulderX, shoulderY, aa.jx, aa.jy, aa.ex, aa.ey);
    var rp = limb(shoulderX, shoulderY, ra.jx, ra.jy, ra.ex, ra.ey);
    var alp = limb(hipX, hipY, al.jx, al.jy, al.ex, al.ey, { x: al.ex + 3.6, y: al.ey + 0.6 });
    var slp = limb(hipX, hipY, sl.jx, sl.jy, sl.ex, sl.ey, { x: sl.ex + 3.6, y: sl.ey + 0.6 + 1.4 * stepArc });
    if (left) {
      armNear.setAttribute('d', rp); armFar.setAttribute('d', ap);
      legNear.setAttribute('d', alp); legFar.setAttribute('d', slp);
    } else {
      armNear.setAttribute('d', ap); armFar.setAttribute('d', rp);
      legNear.setAttribute('d', slp); legFar.setAttribute('d', alp);
    }
  }

  var ns = 'http://www.w3.org/2000/svg';
  function svg(tag, attrs) {
    var el = document.createElementNS(ns, tag);
    Object.keys(attrs).forEach(function (key) { el.setAttribute(key, String(attrs[key])); });
    return el;
  }
  var valley = document.getElementById('flower-valley');
  [
    'M 40 85 Q 54 79 68 84 T 98 81 T 130 84 T 164 82',
    'M 56 84 C 66 76 76 88 88 82 C 100 76 112 87 126 81 C 138 76 150 86 168 83',
    'M 72 82 Q 76 76 72 74 Q 69 73 70 76',
    'M 116 82 Q 121 75 117 72 Q 114 71 115 75',
    'M 146 83 Q 152 77 149 74 Q 146 73 147 76'
  ].forEach(function (d, i) {
    valley.appendChild(svg('path', { d: d, fill: 'none', stroke: 'var(--ink-secondary)',
      'stroke-width': i < 2 ? '1.25' : '1.0', opacity: i < 2 ? '0.46' : '0.40' }));
  });
  [
    [78, 66, 0.42, 0.30, 'weed-tuft', -6], [114, 62, 0.46, 0.32, 'briar-vine', 5],
    [144, 65, 0.44, 0.30, 'vine-climb', -4], [48, 84, 0.62, 0.44, 'weed-tuft', -8],
    [66, 83, 0.72, 0.48, 'vine-climb', 6], [86, 83, 0.68, 0.46, 'briar-vine', -5],
    [104, 82, 0.78, 0.52, 'vine-climb', -7], [120, 83, 0.70, 0.48, 'weed-tuft', 7],
    [134, 83, 0.84, 0.54, 'briar-vine', 4], [150, 84, 0.88, 0.52, 'vine-climb', -5]
  ].forEach(function (w) {
    var g = svg('g', { transform: 'translate(' + w[0] + ' ' + w[1] + ') rotate(' + w[5] + ') scale(' + w[2] + ')',
      opacity: w[3].toFixed(2), color: 'var(--ink-secondary)' });
    g.appendChild(svg('use', { href: '#' + w[4] }));
    valley.appendChild(g);
  });

  var walker = document.getElementById('garden-walker');
  var sprout = document.getElementById('garden-sprout');
  var gTorso = document.getElementById('garden-torso');
  var gNeck = document.getElementById('garden-neck');
  var gHead = document.getElementById('garden-head');
  var gLegBack = document.getElementById('garden-leg-back');
  var gLegFront = document.getElementById('garden-leg-front');
  var gArmBack = document.getElementById('garden-arm-back');
  var gArmFront = document.getElementById('garden-arm-front');
  var canHandle = document.getElementById('can-handle');
  var canSpout = document.getElementById('can-spout');
  var canBody = document.getElementById('can-body');
  var canRose = document.getElementById('can-rose');
  var drops = Array.prototype.slice.call(document.getElementById('garden-drops').children);
  var HIP = 56, GROUND = 85, GTHIGH = 14.8, GSHIN = 14.8, GUPPER = 12.2, GFORE = 12;
  var gardenStart = performance.now();

  function wateringCan(hx, hy, facing, tilt) {
    var rad = tilt * Math.PI / 180, dir = facing >= 0 ? 1 : -1;
    var c = Math.cos(rad), s = Math.sin(rad);
    function rot(x, y) { return [hx + x * c - y * s * dir, hy + x * s * dir + y * c]; }
    var ax = facing >= 0 ? -5 : -6, bx = facing >= 0 ? -8 : -7, by = facing >= 0 ? -2 : -1;
    var cx = facing * -1, dx = facing >= 0 ? 7 : 8, dy = facing >= 0 ? -1 : -2;
    var ex = facing >= 0 ? 6 : 5;
    var h1 = rot(ax, 8), h2 = rot(bx, by), h3 = rot(cx, -1), h4 = rot(dx, dy), h5 = rot(ex, 8);
    canHandle.setAttribute('d', 'M ' + h1[0].toFixed(1) + ' ' + h1[1].toFixed(1) + ' Q ' +
      h2[0].toFixed(1) + ' ' + h2[1].toFixed(1) + ' ' + h3[0].toFixed(1) + ' ' + h3[1].toFixed(1) + ' Q ' +
      h4[0].toFixed(1) + ' ' + h4[1].toFixed(1) + ' ' + h5[0].toFixed(1) + ' ' + h5[1].toFixed(1));
    var tl = rot(facing >= 0 ? -7 : -10, 7), tm = rot(facing, 5);
    var tr = rot(facing >= 0 ? 10 : 7, 7), br = rot(facing >= 0 ? 11 : 7, 22);
    var bm = rot(facing * 3, 25), bl = rot(facing >= 0 ? -7 : -11, 22);
    canBody.setAttribute('d', 'M ' + tl[0].toFixed(1) + ' ' + tl[1].toFixed(1) + ' Q ' +
      tm[0].toFixed(1) + ' ' + tm[1].toFixed(1) + ' ' + tr[0].toFixed(1) + ' ' + tr[1].toFixed(1) + ' L ' +
      br[0].toFixed(1) + ' ' + br[1].toFixed(1) + ' Q ' + bm[0].toFixed(1) + ' ' + bm[1].toFixed(1) + ' ' +
      bl[0].toFixed(1) + ' ' + bl[1].toFixed(1) + ' Z');
    var p1 = rot(facing * 9, 12), p2 = rot(facing * 22, 3);
    var p3 = rot(facing * 24, 5), p4 = rot(facing * 11, 20);
    canSpout.setAttribute('d', 'M ' + p1[0].toFixed(1) + ' ' + p1[1].toFixed(1) + ' L ' +
      p2[0].toFixed(1) + ' ' + p2[1].toFixed(1) + ' L ' + p3[0].toFixed(1) + ' ' + p3[1].toFixed(1) + ' L ' +
      p4[0].toFixed(1) + ' ' + p4[1].toFixed(1) + ' Z');
    var r1 = rot(facing * 21, 2), r2 = rot(facing * 25, 6);
    canRose.setAttribute('d', 'M ' + r1[0].toFixed(1) + ' ' + r1[1].toFixed(1) + ' L ' +
      r2[0].toFixed(1) + ' ' + r2[1].toFixed(1));
    var tip = rot(facing * 23.5, 4.2), back = rot(facing * -6.5, 17.5);
    return { tip: tip, back: back };
  }

  function renderGarden(now) {
    var elapsed = (now - gardenStart) / 1000;
    var facing = -1, breath = Math.sin(elapsed), posture = 0.94 + 0.03 * breath;
    var tilt = 35.5 + 1.8 * breath;
    walker.setAttribute('transform', 'translate(-28 0)');
    var hipX = 0, hipY = HIP + 0.4 + 0.2 * breath;
    var lean = 1.2 + 3.6 * posture;
    var sx = hipX + facing * lean, sy = hipY - 26.5 + 0.85 * posture;
    gTorso.setAttribute('d', 'M ' + hipX.toFixed(1) + ' ' + hipY.toFixed(1) + ' Q ' +
      lerp(hipX, sx, 0.5).toFixed(1) + ' ' + lerp(hipY, sy, 0.5).toFixed(1) + ' ' +
      sx.toFixed(1) + ' ' + sy.toFixed(1));
    var hx = sx + facing * (0.8 + 1.5 * posture), hy = sy - 7.2 + 0.75 * posture;
    gNeck.setAttribute('d', 'M ' + sx.toFixed(1) + ' ' + sy.toFixed(1) + ' L ' +
      hx.toFixed(1) + ' ' + (hy + 2.4).toFixed(1));
    gHead.setAttribute('cx', hx.toFixed(1));
    gHead.setAttribute('cy', hy.toFixed(1));
    [{ x: 4.2, y: GROUND }, { x: -4.2, y: GROUND }].forEach(function (foot, i) {
      var k = solve(hipX, hipY, foot.x, foot.y, GTHIGH, GSHIN, -facing);
      var el = i === 0 ? gLegBack : gLegFront;
      el.setAttribute('d', limb(hipX, hipY, k.jx, k.jy, k.ex, k.ey,
        { x: k.ex + 3.8 * facing, y: k.ey }));
    });
    var canX = sx + facing * (5.2 + 8.1 * posture), canY = sy + 17.8 - 5.6 * posture;
    var grip = wateringCan(canX, canY, facing, tilt);
    var front = solve(sx, sy + 1, canX, canY, GUPPER, GFORE, facing);
    gArmFront.setAttribute('d', limb(sx, sy + 1, front.jx, front.jy, front.ex, front.ey));
    var back = solve(sx, sy + 1, grip.back[0], grip.back[1], GUPPER, GFORE, facing);
    gArmBack.setAttribute('d', limb(sx, sy + 1, back.jx, back.jy, back.ex, back.ey));
    drops.forEach(function (drop, i) {
      var age = (elapsed + i * 0.14) % 0.56;
      var x = grip.tip[0] + facing * 24 * age, y = grip.tip[1] + 9 * age + 110 * age * age;
      drop.setAttribute('opacity', (0.85 * clamp(age / 0.06, 0, 1) * clamp((84 - y) / 4, 0, 1)).toFixed(2));
      drop.setAttribute('cx', x.toFixed(1));
      drop.setAttribute('cy', y.toFixed(1));
    });
    sprout.setAttribute('transform', 'translate(-76 86) rotate(' + (Math.sin(elapsed * 2.2)).toFixed(2) + ')');
  }

  function render(now) {
    if (document.hidden) { return; }
    if (index === 0) { renderClimb(now); } else { renderGarden(now); }
  }
  if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    render(performance.now());
  } else {
    function frame(now) { render(now); requestAnimationFrame(frame); }
    requestAnimationFrame(frame);
  }
})();
