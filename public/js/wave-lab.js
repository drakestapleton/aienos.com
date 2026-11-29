(function () {
  'use strict';

  const ALPHA_FINE = 1.0 / 137.035999177;
  const D_SLIT_M = 0.25e-3;
  const L_SCREEN_M = 1.0;
  const GL_P = 18446744069414584321n;
  const TWO_64 = 18446744073709551616n;
  const ALPHA_HR_EXACT = Math.sqrt((ALPHA_FINE * 500e-9 / 2.0) * Math.sqrt(1.0 + (D_SLIT_M * D_SLIT_M) / 4.0)) * 1e6;

  const state = {
    activeTab: 'alpha',
    paused: false,
    autoOrbit: true,
    t: 0,
    // Shared 3D camera per tab (yaw, pitch, zoom)
    cam: {
      alpha:  { yaw: -0.58, pitch: 0.44, zoom: 1.0 },
      hyp:    { yaw: 0.42,  pitch: 0.35, zoom: 1.0 },
      fermat: { yaw: -0.62, pitch: 0.46, zoom: 1.0 },
      helix:  { yaw: 0.35,  pitch: 0.28, zoom: 1.0 },
      eraser: { yaw: -0.55, pitch: 0.48, zoom: 1.0 },
      brick:  { yaw: 0.68,  pitch: 0.42, zoom: 1.0 }
    },
    // Tab 1: 4D Alpha Dispersion
    lambdaNm: 500,
    hRUm: ALPHA_HR_EXACT,
    hLUm: 0.0,
    hypRUm: 120.0,
    comparePlate: true,
    photonStreamOn: false,
    photonHits: [],
    photonTotal: 0,
    // Tab 2: Helical Winding & Fermat
    nR: 12,
    nL: 2,
    radiusAUm: 8.0,
    combM: 16,
    // Tab 3: Semantic Quantum Eraser
    fixtureIdx: 0,
    useCustomAce: false,
    customA: 3n,
    customC: 5n,
    customE: 7n,
    useRepairedSlitR: false,
    couplingDeg: 90,
    // Tab 4: Euler Brick Cavity
    brickA: 44,
    brickB: 117,
    brickC: 240,
    brickM: 48
  };

  const FIXTURES = [
    { label: '(3, 5, 7)', a: 3n, c: 5n, e: 7n },
    { label: '(2^32, 0, 0)', a: 4294967296n, c: 0n, e: 0n },
    { label: '(p - 1, 0, 0)', a: GL_P - 1n, c: 0n, e: 0n },
    { label: '(1, 0, p - 1)', a: 1n, c: 0n, e: GL_P - 1n },
    { label: '(0, p - 1, 9)', a: 0n, c: GL_P - 1n, e: 9n }
  ];

  function el(id) { return document.getElementById(id); }

  function wavelengthToRgbArr(nm) {
    let r = 0, g = 0, b = 0;
    if (nm >= 380 && nm < 440) { r = -(nm - 440) / 60; b = 1; }
    else if (nm >= 440 && nm < 490) { g = (nm - 440) / 50; b = 1; }
    else if (nm >= 490 && nm < 510) { g = 1; b = -(nm - 510) / 20; }
    else if (nm >= 510 && nm < 580) { r = (nm - 510) / 70; g = 1; }
    else if (nm >= 580 && nm < 645) { r = 1; g = -(nm - 645) / 65; }
    else if (nm >= 645 && nm <= 780) { r = 1; }
    else if (nm > 780) { r = 0.92; g = 0.24; b = 0.42; }
    return [
      Math.round(255 * Math.max(0.18, r)),
      Math.round(255 * Math.max(0.18, g)),
      Math.round(255 * Math.max(0.22, b))
    ];
  }

  function rgbStr(arr, a) {
    return 'rgba(' + arr[0] + ',' + arr[1] + ',' + arr[2] + ',' + a + ')';
  }

  function sizeCanvas(cv) {
    if (!cv || !cv.parentElement) return null;
    const rect = cv.parentElement.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(260, Math.floor(rect.width));
    const h = Math.max(160, Math.floor(rect.height));
    if (cv.width !== Math.floor(w * dpr) || cv.height !== Math.floor(h * dpr)) {
      cv.width = Math.floor(w * dpr);
      cv.height = Math.floor(h * dpr);
    }
    const ctx = cv.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return { ctx: ctx, w: w, h: h };
  }

  // 3D Perspective Camera Projection (yaw around Y, pitch around X)
  function project3D(x, y, z, cam, w, h, fovScale) {
    const cy = Math.cos(cam.yaw), sy = Math.sin(cam.yaw);
    const cp = Math.cos(cam.pitch), sp = Math.sin(cam.pitch);
    const rx = x * cy - z * sy;
    const rz0 = x * sy + z * cy;
    const ry = y * cp - rz0 * sp;
    const rz = y * sp + rz0 * cp;
    const dist = 4.6 / Math.max(0.45, Math.min(2.4, cam.zoom));
    const depth = dist + rz;
    const f = (Math.min(w, h) * (fovScale || 1.25)) / Math.max(0.5, depth);
    return { sx: w * 0.5 + rx * f, sy: h * 0.54 - ry * f, depth: depth, scale: f };
  }

  function attachOrbit(cv, camKey) {
    if (!cv) return;
    let dragging = false, lx = 0, ly = 0;
    cv.style.cursor = 'grab';
    cv.addEventListener('pointerdown', function (e) {
      dragging = true;
      lx = e.clientX;
      ly = e.clientY;
      cv.style.cursor = 'grabbing';
      if (cv.setPointerCapture) cv.setPointerCapture(e.pointerId);
    });
    cv.addEventListener('pointermove', function (e) {
      if (!dragging) return;
      const dx = e.clientX - lx;
      const dy = e.clientY - ly;
      lx = e.clientX;
      ly = e.clientY;
      state.cam[camKey].yaw += dx * 0.0085;
      state.cam[camKey].pitch = Math.max(-1.25, Math.min(1.25, state.cam[camKey].pitch + dy * 0.0085));
    });
    function endDrag() {
      dragging = false;
      cv.style.cursor = 'grab';
    }
    cv.addEventListener('pointerup', endDrag);
    cv.addEventListener('pointercancel', endDrag);
    cv.addEventListener('wheel', function (e) {
      e.preventDefault();
      const factor = e.deltaY > 0 ? 0.92 : 1.08;
      state.cam[camKey].zoom = Math.max(0.55, Math.min(2.2, state.cam[camKey].zoom * factor));
    }, { passive: false });
  }

  function drawStarfieldBg(ctx, w, h) {
    const grad = ctx.createRadialGradient(w * 0.5, h * 0.45, 20, w * 0.5, h * 0.5, Math.max(w, h) * 0.72);
    grad.addColorStop(0, '#0a1224');
    grad.addColorStop(0.65, '#050811');
    grad.addColorStop(1, '#020409');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);
  }

  function deltaEll4D(X, hLM, hRM) {
    const xL = -D_SLIT_M / 2.0;
    const xR = D_SLIT_M / 2.0;
    const ellL = Math.sqrt(L_SCREEN_M * L_SCREEN_M + (X - xL) * (X - xL) + 4.0 * hLM * hLM);
    const ellR = Math.sqrt(L_SCREEN_M * L_SCREEN_M + (X - xR) * (X - xR) + 4.0 * hRM * hRM);
    return ellL - ellR;
  }

  function resetPhotons() {
    state.photonHits = [];
    state.photonTotal = 0;
    const lbl = el('photon-count-lbl');
    if (lbl) lbl.textContent = '0 hits sampled';
  }

  function samplePhotons() {
    if (!state.photonStreamOn || state.activeTab !== 'alpha') return;
    const lamM = state.lambdaNm * 1e-9;
    const hLM = state.hLUm * 1e-6;
    const hRM = state.hRUm * 1e-6;
    const spanM = 4.5e-3;
    for (let k = 0; k < 22; k++) {
      const u = Math.random();
      const xTry = (u * 2.0 - 1.0) * spanM;
      const dEll = deltaEll4D(xTry, hLM, hRM);
      const prob = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEll));
      if (Math.random() <= prob) {
        state.photonTotal += 1;
        state.photonHits.push({
          xNorm: xTry / spanM,
          yNorm: (Math.random() - 0.5) * 0.85,
          life: 1.0
        });
        if (state.photonHits.length > 420) state.photonHits.shift();
      }
    }
    const lbl = el('photon-count-lbl');
    if (lbl) lbl.textContent = state.photonTotal.toLocaleString() + ' hits sampled';
  }

  // =========================================================================
  // TAB 1: 3D VOLUMETRIC INTERFEROMETER BENCH + 4D STEREOGRAPHIC HYPERSPHERE
  // =========================================================================
  function updateAlphaReadouts() {
    const lamM = state.lambdaNm * 1e-9;
    const hLM = state.hLUm * 1e-6;
    const hRM = state.hRUm * 1e-6;
    const s0M = (lamM * Math.sqrt(L_SCREEN_M * L_SCREEN_M + (D_SLIT_M * D_SLIT_M) / 4.0)) / D_SLIT_M;
    const x0M = (2.0 * (hRM * hRM - hLM * hLM)) / D_SLIT_M;
    const ratio = x0M / s0M;
    const rw0Sq = state.hypRUm * state.hypRUm - state.hRUm * state.hRUm;
    const rw0Um = rw0Sq > 0 ? Math.sqrt(rw0Sq) : 0.0;

    el('val-lambda').textContent = state.lambdaNm + ' nm';
    el('alpha-wl-badge').textContent = state.lambdaNm > 760 ? 'lambda = ' + state.lambdaNm + ' nm (NIR)' : 'lambda = ' + state.lambdaNm + ' nm';
    el('val-hr').textContent = state.hRUm.toFixed(5) + ' um';
    el('val-hl').textContent = state.hLUm.toFixed(2) + ' um';
    el('val-hyp-r').textContent = state.hypRUm.toFixed(1) + ' um';

    el('kpi-x0').textContent = Math.abs(x0M) < 1e-4 ? (x0M * 1e6).toFixed(5) + ' um' : (x0M * 1e3).toFixed(5) + ' mm';
    el('kpi-s0').textContent = (s0M * 1e3).toFixed(5) + ' mm';
    el('kpi-ratio').textContent = ratio.toFixed(8);
    el('kpi-alpha-mult').textContent = (ratio / ALPHA_FINE).toFixed(4) + ' x alpha';
    el('kpi-rw0').textContent = rw0Sq >= 0 ? rw0Um.toFixed(2) + ' um' : '0 um (|h_R| > R)';
    return { lamM: lamM, hLM: hLM, hRM: hRM, x0M: x0M, rw0Um: rw0Um, rw0Sq: rw0Sq };
  }

  function renderAlpha3D() {
    const m = updateAlphaReadouts();
    const dim = sizeCanvas(el('cv-alpha-screen'));
    if (!dim) return;
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    drawStarfieldBg(ctx, w, h);

    const cam = state.cam.alpha;
    const beamRgb = wavelengthToRgbArr(state.lambdaNm);
    const spanM = 4.5e-3;
    const phaseAnim = state.t * 4.2;

    // 1. Draw 3D optical bench floor grid (z from -1.45 slits to +1.45 screen, x from -1.6 to +1.6)
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.11)';
    ctx.lineWidth = 1;
    for (let gx = -8; gx <= 8; gx++) {
      const x = gx * 0.2;
      const p0 = project3D(x, -0.55, -1.45, cam, w, h, 1.18);
      const p1 = project3D(x, -0.55, 1.45, cam, w, h, 1.18);
      ctx.beginPath(); ctx.moveTo(p0.sx, p0.sy); ctx.lineTo(p1.sx, p1.sy); ctx.stroke();
    }
    for (let gz = -7; gz <= 7; gz++) {
      const z = gz * 0.2;
      const p0 = project3D(-1.6, -0.55, z, cam, w, h, 1.18);
      const p1 = project3D(1.6, -0.55, z, cam, w, h, 1.18);
      ctx.beginPath(); ctx.moveTo(p0.sx, p0.sy); ctx.lineTo(p1.sx, p1.sy); ctx.stroke();
    }

    // 2. Draw 3D volumetric wavefield mesh propagating from slits (z=-1.35) to screen (z=+1.35)
    const rows = 26, cols = 42;
    const hShiftVisR = Math.min(0.85, state.hRUm / 260.0 * 0.85);
    const hShiftVisL = Math.min(0.85, state.hLUm / 260.0 * 0.85);
    const waveFreq = 16.0 * (500.0 / state.lambdaNm);

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let r = 0; r < rows; r++) {
      const zr = -1.25 + (r / (rows - 1)) * 2.55;
      const tProp = (r + 1) / rows;
      ctx.beginPath();
      for (let c = 0; c <= cols; c++) {
        const xn = (c / cols) * 2.0 - 1.0;
        const x3 = xn * 1.55;
        const dL = Math.sqrt((x3 + 0.38) * (x3 + 0.38) + (zr + 1.38) * (zr + 1.38) + hShiftVisL * hShiftVisL * 1.6);
        const dR = Math.sqrt((x3 - 0.38) * (x3 - 0.38) + (zr + 1.38) * (zr + 1.38) + hShiftVisR * hShiftVisR * 1.6);
        const wv = 0.5 * (Math.cos(dL * waveFreq - phaseAnim) + Math.cos(dR * waveFreq - phaseAnim));
        const amp = (0.18 + 0.16 * tProp) * wv;
        const p = project3D(x3, -0.35 + amp, zr, cam, w, h, 1.18);
        if (c === 0) ctx.moveTo(p.sx, p.sy);
        else ctx.lineTo(p.sx, p.sy);
      }
      ctx.strokeStyle = rgbStr(beamRgb, 0.16 + 0.24 * tProp);
      ctx.lineWidth = 1.25;
      ctx.stroke();
    }
    ctx.restore();

    // 3. Draw 3D Double-Slit Aperture Barrier at z = -1.38 + 4D elevation pillars
    const bPts = [
      project3D(-1.55, -0.55, -1.38, cam, w, h, 1.18),
      project3D(1.55, -0.55, -1.38, cam, w, h, 1.18),
      project3D(1.55, 0.45, -1.38, cam, w, h, 1.18),
      project3D(-1.55, 0.45, -1.38, cam, w, h, 1.18)
    ];
    ctx.fillStyle = 'rgba(15, 23, 42, 0.55)';
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.4)';
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(bPts[0].sx, bPts[0].sy);
    for (let i = 1; i < 4; i++) ctx.lineTo(bPts[i].sx, bPts[i].sy);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    // Slit L & Slit R glowing apertures + 4D w-offset tether
    const sLBase = project3D(-0.38, -0.05, -1.38, cam, w, h, 1.18);
    const sL4D   = project3D(-0.38, -0.05 + hShiftVisL, -1.38, cam, w, h, 1.18);
    const sRBase = project3D(0.38, -0.05, -1.38, cam, w, h, 1.18);
    const sR4D   = project3D(0.38, -0.05 + hShiftVisR, -1.38, cam, w, h, 1.18);

    // 4D tethers
    ctx.strokeStyle = '#c084fc';
    ctx.lineWidth = 2.4;
    ctx.beginPath(); ctx.moveTo(sRBase.sx, sRBase.sy); ctx.lineTo(sR4D.sx, sR4D.sy); ctx.stroke();
    ctx.strokeStyle = '#34d399';
    ctx.beginPath(); ctx.moveTo(sLBase.sx, sLBase.sy); ctx.lineTo(sL4D.sx, sL4D.sy); ctx.stroke();

    // Glowing slit orbs
    [[sL4D, '#34d399', 'Slit L'], [sR4D, '#fbbf24', 'Slit R (w=h_R)']].forEach(function (item) {
      const pt = item[0], col = item[1], lbl = item[2];
      ctx.fillStyle = col;
      ctx.beginPath(); ctx.arc(pt.sx, pt.sy, 5.5, 0, Math.PI * 2); ctx.fill();
      ctx.font = '10px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText(lbl, pt.sx - 18, pt.sy - 10);
    });

    // 4. Draw 3D Detector Screen Wall at z = +1.35 with live 3D intensity ribbon
    const sPts = [
      project3D(-1.55, -0.55, 1.35, cam, w, h, 1.18),
      project3D(1.55, -0.55, 1.35, cam, w, h, 1.18),
      project3D(1.55, 0.78, 1.35, cam, w, h, 1.18),
      project3D(-1.55, 0.78, 1.35, cam, w, h, 1.18)
    ];
    ctx.fillStyle = 'rgba(6, 12, 24, 0.62)';
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.35)';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(sPts[0].sx, sPts[0].sy);
    for (let i = 1; i < 4; i++) ctx.lineTo(sPts[i].sx, sPts[i].sy);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    // Glowing vertical fringe bands painted onto the 3D screen
    const segs = 90;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < segs; i++) {
      const u0 = (i / segs) * 2.0 - 1.0;
      const u1 = ((i + 1) / segs) * 2.0 - 1.0;
      const xM = ((u0 + u1) * 0.5) * spanM;
      const dEll = deltaEll4D(xM, m.hLM, m.hRM);
      const inten = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / m.lamM) * dEll));
      const p0 = project3D(u0 * 1.52, -0.52, 1.35, cam, w, h, 1.18);
      const p1 = project3D(u1 * 1.52, -0.52, 1.35, cam, w, h, 1.18);
      const p2 = project3D(u1 * 1.52, -0.52 + inten * 1.12, 1.35, cam, w, h, 1.18);
      const p3 = project3D(u0 * 1.52, -0.52 + inten * 1.12, 1.35, cam, w, h, 1.18);
      ctx.fillStyle = rgbStr(beamRgb, 0.12 + 0.52 * inten);
      ctx.beginPath();
      ctx.moveTo(p0.sx, p0.sy); ctx.lineTo(p1.sx, p1.sy); ctx.lineTo(p2.sx, p2.sy); ctx.lineTo(p3.sx, p3.sy);
      ctx.closePath();
      ctx.fill();
    }

    // 3D Phase Plate comparison curve on the detector wall (amber dashed)
    const refS0_500 = (500e-9 * Math.sqrt(L_SCREEN_M * L_SCREEN_M + (D_SLIT_M * D_SLIT_M) / 4.0)) / D_SLIT_M;
    const fixedPhasePlate = 2.0 * Math.PI * (m.x0M / refS0_500);
    if (state.comparePlate) {
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 2.0;
      ctx.setLineDash([5, 4]);
      ctx.beginPath();
      for (let i = 0; i <= segs; i++) {
        const u = (i / segs) * 2.0 - 1.0;
        const xM = u * spanM;
        const dEll0 = deltaEll4D(xM, 0, 0);
        const yVal = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / m.lamM) * dEll0 - fixedPhasePlate));
        const p = project3D(u * 1.52, -0.52 + yVal * 1.12, 1.34, cam, w, h, 1.18);
        if (i === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
      }
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // True 4D peak crest line on screen
    ctx.strokeStyle = '#f8fafc';
    ctx.lineWidth = 2.0;
    ctx.beginPath();
    for (let i = 0; i <= segs; i++) {
      const u = (i / segs) * 2.0 - 1.0;
      const xM = u * spanM;
      const dEll = deltaEll4D(xM, m.hLM, m.hRM);
      const yVal = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / m.lamM) * dEll));
      const p = project3D(u * 1.52, -0.52 + yVal * 1.12, 1.34, cam, w, h, 1.18);
      if (i === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
    }
    ctx.stroke();

    // Pinned 4D X0 emerald laser marker on detector screen
    const x0Norm = Math.max(-1, Math.min(1, m.x0M / spanM));
    const mBot = project3D(x0Norm * 1.52, -0.55, 1.34, cam, w, h, 1.18);
    const mTop = project3D(x0Norm * 1.52, 0.82, 1.34, cam, w, h, 1.18);
    ctx.strokeStyle = '#34d399';
    ctx.lineWidth = 2.2;
    ctx.beginPath(); ctx.moveTo(mBot.sx, mBot.sy); ctx.lineTo(mTop.sx, mTop.sy); ctx.stroke();

    // Single-photon 3D sparks hitting the detector screen
    for (let i = 0; i < state.photonHits.length; i++) {
      const ph = state.photonHits[i];
      const p = project3D(ph.xNorm * 1.52, 0.08 + ph.yNorm * 0.55, 1.33, cam, w, h, 1.18);
      ctx.fillStyle = 'rgba(110, 231, 183, 0.85)';
      ctx.fillRect(p.sx - 1.5, p.sy - 1.5, 3, 3);
    }
    ctx.restore();

    // HUD hint
    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText('3D Optical Bench (Drag to orbit, scroll to zoom) | Emerald pin = Achromatic 4D X0', 12, h - 10);

    // 5. Render True Rotating 4D Hypersphere (S^3) Stereographic Projection + w=0 3D Slice
    renderHypersphere4D(m.rw0Um);
  }

  function renderHypersphere4D(rw0Um) {
    const dim = sizeCanvas(el('cv-hypersphere'));
    if (!dim) return;
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    drawStarfieldBg(ctx, w, h);

    const cam = state.cam.hyp;
    const ang4D = state.t * 0.7;
    const c4 = Math.cos(ang4D), s4 = Math.sin(ang4D);
    const rNorm = Math.max(0.25, state.hypRUm / 220.0);
    const wShift = (state.hRUm / 220.0) * 0.9;

    // Project 4D S^3 Clifford torus / hypersphere rings into 3D via stereographic projection
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    const rings = 10, segs = 36;
    for (let i = 0; i < rings; i++) {
      const eta = (i / rings) * Math.PI * 0.5;
      const ca = Math.cos(eta), sa = Math.sin(eta);
      ctx.beginPath();
      for (let j = 0; j <= segs; j++) {
        const phi = (j / segs) * Math.PI * 2;
        let x4 = rNorm * ca * Math.cos(phi);
        let y4 = rNorm * ca * Math.sin(phi);
        let z4 = rNorm * sa * Math.cos(phi * 2 + ang4D);
        let w4 = rNorm * sa * Math.sin(phi * 2 + ang4D) + wShift * 0.35;
        // 4D XW rotation
        const nx4 = x4 * c4 - w4 * s4;
        const nw4 = x4 * s4 + w4 * c4;
        const denom = Math.max(0.6, 2.2 - nw4);
        const p = project3D((nx4 / denom) * 1.9, (y4 / denom) * 1.9, (z4 / denom) * 1.9, cam, w, h, 1.35);
        if (j === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
      }
      ctx.strokeStyle = 'rgba(168, 85, 247, 0.32)';
      ctx.lineWidth = 1.2;
      ctx.stroke();
    }

    // Glowing golden 3D cross-section sphere at w = 0 (radius = sqrt(R^2 - h_R^2))
    if (rw0Um > 0) {
      const sliceR = (rw0Um / 220.0) * 1.05;
      for (let lat = -3; lat <= 3; lat++) {
        const theta = (lat / 4) * Math.PI * 0.5;
        const rr = sliceR * Math.cos(theta);
        const yy = sliceR * Math.sin(theta);
        ctx.beginPath();
        for (let s = 0; s <= 32; s++) {
          const a = (s / 32) * Math.PI * 2;
          const p = project3D(rr * Math.cos(a), yy, rr * Math.sin(a), cam, w, h, 1.35);
          if (s === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
        }
        ctx.strokeStyle = 'rgba(251, 191, 36, 0.72)';
        ctx.lineWidth = 1.4;
        ctx.stroke();
      }
      for (let lon = 0; lon < 6; lon++) {
        const a = (lon / 6) * Math.PI;
        ctx.beginPath();
        for (let s = 0; s <= 32; s++) {
          const th = (s / 32) * Math.PI * 2;
          const p = project3D(sliceR * Math.cos(th) * Math.cos(a), sliceR * Math.sin(th), sliceR * Math.cos(th) * Math.sin(a), cam, w, h, 1.35);
          if (s === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
        }
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.55)';
        ctx.lineWidth = 1.2;
        ctx.stroke();
      }
    }
    ctx.restore();

    ctx.fillStyle = rw0Um > 0 ? '#fcd34d' : '#fda4af';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText(rw0Um > 0 ? '4D S^3 Rotating in XW-Plane | Gold 3D Slice r(w=0) = ' + rw0Um.toFixed(1) + ' um' : '4D Ball Outside w=0 Hyperplane (|h_R| > R)', 12, h - 10);
  }

  // =========================================================================
  // TAB 2: 3D DIRICHLET NEEDLE LANDSCAPE + 3D CHIRAL HELICAL TUNNEL
  // =========================================================================
  function renderFermat3D() {
    const nR = state.nR, nL = state.nL;
    const aM = state.radiusAUm * 1e-6;
    const M = state.combM;
    const lam0 = 500e-9;

    const twoPiA = 2.0 * Math.PI * aM;
    const KM = (twoPiA * twoPiA) / (2.0 * D_SLIT_M);
    const diffSq = nR * nR - nL * nL;
    const x0M = KM * diffSq;

    el('val-nr').textContent = String(nR);
    el('val-nl').textContent = String(nL);
    el('val-radius-a').textContent = state.radiusAUm.toFixed(1) + ' um';
    el('val-comb-m').textContent = M + ' harmonic' + (M > 1 ? 's' : '');
    el('lbl-chiral-note').textContent = 'Helicity: n_R = ' + (nR >= 0 ? '+' + nR : nR) + ' (3D chiral invariance)';

    const fA = Math.abs(nR) - Math.abs(nL);
    const fB = Math.abs(nR) + Math.abs(nL);
    el('kpi-w-diff').textContent = diffSq.toLocaleString();
    el('kpi-w-factors').textContent = '(' + Math.abs(nR) + '-' + Math.abs(nL) + ')(' + Math.abs(nR) + '+' + Math.abs(nL) + ') = ' + fA + ' x ' + fB;
    if ((Math.abs(nR) + Math.abs(nL)) % 2 === 0) {
      const u = (Math.abs(nR) + Math.abs(nL)) / 2;
      const v = (Math.abs(nR) - Math.abs(nL)) / 2;
      el('kpi-w-uv').textContent = u + ' x ' + v + ' = ' + (u * v).toLocaleString();
    } else {
      el('kpi-w-uv').textContent = 'N/4 = ' + (diffSq / 4).toFixed(2);
    }
    el('kpi-w-k').textContent = (KM * 1e6).toFixed(5) + ' um';
    el('kpi-w-x0').textContent = Math.abs(x0M) >= 1.0 ? x0M.toFixed(4) + ' m' : (x0M * 1e3).toFixed(5) + ' mm';

    // 1. 3D Dirichlet Comb Surface: X vs harmonic depth m=1..M vs I_m(X)
    const dim = sizeCanvas(el('cv-fermat-comb'));
    if (dim) {
      const ctx = dim.ctx, w = dim.w, h = dim.h;
      drawStarfieldBg(ctx, w, h);
      const cam = state.cam.fermat;
      const halfWin = 2.5e-3;
      const hLM = Math.PI * aM * Math.abs(nL);
      const hRM = Math.PI * aM * Math.abs(nR);

      const slices = Math.min(18, M);
      const cols = 72;
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      for (let s = 0; s < slices; s++) {
        const mCur = Math.max(1, Math.round(1 + (s / Math.max(1, slices - 1)) * (M - 1)));
        const z3 = -1.25 + (s / Math.max(1, slices - 1)) * 2.5;
        const frac = s / Math.max(1, slices - 1);
        ctx.beginPath();
        for (let c = 0; c <= cols; c++) {
          const u = (c / cols) * 2.0 - 1.0;
          const xM = x0M + u * halfWin;
          const dEll = deltaEll4D(xM, hLM, hRM);
          let sumCos = 0.0;
          const baseTheta = (2.0 * Math.PI / lam0) * dEll;
          for (let k = 1; k <= mCur; k++) sumCos += Math.cos(k * baseTheta);
          const inten = 0.5 * (1.0 + sumCos / mCur);
          const p = project3D(u * 1.65, -0.45 + inten * 1.15, z3, cam, w, h, 1.2);
          if (c === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
        }
        ctx.strokeStyle = 'rgba(251, ' + Math.round(140 + 70 * frac) + ', ' + Math.round(36 + 80 * frac) + ',' + (0.22 + 0.65 * frac) + ')';
        ctx.lineWidth = s === slices - 1 ? 2.4 : 1.25;
        ctx.stroke();
      }
      // Laser spine at X0 across all harmonics
      const sp0 = project3D(0, 0.72, -1.25, cam, w, h, 1.2);
      const sp1 = project3D(0, 0.72, 1.25, cam, w, h, 1.2);
      ctx.strokeStyle = '#34d399';
      ctx.lineWidth = 2.2;
      ctx.beginPath(); ctx.moveTo(sp0.sx, sp0.sy); ctx.lineTo(sp1.sx, sp1.sy); ctx.stroke();
      ctx.restore();

      ctx.fillStyle = '#fcd34d';
      ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText('3D Harmonic Ridge (m=1..' + M + ') sharpening onto X0 = ' + (x0M * 1e3).toFixed(4) + ' mm (Drag to orbit)', 12, h - 10);
    }

    // 2. 3D Chiral Helical Path Tunnel (Slit R amber + Slit L cyan)
    const hDim = sizeCanvas(el('cv-helix-path'));
    if (hDim) {
      const ctx = hDim.ctx, w = hDim.w, h = hDim.h;
      drawStarfieldBg(ctx, w, h);
      const cam = state.cam.helix;
      const visR = Math.min(22, Math.abs(nR));
      const visL = Math.min(22, Math.abs(nL));
      const signR = nR >= 0 ? 1 : -1;
      const signL = nL >= 0 ? 1 : -1;
      const rad = 0.22 + (state.radiusAUm / 20.0) * 0.42;
      const spin = state.t * 1.8;

      ctx.save();
      ctx.globalCompositeOperation = 'lighter';

      function drawHelix(turns, sgn, col, zOff) {
        const steps = 260;
        ctx.beginPath();
        for (let i = 0; i <= steps; i++) {
          const u = i / steps;
          const x3 = (u - 0.5) * 3.1;
          const env = Math.sin(Math.PI * u); // locks endpoints to y=w=0 at t=0,1
          const ang = 2.0 * Math.PI * turns * u * sgn + spin * sgn;
          const y3 = Math.sin(ang) * rad * env;
          const z3 = zOff + (Math.cos(ang) - 1.0) * rad * 0.7 * env;
          const p = project3D(x3, y3, z3, cam, w, h, 1.35);
          if (i === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
        }
        ctx.strokeStyle = col;
        ctx.lineWidth = 2.1;
        ctx.stroke();
      }

      drawHelix(visR, signR, 'rgba(251, 191, 36, 0.9)', 0.25);
      drawHelix(visL, signL, 'rgba(56, 189, 248, 0.85)', -0.25);

      // Endpoints locked to w=0
      [-1.55, 1.55].forEach(function (xEnd) {
        const p = project3D(xEnd, 0, 0, cam, w, h, 1.35);
        ctx.fillStyle = '#34d399';
        ctx.beginPath(); ctx.arc(p.sx, p.sy, 5, 0, Math.PI * 2); ctx.fill();
      });
      ctx.restore();

      ctx.fillStyle = '#94a3b8';
      ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText('3D Chiral Helices: Amber = n_R (' + nR + '), Cyan = n_L (' + nL + ') | Endpoints pinned to y=w=0', 12, h - 10);
    }
  }

  function runFermatFactorizer() {
    const raw = parseInt(el('inp-fermat-n').value, 10);
    const box = el('fermat-result-box');
    if (!Number.isFinite(raw) || raw < 3 || raw % 2 === 0) {
      box.textContent = 'Enter an odd positive integer N >= 3.';
      box.className = 'wl-result wl-result-bad';
      return;
    }
    const startA = Math.ceil(Math.sqrt(raw));
    let foundR = -1, foundL = -1;
    for (let candR = startA; candR <= raw; candR++) {
      const rem = candR * candR - raw;
      const candL = Math.round(Math.sqrt(rem));
      if (candL * candL === rem && candR - candL > 1) {
        foundR = candR; foundL = candL; break;
      }
      if (candR - startA > 200000) break;
    }
    if (foundR === -1) {
      foundR = (raw + 1) / 2; foundL = (raw - 1) / 2;
      box.textContent = raw + ' is prime -> trivial lock only: ' + foundR + '^2 - ' + foundL + '^2 = 1 x ' + raw;
      box.className = 'wl-result wl-result-info';
    } else {
      const p1 = foundR - foundL, p2 = foundR + foundL;
      box.textContent = raw + ' = ' + foundR + '^2 - ' + foundL + '^2 = ' + p1 + ' x ' + p2 + ' (dEll(K*N) = 0 resonance!)';
      box.className = 'wl-result';
      if (foundR <= 800 && foundL <= 800) {
        state.nR = foundR; state.nL = foundL;
        el('inp-nr').value = String(foundR);
        el('inp-nl').value = String(foundL);
      }
    }
  }

  // =========================================================================
  // TAB 3: 3D SEMANTIC ERASER WAVEFIELD + 3D DUALITY BLOCH SPHERE
  // =========================================================================
  function evalCanonGfp(a, c, e) {
    const ar = ((a % GL_P) + GL_P) % GL_P;
    const cr = ((c % GL_P) + GL_P) % GL_P;
    const er = ((e % GL_P) + GL_P) % GL_P;
    return (ar * ar + 9n * cr + er) % GL_P;
  }

  function evalSeedWrap64(a, c, e) {
    const a2 = ((a * a) % TWO_64 + TWO_64) % TWO_64;
    const c9 = ((9n * c) % TWO_64 + TWO_64) % TWO_64;
    const er = ((e % TWO_64) + TWO_64) % TWO_64;
    return (a2 + c9 + er) % TWO_64;
  }

  function parseBigIntSafe(raw, fallback) {
    try {
      const s = String(raw || '').trim();
      return s ? BigInt(s) : fallback;
    } catch (_) { return fallback; }
  }

  function renderEraser3D() {
    const fx = state.useCustomAce
      ? { a: state.customA, c: state.customC, e: state.customE }
      : FIXTURES[state.fixtureIdx];
    const outL = evalCanonGfp(fx.a, fx.c, fx.e);
    const outR = state.useRepairedSlitR ? evalCanonGfp(fx.a, fx.c, fx.e) : evalSeedWrap64(fx.a, fx.c, fx.e);
    const disagree = outL !== outR;

    const thetaRad = disagree ? (state.couplingDeg * Math.PI) / 180.0 : 0.0;
    const D = Math.abs(Math.sin(thetaRad));
    const V = Math.abs(Math.cos(thetaRad));

    el('val-eraser-gain').textContent = state.couplingDeg + ' deg';
    el('kpi-slit-l').textContent = outL.toString();
    const srEl = el('kpi-slit-r');
    srEl.textContent = outR.toString();
    srEl.className = disagree ? 'wl-kpi-val wl-kpi-val-rose' : 'wl-kpi-val wl-kpi-val-green';

    const btnRep = el('btn-toggle-repair');
    if (state.useRepairedSlitR) {
      btnRep.textContent = 'Repaired Gate-2 GF_p (828 B)';
      btnRep.className = 'wl-btn wl-btn-green wl-btn-center';
      el('kpi-slit-r-sha').textContent = 'ImplID: 3d06989b4a... (828 B Canonical)';
    } else {
      btnRep.textContent = 'Withdrawn 15B Seed (Wrapping)';
      btnRep.className = 'wl-btn wl-btn-rose wl-btn-center';
      el('kpi-slit-r-sha').textContent = 'ImplID: f384dada69... (15 B Seed)';
    }

    const badge = el('kpi-duality-badge');
    badge.textContent = 'D = ' + D.toFixed(3) + ' | V = ' + V.toFixed(3) + ' (D^2+V^2 = ' + (D * D + V * V).toFixed(2) + ')';
    badge.className = V > 0.5 ? 'wl-pill wl-pill-ok' : 'wl-pill wl-pill-bad';

    for (let i = 0; i < FIXTURES.length; i++) {
      const b = el('fix-btn-' + i);
      b.className = (!state.useCustomAce && i === state.fixtureIdx) ? 'wl-btn wl-btn-active' : 'wl-btn';
    }

    const dim = sizeCanvas(el('cv-eraser'));
    if (!dim) return;
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    drawStarfieldBg(ctx, w, h);

    const cam = state.cam.eraser;
    const rows = 22, cols = 64;
    const colRgb = V > 0.5 ? [52, 211, 153] : [251, 113, 133];
    const waveShift = state.t * 3.0;

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let r = 0; r < rows; r++) {
      const zr = -1.25 + (r / (rows - 1)) * 2.5;
      const frac = r / (rows - 1);
      ctx.beginPath();
      for (let c = 0; c <= cols; c++) {
        const u = (c / cols) * 2.0 - 1.0;
        const env = Math.exp(-u * u * 1.9);
        const phi = u * 15.0 - waveShift * (1.0 - frac * 0.5);
        const inten = 0.5 * env * (1.0 + V * Math.cos(phi));
        const p = project3D(u * 1.65, -0.45 + inten * 1.25, zr, cam, w, h, 1.18);
        if (c === 0) ctx.moveTo(p.sx, p.sy); else ctx.lineTo(p.sx, p.sy);
      }
      ctx.strokeStyle = rgbStr(colRgb, 0.18 + 0.58 * frac);
      ctx.lineWidth = r === rows - 1 ? 2.4 : 1.2;
      ctx.stroke();
    }

    // Mini 3D Bloch / Duality Vector indicator in top-right corner
    const bx = w - 64, by = 64, br = 36;
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.35)';
    ctx.lineWidth = 1.2;
    ctx.beginPath(); ctx.arc(bx, by, br, 0, Math.PI * 2); ctx.stroke();
    ctx.beginPath(); ctx.ellipse(bx, by, br, br * 0.35, 0, 0, Math.PI * 2); ctx.stroke();
    const vx = bx + Math.sin(thetaRad) * br * 0.92;
    const vy = by - Math.cos(thetaRad) * br * 0.92;
    ctx.strokeStyle = V > 0.5 ? '#34d399' : '#fb7185';
    ctx.lineWidth = 2.6;
    ctx.beginPath(); ctx.moveTo(bx, by); ctx.lineTo(vx, vy); ctx.stroke();
    ctx.fillStyle = '#f8fafc';
    ctx.beginPath(); ctx.arc(vx, vy, 3.5, 0, Math.PI * 2); ctx.fill();
    ctx.restore();

    ctx.fillStyle = V > 0.5 ? '#6ee7b7' : '#fda4af';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText(disagree && !state.useRepairedSlitR
      ? '3D Wavefield COLLAPSED (D=' + D.toFixed(2) + ') - Overflow Leaks Which-Slit Identity!'
      : '3D Wavefield COHERENT (V=' + V.toFixed(2) + ') - MeaningID Identical Across Slits', 12, h - 10);
  }

  // =========================================================================
  // TAB 4: FULL 3D ROTATING EULER BRICK CRYSTAL + STANDING-WAVE LASERS
  // =========================================================================
  function cavityResonance(lenVal, M) {
    const nearest = Math.round(lenVal);
    if (Math.abs(lenVal - nearest) < 1e-11) return 1.0;
    let s = 0.0;
    for (let k = 1; k <= M; k++) {
      const c = Math.cos(Math.PI * k * lenVal);
      s += c * c;
    }
    return s / M;
  }

  function formatLen(sq) {
    const r = Math.round(Math.sqrt(sq));
    if (r * r === sq) return { exact: true, val: r, text: r + ' (in Z)' };
    const f = Math.sqrt(sq);
    return { exact: false, val: f, text: f.toFixed(5) + ' (not Z)' };
  }

  function drawStandingWave3D(ctx, p0, p1, exact, col, cam, w, h) {
    const segs = 44;
    const phase = state.t * (exact ? 5.0 : 14.0);
    ctx.beginPath();
    for (let i = 0; i <= segs; i++) {
      const u = i / segs;
      const bx = p0[0] + (p1[0] - p0[0]) * u;
      const by = p0[1] + (p1[1] - p0[1]) * u;
      const bz = p0[2] + (p1[2] - p0[2]) * u;
      const env = Math.sin(Math.PI * u);
      const amp = exact
        ? 0.055 * Math.sin(Math.PI * 6 * u) * Math.cos(phase) * env
        : 0.075 * (Math.sin(13.7 * u + phase) + 0.6 * Math.cos(21.3 * u - phase * 1.4)) * env;
      const pt = project3D(bx, by + amp, bz, cam, w, h, 1.32);
      if (i === 0) ctx.moveTo(pt.sx, pt.sy); else ctx.lineTo(pt.sx, pt.sy);
    }
    ctx.strokeStyle = col;
    ctx.lineWidth = exact ? 2.6 : 2.2;
    ctx.stroke();
  }

  function renderBrick3D() {
    const A = Math.max(1, Math.floor(Number(el('inp-brick-a').value) || 44));
    const B = Math.max(1, Math.floor(Number(el('inp-brick-b').value) || 117));
    const C = Math.max(1, Math.floor(Number(el('inp-brick-c').value) || 240));
    const M = state.brickM;
    el('val-brick-m').textContent = M + ' harmonics';

    const fab = formatLen(A * A + B * B);
    const fac = formatLen(A * A + C * C);
    const fbc = formatLen(B * B + C * C);
    const dbody = formatLen(A * A + B * B + C * C);

    const rAB = cavityResonance(fab.val, M);
    const rAC = cavityResonance(fac.val, M);
    const rBC = cavityResonance(fbc.val, M);
    const rD = cavityResonance(dbody.val, M);
    const coinc = rAB * rAC * rBC * rD;

    function updateCard(idVal, idRes, info, res) {
      const elV = el(idVal), elR = el(idRes);
      elV.textContent = info.text;
      elV.className = info.exact ? 'wl-kpi-val wl-kpi-val-green' : 'wl-kpi-val wl-kpi-val-rose';
      elR.textContent = (info.exact ? 'Locked: ' : 'Dephased: ') + res.toFixed(4);
    }
    updateCard('kpi-fab', 'kpi-fab-res', fab, rAB);
    updateCard('kpi-fac', 'kpi-fac-res', fac, rAC);
    updateCard('kpi-fbc', 'kpi-fbc-res', fbc, rBC);
    updateCard('kpi-dbody', 'kpi-dbody-res', dbody, rD);
    el('kpi-coincidence').textContent = '4-Way Coincidence C_M = ' + coinc.toFixed(4);

    // 1. Full Interactive 3D Rotating Crystal Brick with Standing-Wave Lasers
    const gDim = sizeCanvas(el('cv-brick-geo'));
    if (gDim) {
      const ctx = gDim.ctx, w = gDim.w, h = gDim.h;
      drawStarfieldBg(ctx, w, h);
      const cam = state.cam.brick;

      const maxL = Math.max(A, B, C, 1);
      const sx = 0.52 + (A / maxL) * 0.72;
      const sy = 0.52 + (B / maxL) * 0.72;
      const sz = 0.52 + (C / maxL) * 0.72;

      const v = [
        [-sx, -sy, -sz], [sx, -sy, -sz], [sx, sy, -sz], [-sx, sy, -sz],
        [-sx, -sy,  sz], [sx, -sy,  sz], [sx, sy,  sz], [-sx, sy,  sz]
      ];
      const pv = v.map(function (p) { return project3D(p[0], p[1], p[2], cam, w, h, 1.32); });

      // Translucent crystal faces
      const faces = [[0,1,2,3],[4,5,6,7],[0,1,5,4],[2,3,7,6],[1,2,6,5],[0,3,7,4]];
      ctx.fillStyle = 'rgba(56, 189, 248, 0.05)';
      ctx.strokeStyle = 'rgba(148, 163, 184, 0.38)';
      ctx.lineWidth = 1.25;
      faces.forEach(function (f) {
        ctx.beginPath();
        ctx.moveTo(pv[f[0]].sx, pv[f[0]].sy);
        for (let i = 1; i < 4; i++) ctx.lineTo(pv[f[i]].sx, pv[f[i]].sy);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      });

      // Glowing 3D standing-wave laser diagonals
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      drawStandingWave3D(ctx, v[0], v[2], fab.exact, fab.exact ? '#38bdf8' : 'rgba(248,113,113,0.75)', cam, w, h);
      drawStandingWave3D(ctx, v[0], v[5], fac.exact, fac.exact ? '#34d399' : 'rgba(248,113,113,0.75)', cam, w, h);
      drawStandingWave3D(ctx, v[0], v[7], fbc.exact, fbc.exact ? '#fbbf24' : 'rgba(248,113,113,0.75)', cam, w, h);
      drawStandingWave3D(ctx, v[0], v[6], dbody.exact, dbody.exact ? '#6ee7b7' : '#fb7185', cam, w, h);

      // Glowing corner nodes
      pv.forEach(function (pt, idx) {
        ctx.fillStyle = idx === 0 || idx === 6 ? '#f8fafc' : '#38bdf8';
        ctx.beginPath(); ctx.arc(pt.sx, pt.sy, idx === 0 || idx === 6 ? 4 : 2.6, 0, Math.PI * 2); ctx.fill();
      });
      ctx.restore();

      ctx.fillStyle = '#cbd5e1';
      ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText('3D Crystal Cavity (' + A + ', ' + B + ', ' + C + ') - Drag to orbit', 12, 18);
      ctx.fillStyle = dbody.exact ? '#6ee7b7' : '#fda4af';
      ctx.fillText('Body D: ' + (dbody.exact ? 'COHERENT LOCK (in Z)' : 'DEPHASED LASER (irrational)'), 12, h - 10);
    }

    // 2. Paired Harmonic Resonance Spectrum
    const cv = el('cv-brick');
    const dim = sizeCanvas(cv);
    if (dim) {
      const ctx = dim.ctx, w = dim.w, h = dim.h;
      drawStarfieldBg(ctx, w, h);
      const padL = 38, padR = 14, padT = 28, padB = 26;
      const pw = w - padL - padR, ph = h - padT - padB;

      ctx.strokeStyle = 'rgba(148, 163, 184, 0.2)';
      ctx.beginPath();
      ctx.moveTo(padL, padT + ph * 0.5); ctx.lineTo(padL + pw, padT + ph * 0.5);
      ctx.moveTo(padL, padT + ph); ctx.lineTo(padL + pw, padT + ph);
      ctx.stroke();

      const channels = [
        { name: 'F_AB', info: fab, col: '#38bdf8' },
        { name: 'F_AC', info: fac, col: '#34d399' },
        { name: 'F_BC', info: fbc, col: '#fbbf24' },
        { name: 'D (4D)', info: dbody, col: '#fb7185' }
      ];
      channels.forEach(function (ch, idx) {
        ctx.strokeStyle = ch.col;
        ctx.lineWidth = idx === 3 ? 2.5 : 1.8;
        ctx.beginPath();
        let runSum = 0.0;
        for (let m = 1; m <= M; m++) {
          runSum += ch.info.exact ? 1.0 : Math.pow(Math.cos(Math.PI * m * ch.info.val), 2);
          const avg = runSum / m;
          const px = padL + ((m - 1) / Math.max(1, M - 1)) * pw;
          const py = padT + ph - avg * (ph - 10);
          if (m === 1) ctx.moveTo(px, py); else ctx.lineTo(px, py);
        }
        ctx.stroke();
        ctx.fillStyle = ch.col;
        ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
        ctx.fillText(ch.name, padL + 6 + idx * 62, 16);
      });
      ctx.fillStyle = '#94a3b8';
      ctx.fillText('1.0', 10, padT + 10);
      ctx.fillText('0.5', 10, padT + ph * 0.5 + 4);
      ctx.fillText('0.0', 10, padT + ph);
      ctx.fillText('m=1', padL, h - 8);
      ctx.fillText('m=' + M, padL + pw - 36, h - 8);
    }
  }

  function switchTab(tab) {
    state.activeTab = tab;
    ['alpha', 'fermat', 'eraser', 'brick'].forEach(function (t) {
      el('panel-' + t).classList.toggle('wl-hidden', t !== tab);
      const btn = el('tab-btn-' + t);
      btn.className = t === tab ? 'wl-tab wl-tab-active' : 'wl-tab';
      btn.setAttribute('aria-selected', t === tab ? 'true' : 'false');
    });
  }

  // Unified 60 FPS real-time 3D render loop
  let lastTs = 0;
  function frame(ts) {
    const dt = lastTs ? Math.min(0.05, (ts - lastTs) / 1000.0) : 0.016;
    lastTs = ts;
    if (!state.paused) {
      state.t += dt;
      if (state.autoOrbit) {
        state.cam.hyp.yaw += dt * 0.35;
        state.cam.brick.yaw += dt * 0.32;
        state.cam.helix.yaw += dt * 0.22;
      }
      samplePhotons();
    }
    if (state.activeTab === 'alpha') renderAlpha3D();
    else if (state.activeTab === 'fermat') renderFermat3D();
    else if (state.activeTab === 'eraser') renderEraser3D();
    else if (state.activeTab === 'brick') renderBrick3D();
    requestAnimationFrame(frame);
  }

  window.addEventListener('DOMContentLoaded', function () {
    if (!el('tab-btn-alpha')) return;

    // Attach 3D drag-orbit & zoom to every 3D viewport
    attachOrbit(el('cv-alpha-screen'), 'alpha');
    attachOrbit(el('cv-hypersphere'), 'hyp');
    attachOrbit(el('cv-fermat-comb'), 'fermat');
    attachOrbit(el('cv-helix-path'), 'helix');
    attachOrbit(el('cv-eraser'), 'eraser');
    attachOrbit(el('cv-brick-geo'), 'brick');

    // Respect prefers-reduced-motion initially
    if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      state.autoOrbit = false;
    }

    // Play/Pause & Auto-Orbit toolbar buttons
    const btnMotion = el('btn-toggle-motion');
    if (btnMotion) {
      btnMotion.addEventListener('click', function () {
        state.paused = !state.paused;
        btnMotion.textContent = state.paused ? 'Resume 3D Waves' : 'Pause 3D Waves';
      });
    }
    const btnOrbit = el('btn-toggle-orbit');
    if (btnOrbit) {
      btnOrbit.addEventListener('click', function () {
        state.autoOrbit = !state.autoOrbit;
        btnOrbit.textContent = state.autoOrbit ? 'Auto-Orbit: ON' : 'Auto-Orbit: OFF';
      });
    }
    const btnResetCam = el('btn-reset-cam');
    if (btnResetCam) {
      btnResetCam.addEventListener('click', function () {
        state.cam.alpha  = { yaw: -0.58, pitch: 0.44, zoom: 1.0 };
        state.cam.hyp    = { yaw: 0.42,  pitch: 0.35, zoom: 1.0 };
        state.cam.fermat = { yaw: -0.62, pitch: 0.46, zoom: 1.0 };
        state.cam.helix  = { yaw: 0.35,  pitch: 0.28, zoom: 1.0 };
        state.cam.eraser = { yaw: -0.55, pitch: 0.48, zoom: 1.0 };
        state.cam.brick  = { yaw: 0.68,  pitch: 0.42, zoom: 1.0 };
      });
    }

    // Tab navigation
    el('tab-btn-alpha').addEventListener('click', function () { switchTab('alpha'); });
    el('tab-btn-fermat').addEventListener('click', function () { switchTab('fermat'); });
    el('tab-btn-eraser').addEventListener('click', function () { switchTab('eraser'); });
    el('tab-btn-brick').addEventListener('click', function () { switchTab('brick'); });

    // Guided 4-Step Tour
    el('tour-step-1').addEventListener('click', function () {
      switchTab('alpha');
      state.lambdaNm = 1000; state.hRUm = ALPHA_HR_EXACT; state.hLUm = 0; state.comparePlate = true;
      el('inp-lambda').value = '1000'; el('inp-hr').value = String(ALPHA_HR_EXACT); el('inp-hl').value = '0';
      el('chk-compare-plate').checked = true;
      resetPhotons();
    });
    el('tour-step-2').addEventListener('click', function () {
      switchTab('fermat');
      state.nR = 768; state.nL = 91; state.combM = 32;
      el('inp-nr').value = '768'; el('inp-nl').value = '91'; el('inp-comb-m').value = '32';
      el('inp-fermat-n').value = '581543';
      runFermatFactorizer();
    });
    el('tour-step-3').addEventListener('click', function () {
      switchTab('eraser');
      state.useCustomAce = false; state.fixtureIdx = 1; state.useRepairedSlitR = false; state.couplingDeg = 90;
      el('inp-eraser-gain').value = '90';
    });
    el('tour-step-4').addEventListener('click', function () {
      switchTab('brick');
      el('inp-brick-a').value = '44'; el('inp-brick-b').value = '117'; el('inp-brick-c').value = '240';
      state.brickM = 48; el('inp-brick-m').value = '48';
    });

    // Tab 1 controls
    el('preset-alpha-500').addEventListener('click', function () {
      state.lambdaNm = 500; state.hRUm = ALPHA_HR_EXACT; state.hLUm = 0;
      el('inp-lambda').value = '500'; el('inp-hr').value = String(ALPHA_HR_EXACT); el('inp-hl').value = '0';
      resetPhotons();
    });
    el('preset-alpha-1000').addEventListener('click', function () {
      state.lambdaNm = 1000; state.hRUm = ALPHA_HR_EXACT; state.hLUm = 0;
      el('inp-lambda').value = '1000'; el('inp-hr').value = String(ALPHA_HR_EXACT); el('inp-hl').value = '0';
      resetPhotons();
    });
    el('preset-macro-200').addEventListener('click', function () {
      state.lambdaNm = 500; state.hRUm = 200.0; state.hLUm = 0;
      el('inp-lambda').value = '500'; el('inp-hr').value = '200'; el('inp-hl').value = '0';
      resetPhotons();
    });
    el('btn-photon-toggle').addEventListener('click', function () {
      state.photonStreamOn = !state.photonStreamOn;
      el('photon-btn-title').textContent = state.photonStreamOn ? 'Pause Photon Stream' : 'Emit Single Photons';
    });
    el('inp-lambda').addEventListener('input', function (e) { state.lambdaNm = Number(e.target.value); resetPhotons(); });
    el('inp-hr').addEventListener('input', function (e) { state.hRUm = Number(e.target.value); resetPhotons(); });
    el('inp-hl').addEventListener('input', function (e) { state.hLUm = Number(e.target.value); resetPhotons(); });
    el('inp-hyp-r').addEventListener('input', function (e) { state.hypRUm = Number(e.target.value); });
    el('chk-compare-plate').addEventListener('change', function (e) { state.comparePlate = e.target.checked; });

    // Tab 2 controls
    el('preset-qs-35').addEventListener('click', function () {
      state.nR = 12; state.nL = 2; state.radiusAUm = 8.0;
      el('inp-nr').value = '12'; el('inp-nl').value = '2'; el('inp-radius-a').value = '8';
    });
    el('preset-fermat-768').addEventListener('click', function () {
      state.nR = 768; state.nL = 91; state.radiusAUm = 8.0;
      el('inp-nr').value = '768'; el('inp-nl').value = '91'; el('inp-radius-a').value = '8';
      el('inp-fermat-n').value = '581543';
      runFermatFactorizer();
    });
    el('inp-nr').addEventListener('input', function (e) { state.nR = Number(e.target.value); });
    el('inp-nl').addEventListener('input', function (e) { state.nL = Number(e.target.value); });
    el('inp-radius-a').addEventListener('input', function (e) { state.radiusAUm = Number(e.target.value); });
    el('inp-comb-m').addEventListener('input', function (e) { state.combM = Number(e.target.value); });
    el('btn-chiral-flip').addEventListener('click', function () {
      state.nR = -state.nR; el('inp-nr').value = String(state.nR);
    });
    el('btn-run-fermat').addEventListener('click', runFermatFactorizer);
    document.querySelectorAll('[data-fermat-n]').forEach(function (chip) {
      chip.addEventListener('click', function () {
        el('inp-fermat-n').value = chip.getAttribute('data-fermat-n');
        runFermatFactorizer();
      });
    });

    // Tab 3 controls
    for (let i = 0; i < FIXTURES.length; i++) {
      (function (idx) {
        el('fix-btn-' + idx).addEventListener('click', function () {
          state.useCustomAce = false; state.fixtureIdx = idx;
        });
      })(i);
    }
    el('btn-apply-ace').addEventListener('click', function () {
      state.customA = parseBigIntSafe(el('inp-ace-a').value, 3n);
      state.customC = parseBigIntSafe(el('inp-ace-c').value, 5n);
      state.customE = parseBigIntSafe(el('inp-ace-e').value, 7n);
      state.useCustomAce = true;
    });
    el('btn-toggle-repair').addEventListener('click', function () { state.useRepairedSlitR = !state.useRepairedSlitR; });
    el('inp-eraser-gain').addEventListener('input', function (e) { state.couplingDeg = Number(e.target.value); });

    // Tab 4 controls
    function setBrick(a, b, c) {
      el('inp-brick-a').value = String(a);
      el('inp-brick-b').value = String(b);
      el('inp-brick-c').value = String(c);
    }
    el('brick-btn-halcke').addEventListener('click', function () { setBrick(44, 117, 240); });
    el('brick-btn-saunderson').addEventListener('click', function () { setBrick(240, 252, 275); });
    el('brick-btn-euler').addEventListener('click', function () { setBrick(85, 132, 720); });
    el('brick-btn-quad').addEventListener('click', function () { setBrick(12, 15, 16); });
    el('inp-brick-m').addEventListener('input', function (e) { state.brickM = Number(e.target.value); });

    requestAnimationFrame(frame);
  });
})();
