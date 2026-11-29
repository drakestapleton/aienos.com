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
    // Tab 1: 4D Alpha Dispersion
    lambdaNm: 500,
    hRUm: ALPHA_HR_EXACT,
    hLUm: 0.0,
    hypRUm: 120.0,
    comparePlate: true,
    photonStreamOn: false,
    photonBins: new Array(180).fill(0),
    photonTotal: 0,
    hoverXM: null,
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

  let animFrameId = null;

  function el(id) {
    return document.getElementById(id);
  }

  function wavelengthToRgb(nm) {
    let r = 0, g = 0, b = 0;
    if (nm >= 380 && nm < 440) { r = -(nm - 440) / 60; b = 1; }
    else if (nm >= 440 && nm < 490) { g = (nm - 440) / 50; b = 1; }
    else if (nm >= 490 && nm < 510) { g = 1; b = -(nm - 510) / 20; }
    else if (nm >= 510 && nm < 580) { r = (nm - 510) / 70; g = 1; }
    else if (nm >= 580 && nm < 645) { r = 1; g = -(nm - 645) / 65; }
    else if (nm >= 645 && nm <= 780) { r = 1; }
    else if (nm > 780) { r = 0.85; g = 0.25; b = 0.38; }
    const rr = Math.round(255 * Math.max(0.22, r));
    const gg = Math.round(255 * Math.max(0.22, g));
    const bb = Math.round(255 * Math.max(0.22, b));
    return 'rgb(' + rr + ', ' + gg + ', ' + bb + ')';
  }

  function sizeCanvas(cv) {
    const rect = cv.parentElement.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(240, Math.floor(rect.width));
    const h = Math.max(120, Math.floor(rect.height));
    if (cv.width !== Math.floor(w * dpr) || cv.height !== Math.floor(h * dpr)) {
      cv.width = Math.floor(w * dpr);
      cv.height = Math.floor(h * dpr);
    }
    const ctx = cv.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return { ctx: ctx, w: w, h: h };
  }

  function deltaEll4D(X, hLM, hRM) {
    const xL = -D_SLIT_M / 2.0;
    const xR = D_SLIT_M / 2.0;
    const ellL = Math.sqrt(L_SCREEN_M * L_SCREEN_M + (X - xL) * (X - xL) + 4.0 * hLM * hLM);
    const ellR = Math.sqrt(L_SCREEN_M * L_SCREEN_M + (X - xR) * (X - xR) + 4.0 * hRM * hRM);
    return ellL - ellR;
  }

  function resetPhotons() {
    state.photonBins.fill(0);
    state.photonTotal = 0;
    el('photon-count-lbl').textContent = '0 hits sampled';
  }

  function stepPhotons() {
    if (!state.photonStreamOn || state.activeTab !== 'alpha') return;
    const lamM = state.lambdaNm * 1e-9;
    const hLM = state.hLUm * 1e-6;
    const hRM = state.hRUm * 1e-6;
    const spanM = 4.5e-3;
    const nBins = state.photonBins.length;
    for (let k = 0; k < 28; k++) {
      const u = Math.random();
      const xTry = (u * 2.0 - 1.0) * spanM;
      const dEll = deltaEll4D(xTry, hLM, hRM);
      const prob = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEll));
      if (Math.random() <= prob) {
        const bi = Math.min(nBins - 1, Math.max(0, Math.floor(u * nBins)));
        state.photonBins[bi] += 1;
        state.photonTotal += 1;
      }
    }
    el('photon-count-lbl').textContent = state.photonTotal.toLocaleString() + ' hits sampled';
    renderAlphaPanel();
    animFrameId = requestAnimationFrame(stepPhotons);
  }

  function renderAlphaPanel() {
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

    el('kpi-x0').textContent = Math.abs(x0M) < 1e-4
      ? (x0M * 1e6).toFixed(5) + ' um'
      : (x0M * 1e3).toFixed(5) + ' mm';
    el('kpi-s0').textContent = (s0M * 1e3).toFixed(5) + ' mm';
    el('kpi-ratio').textContent = ratio.toFixed(8);
    el('kpi-alpha-mult').textContent = (ratio / ALPHA_FINE).toFixed(4) + ' x alpha';
    el('kpi-rw0').textContent = rw0Sq >= 0 ? rw0Um.toFixed(2) + ' um' : '0 um (|h_R| > R)';

    const cv = el('cv-alpha-screen');
    const dim = sizeCanvas(cv);
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    ctx.clearRect(0, 0, w, h);

    const padL = 44, padR = 18, padT = 22, padB = 30;
    const pw = w - padL - padR;
    const ph = h - padT - padB;
    const spanM = 4.5e-3;
    const beamCol = wavelengthToRgb(state.lambdaNm);

    // Top detector fringe glow strip colored by wavelength
    for (let px = 0; px < pw; px += 2) {
      const xM = ((px / pw) * 2.0 - 1.0) * spanM;
      const dEll = deltaEll4D(xM, hLM, hRM);
      const inten = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEll));
      ctx.fillStyle = beamCol;
      ctx.globalAlpha = 0.08 + 0.62 * inten;
      ctx.fillRect(padL + px, 4, 2, 12);
    }
    ctx.globalAlpha = 1.0;

    // Axes
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.22)';
    ctx.lineWidth = 1;
    const zeroX = padL + pw * 0.5;
    ctx.beginPath();
    ctx.moveTo(zeroX, padT);
    ctx.lineTo(zeroX, padT + ph);
    ctx.moveTo(padL, padT + ph);
    ctx.lineTo(padL + pw, padT + ph);
    ctx.stroke();

    // Photon Histogram
    if (state.photonTotal > 0) {
      const maxBin = Math.max(1, Math.max.apply(null, state.photonBins));
      const binW = pw / state.photonBins.length;
      ctx.fillStyle = 'rgba(52, 211, 153, 0.30)';
      for (let i = 0; i < state.photonBins.length; i++) {
        const bh = (state.photonBins[i] / maxBin) * (ph * 0.92);
        ctx.fillRect(padL + i * binW, padT + ph - bh, Math.max(1, binW - 0.5), bh);
      }
    }

    // 3D Phase Plate comparison curve
    const refS0_500 = (500e-9 * Math.sqrt(L_SCREEN_M * L_SCREEN_M + (D_SLIT_M * D_SLIT_M) / 4.0)) / D_SLIT_M;
    const fixedPhasePlate = 2.0 * Math.PI * (x0M / refS0_500);
    if (state.comparePlate) {
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 1.6;
      ctx.setLineDash([5, 4]);
      ctx.beginPath();
      for (let px = 0; px <= pw; px++) {
        const xM = ((px / pw) * 2.0 - 1.0) * spanM;
        const dEll0 = deltaEll4D(xM, 0, 0);
        const yVal = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEll0 - fixedPhasePlate));
        const py = padT + ph - yVal * (ph - 8);
        if (px === 0) ctx.moveTo(padL + px, py);
        else ctx.lineTo(padL + px, py);
      }
      ctx.stroke();
      ctx.setLineDash([]);

      const xPlateM = x0M * (state.lambdaNm / 500.0);
      const platePx = padL + ((xPlateM / spanM + 1.0) * 0.5) * pw;
      if (platePx >= padL && platePx <= padL + pw) {
        ctx.strokeStyle = 'rgba(251, 191, 36, 0.75)';
        ctx.beginPath();
        ctx.moveTo(platePx, padT);
        ctx.lineTo(platePx, padT + ph);
        ctx.stroke();
      }
    }

    // True 4D Metric Offset Curve
    ctx.strokeStyle = beamCol;
    ctx.lineWidth = 2.3;
    ctx.beginPath();
    for (let px = 0; px <= pw; px++) {
      const xM = ((px / pw) * 2.0 - 1.0) * spanM;
      const dEll = deltaEll4D(xM, hLM, hRM);
      const yVal = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEll));
      const py = padT + ph - yVal * (ph - 8);
      if (px === 0) ctx.moveTo(padL + px, py);
      else ctx.lineTo(padL + px, py);
    }
    ctx.stroke();

    // Achromatic X0 marker
    const x0Px = padL + ((x0M / spanM + 1.0) * 0.5) * pw;
    if (x0Px >= padL && x0Px <= padL + pw) {
      ctx.strokeStyle = '#34d399';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(x0Px, padT);
      ctx.lineTo(x0Px, padT + ph);
      ctx.stroke();
      ctx.fillStyle = '#6ee7b7';
      ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText('X0 (4D pinned)', Math.min(padL + pw - 96, x0Px + 5), padT + 13);
    }

    // Interactive hover probe crosshair
    const probeEl = el('alpha-probe-readout');
    if (state.hoverXM !== null) {
      const hxPx = padL + ((state.hoverXM / spanM + 1.0) * 0.5) * pw;
      if (hxPx >= padL && hxPx <= padL + pw) {
        const dEllH = deltaEll4D(state.hoverXM, hLM, hRM);
        const intenH = 0.5 * (1.0 + Math.cos((2.0 * Math.PI / lamM) * dEllH));
        const hyPx = padT + ph - intenH * (ph - 8);
        ctx.strokeStyle = 'rgba(248, 250, 252, 0.45)';
        ctx.setLineDash([2, 3]);
        ctx.beginPath();
        ctx.moveTo(hxPx, padT);
        ctx.lineTo(hxPx, padT + ph);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = '#f8fafc';
        ctx.beginPath();
        ctx.arc(hxPx, hyPx, 4, 0, Math.PI * 2);
        ctx.fill();
        probeEl.textContent = 'Probe X=' + (state.hoverXM * 1e3).toFixed(3) + ' mm | I(X)=' + intenH.toFixed(4) + ' | dEll=' + (dEllH * 1e9).toFixed(2) + ' nm';
      }
    } else {
      probeEl.textContent = 'Hover screen to probe exact X, I(X), and path difference dEll';
    }

    // X-axis ticks
    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    [-4, -2, 0, 2, 4].forEach(function (mm) {
      const tx = padL + (((mm * 1e-3) / spanM + 1.0) * 0.5) * pw;
      ctx.fillText(mm + ' mm', tx - 16, h - 8);
    });
    ctx.fillText('1.0', 12, padT + 12);
    ctx.fillText('0.0', 12, padT + ph);

    // 4D Hypersphere Cross-Section at w = 0
    const cvH = el('cv-hypersphere');
    const hDim = sizeCanvas(cvH);
    const hctx = hDim.ctx;
    hctx.clearRect(0, 0, hDim.w, hDim.h);

    const midY = hDim.h * 0.56;
    const leftCx = hDim.w * 0.30;
    const rightCx = hDim.w * 0.74;
    const scalePx = Math.min(hDim.h * 0.34, hDim.w * 0.16) / 260.0;

    hctx.strokeStyle = 'rgba(56, 189, 248, 0.55)';
    hctx.lineWidth = 1.5;
    hctx.beginPath();
    hctx.moveTo(14, midY);
    hctx.lineTo(hDim.w * 0.54, midY);
    hctx.stroke();
    hctx.fillStyle = '#7dd3fc';
    hctx.font = '10px ui-monospace, SFMono-Regular, Menlo, monospace';
    hctx.fillText('w = 0 boundary', 16, midY - 6);

    const rPx = state.hypRUm * scalePx;
    const hShiftPx = state.hRUm * scalePx;
    hctx.strokeStyle = 'rgba(192, 132, 252, 0.85)';
    hctx.fillStyle = 'rgba(168, 85, 247, 0.16)';
    hctx.beginPath();
    hctx.arc(leftCx, midY - hShiftPx, rPx, 0, Math.PI * 2);
    hctx.fill();
    hctx.stroke();

    if (rw0Um > 0) {
      const chordPx = rw0Um * scalePx;
      hctx.strokeStyle = '#fbbf24';
      hctx.lineWidth = 3;
      hctx.beginPath();
      hctx.moveTo(leftCx - chordPx, midY);
      hctx.lineTo(leftCx + chordPx, midY);
      hctx.stroke();
    }

    hctx.fillStyle = '#cbd5e1';
    hctx.fillText('Observed @ w=0', rightCx - 42, 18);
    if (rw0Um > 0) {
      const slicePx = rw0Um * scalePx;
      const grad = hctx.createRadialGradient(rightCx - slicePx * 0.3, midY - slicePx * 0.3, 2, rightCx, midY, slicePx);
      grad.addColorStop(0, 'rgba(250, 204, 21, 0.85)');
      grad.addColorStop(1, 'rgba(168, 85, 247, 0.2)');
      hctx.fillStyle = grad;
      hctx.strokeStyle = '#fbbf24';
      hctx.lineWidth = 1.5;
      hctx.beginPath();
      hctx.arc(rightCx, midY, slicePx, 0, Math.PI * 2);
      hctx.fill();
      hctx.stroke();
    } else {
      hctx.fillStyle = '#f87171';
      hctx.fillText('Unobserved (|h_R| > R)', rightCx - 56, midY + 4);
    }
  }

  function renderFermatPanel() {
    const nR = state.nR;
    const nL = state.nL;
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
    el('lbl-chiral-note').textContent = 'Helicity: n_R = ' + (nR >= 0 ? '+' + nR : nR) + ' (I invariant under +/-n_R)';

    const fA = Math.abs(nR) - Math.abs(nL);
    const fB = Math.abs(nR) + Math.abs(nL);
    el('kpi-w-diff').textContent = diffSq.toLocaleString();
    el('kpi-w-factors').textContent = '(' + Math.abs(nR) + '-' + Math.abs(nL) + ')(' + Math.abs(nR) + '+' + Math.abs(nL) + ') = ' + fA + ' x ' + fB;

    const sumParity = (Math.abs(nR) + Math.abs(nL)) % 2 === 0;
    if (sumParity) {
      const u = (Math.abs(nR) + Math.abs(nL)) / 2;
      const v = (Math.abs(nR) - Math.abs(nL)) / 2;
      el('kpi-w-uv').textContent = u + ' x ' + v + ' = ' + (u * v).toLocaleString();
    } else {
      el('kpi-w-uv').textContent = 'N/4 = ' + (diffSq / 4).toFixed(2);
    }
    el('kpi-w-k').textContent = (KM * 1e6).toFixed(5) + ' um';
    el('kpi-w-x0').textContent = Math.abs(x0M) >= 1.0
      ? x0M.toFixed(4) + ' m'
      : (x0M * 1e3).toFixed(5) + ' mm';

    const cv = el('cv-fermat-comb');
    const dim = sizeCanvas(cv);
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    ctx.clearRect(0, 0, w, h);

    const padL = 42, padR = 16, padT = 18, padB = 28;
    const pw = w - padL - padR;
    const ph = h - padT - padB;
    const halfWin = 2.5e-3;
    const hLM = Math.PI * aM * Math.abs(nL);
    const hRM = Math.PI * aM * Math.abs(nR);

    ctx.strokeStyle = 'rgba(148, 163, 184, 0.2)';
    ctx.beginPath();
    ctx.moveTo(padL + pw * 0.5, padT);
    ctx.lineTo(padL + pw * 0.5, padT + ph);
    ctx.moveTo(padL, padT + ph);
    ctx.lineTo(padL + pw, padT + ph);
    ctx.stroke();

    ctx.strokeStyle = '#f59e0b';
    ctx.lineWidth = 2.0;
    ctx.beginPath();
    for (let px = 0; px <= pw; px++) {
      const xM = x0M + ((px / pw) * 2.0 - 1.0) * halfWin;
      const dEll = deltaEll4D(xM, hLM, hRM);
      let sumCos = 0.0;
      const baseTheta = (2.0 * Math.PI / lam0) * dEll;
      for (let k = 1; k <= M; k++) {
        sumCos += Math.cos(k * baseTheta);
      }
      const inten = 0.5 * (1.0 + sumCos / M);
      const py = padT + ph - inten * (ph - 8);
      if (px === 0) ctx.moveTo(padL + px, py);
      else ctx.lineTo(padL + px, py);
    }
    ctx.stroke();

    ctx.fillStyle = '#fcd34d';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText('Peak locked @ X0 = ' + (x0M * 1e3).toFixed(4) + ' mm (width ~ 1/' + M + ')', padL + 8, padT + 14);
    ctx.fillStyle = '#94a3b8';
    ctx.fillText('X0 - 2.5 mm', padL, h - 8);
    ctx.fillText('X0', padL + pw * 0.5 - 8, h - 8);
    ctx.fillText('X0 + 2.5 mm', padL + pw - 74, h - 8);

    // 4D Helical Path
    const cvH = el('cv-helix-path');
    const hDim = sizeCanvas(cvH);
    const hctx = hDim.ctx;
    hctx.clearRect(0, 0, hDim.w, hDim.h);

    const visTurns = Math.min(28, Math.abs(nR));
    const signDir = nR >= 0 ? 1 : -1;
    const ampY = hDim.h * 0.30;
    const cy = hDim.h * 0.52;

    hctx.strokeStyle = 'rgba(56, 189, 248, 0.25)';
    hctx.beginPath();
    hctx.moveTo(24, cy);
    hctx.lineTo(hDim.w - 24, cy);
    hctx.stroke();

    hctx.strokeStyle = '#38bdf8';
    hctx.lineWidth = 2;
    hctx.beginPath();
    const steps = 360;
    for (let s = 0; s <= steps; s++) {
      const t = s / steps;
      const px = 24 + t * (hDim.w - 48);
      const yCoord = (Math.cos(2.0 * Math.PI * visTurns * t) - 1.0) * 0.35;
      const wCoord = Math.sin(2.0 * Math.PI * signDir * visTurns * t) * 0.65;
      const py = cy - (wCoord + yCoord * 0.45) * ampY;
      if (s === 0) hctx.moveTo(px, py);
      else hctx.lineTo(px, py);
    }
    hctx.stroke();

    [24, hDim.w - 24].forEach(function (epx, idx) {
      hctx.fillStyle = '#fbbf24';
      hctx.beginPath();
      hctx.arc(epx, cy, 4.5, 0, Math.PI * 2);
      hctx.fill();
      hctx.fillStyle = '#cbd5e1';
      hctx.font = '10px ui-monospace, SFMono-Regular, Menlo, monospace';
      hctx.fillText(idx === 0 ? 't=0 (slit, w=0)' : 't=1 (screen, w=0)', idx === 0 ? 18 : epx - 96, cy + 20);
    });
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
        foundR = candR;
        foundL = candL;
        break;
      }
      if (candR - startA > 200000) break;
    }
    if (foundR === -1) {
      foundR = (raw + 1) / 2;
      foundL = (raw - 1) / 2;
      box.textContent = raw + ' is prime -> trivial lock only: ' + foundR + '^2 - ' + foundL + '^2 = 1 x ' + raw;
      box.className = 'wl-result wl-result-info';
    } else {
      const p1 = foundR - foundL;
      const p2 = foundR + foundL;
      box.textContent = raw + ' = ' + foundR + '^2 - ' + foundL + '^2 = ' + p1 + ' x ' + p2 + ' (dEll(K*N) = 0 resonance!)';
      box.className = 'wl-result';
      if (foundR <= 800 && foundL <= 800) {
        state.nR = foundR;
        state.nL = foundL;
        el('inp-nr').value = String(foundR);
        el('inp-nl').value = String(foundL);
      }
    }
    renderFermatPanel();
  }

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
      if (!s) return fallback;
      return BigInt(s);
    } catch (_) {
      return fallback;
    }
  }

  function renderEraserPanel() {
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

    const cv = el('cv-eraser');
    const dim = sizeCanvas(cv);
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    ctx.clearRect(0, 0, w, h);

    const padL = 42, padR = 16, padT = 20, padB = 28;
    const pw = w - padL - padR;
    const ph = h - padT - padB;
    const spanM = 6.0e-3;
    const slitWidthA = 0.05e-3;
    const lamM = 500e-9;

    // Classical envelope reference (V = 0)
    ctx.strokeStyle = 'rgba(248, 113, 113, 0.35)';
    ctx.setLineDash([4, 4]);
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    for (let px = 0; px <= pw; px++) {
      const xM = ((px / pw) * 2.0 - 1.0) * spanM;
      const beta = (Math.PI * slitWidthA * xM) / (lamM * L_SCREEN_M);
      const env = Math.abs(beta) < 1e-9 ? 1.0 : Math.pow(Math.sin(beta) / beta, 2);
      const py = padT + ph - 0.5 * env * (ph - 8);
      if (px === 0) ctx.moveTo(padL + px, py);
      else ctx.lineTo(padL + px, py);
    }
    ctx.stroke();
    ctx.setLineDash([]);

    // Interference curve
    ctx.strokeStyle = V > 0.5 ? '#34d399' : '#fb7185';
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    for (let px = 0; px <= pw; px++) {
      const xM = ((px / pw) * 2.0 - 1.0) * spanM;
      const beta = (Math.PI * slitWidthA * xM) / (lamM * L_SCREEN_M);
      const env = Math.abs(beta) < 1e-9 ? 1.0 : Math.pow(Math.sin(beta) / beta, 2);
      const phi = (2.0 * Math.PI * D_SLIT_M * xM) / (lamM * L_SCREEN_M);
      const inten = 0.5 * env * (1.0 + V * Math.cos(phi));
      const py = padT + ph - inten * (ph - 8);
      if (px === 0) ctx.moveTo(padL + px, py);
      else ctx.lineTo(padL + px, py);
    }
    ctx.stroke();

    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText(disagree && !state.useRepairedSlitR
      ? 'Semantic Leak Detected -> Interference Collapsed to Classical Envelope'
      : 'Identical MeaningID Across Slits -> Full Quantum Interference Preserved', padL + 8, padT + 14);
  }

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

  function drawBrickWireframe(A, B, C, fab, fac, fbc, dbody) {
    const cv = el('cv-brick-geo');
    if (!cv) return;
    const dim = sizeCanvas(cv);
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    ctx.clearRect(0, 0, w, h);

    // Normalize legs for clean isometric projection
    const maxL = Math.max(A, B, C, 1);
    const na = Math.max(0.28, A / maxL);
    const nb = Math.max(0.28, B / maxL);
    const nc = Math.max(0.28, C / maxL);

    const scale = Math.min(w, h) * 0.36;
    const cx = w * 0.50;
    const cy = h * 0.58;

    function proj(x, y, z) {
      const sx = cx + (x - y) * 0.866 * scale;
      const sy = cy + (x + y) * 0.42 * scale - z * 0.92 * scale;
      return [sx, sy];
    }

    const p000 = proj(-na * 0.5, -nb * 0.5, -nc * 0.35);
    const p100 = proj(na * 0.5, -nb * 0.5, -nc * 0.35);
    const p010 = proj(-na * 0.5, nb * 0.5, -nc * 0.35);
    const p110 = proj(na * 0.5, nb * 0.5, -nc * 0.35);
    const p001 = proj(-na * 0.5, -nb * 0.5, nc * 0.65);
    const p101 = proj(na * 0.5, -nb * 0.5, nc * 0.65);
    const p011 = proj(-na * 0.5, nb * 0.5, nc * 0.65);
    const p111 = proj(na * 0.5, nb * 0.5, nc * 0.65);

    function seg(p, q, col, width, dash) {
      ctx.strokeStyle = col;
      ctx.lineWidth = width;
      ctx.setLineDash(dash || []);
      ctx.beginPath();
      ctx.moveTo(p[0], p[1]);
      ctx.lineTo(q[0], q[1]);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Brick edges
    const edgeCol = 'rgba(148, 163, 184, 0.35)';
    seg(p000, p100, edgeCol, 1.2);
    seg(p000, p010, edgeCol, 1.2);
    seg(p100, p110, edgeCol, 1.2);
    seg(p010, p110, edgeCol, 1.2);
    seg(p001, p101, edgeCol, 1.2);
    seg(p001, p011, edgeCol, 1.2);
    seg(p101, p111, edgeCol, 1.2);
    seg(p011, p111, edgeCol, 1.2);
    seg(p000, p001, edgeCol, 1.2);
    seg(p100, p101, edgeCol, 1.2);
    seg(p010, p011, edgeCol, 1.2);
    seg(p110, p111, edgeCol, 1.2);

    // 3 face diagonals + body diagonal
    seg(p000, p110, fab.exact ? '#38bdf8' : 'rgba(248,113,113,0.45)', 2.0, fab.exact ? [] : [4, 4]);
    seg(p000, p101, fac.exact ? '#34d399' : 'rgba(248,113,113,0.45)', 2.0, fac.exact ? [] : [4, 4]);
    seg(p000, p011, fbc.exact ? '#fbbf24' : 'rgba(248,113,113,0.45)', 2.0, fbc.exact ? [] : [4, 4]);
    seg(p000, p111, dbody.exact ? '#6ee7b7' : '#fb7185', 2.6, dbody.exact ? [] : [6, 4]);

    ctx.font = '10.5px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillStyle = '#cbd5e1';
    ctx.fillText('A=' + A + ', B=' + B + ', C=' + C, 12, 18);
    ctx.fillStyle = dbody.exact ? '#6ee7b7' : '#fda4af';
    ctx.fillText('Body D: ' + (dbody.exact ? 'EXACT INTEGER' : 'IRRATIONAL (DEPHASED)'), 12, h - 10);
  }

  function renderBrickPanel() {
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
      const elV = el(idVal);
      const elR = el(idRes);
      elV.textContent = info.text;
      elV.className = info.exact ? 'wl-kpi-val wl-kpi-val-green' : 'wl-kpi-val wl-kpi-val-rose';
      elR.textContent = (info.exact ? 'Locked: ' : 'Dephased: ') + res.toFixed(4);
    }

    updateCard('kpi-fab', 'kpi-fab-res', fab, rAB);
    updateCard('kpi-fac', 'kpi-fac-res', fac, rAC);
    updateCard('kpi-fbc', 'kpi-fbc-res', fbc, rBC);
    updateCard('kpi-dbody', 'kpi-dbody-res', dbody, rD);
    el('kpi-coincidence').textContent = '4-Way Coincidence C_M = ' + coinc.toFixed(4);

    drawBrickWireframe(A, B, C, fab, fac, fbc, dbody);

    const cv = el('cv-brick');
    const dim = sizeCanvas(cv);
    const ctx = dim.ctx, w = dim.w, h = dim.h;
    ctx.clearRect(0, 0, w, h);

    const padL = 40, padR = 16, padT = 28, padB = 28;
    const pw = w - padL - padR;
    const ph = h - padT - padB;

    ctx.strokeStyle = 'rgba(148, 163, 184, 0.2)';
    ctx.beginPath();
    ctx.moveTo(padL, padT + ph * 0.5);
    ctx.lineTo(padL + pw, padT + ph * 0.5);
    ctx.moveTo(padL, padT + ph);
    ctx.lineTo(padL + pw, padT + ph);
    ctx.stroke();

    const channels = [
      { name: 'F_AB', info: fab, col: '#38bdf8' },
      { name: 'F_AC', info: fac, col: '#34d399' },
      { name: 'F_BC', info: fbc, col: '#fbbf24' },
      { name: 'D (4D)', info: dbody, col: '#fb7185' }
    ];

    channels.forEach(function (ch, idx) {
      ctx.strokeStyle = ch.col;
      ctx.lineWidth = idx === 3 ? 2.4 : 1.8;
      ctx.beginPath();
      let runSum = 0.0;
      for (let m = 1; m <= M; m++) {
        if (ch.info.exact) {
          runSum += 1.0;
        } else {
          const c = Math.cos(Math.PI * m * ch.info.val);
          runSum += c * c;
        }
        const avg = runSum / m;
        const px = padL + ((m - 1) / Math.max(1, M - 1)) * pw;
        const py = padT + ph - avg * (ph - 10);
        if (m === 1) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.stroke();

      ctx.fillStyle = ch.col;
      ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.fillText(ch.name, padL + 6 + idx * 66, 16);
    });

    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    ctx.fillText('1.0', 10, padT + 12);
    ctx.fillText('0.5', 10, padT + ph * 0.5 + 4);
    ctx.fillText('0.0', 10, padT + ph);
    ctx.fillText('m = 1', padL, h - 8);
    ctx.fillText('m = ' + M, padL + pw - 42, h - 8);
  }

  function switchTab(tab) {
    state.activeTab = tab;
    if (tab !== 'alpha' && state.photonStreamOn) {
      state.photonStreamOn = false;
      el('photon-btn-title').textContent = 'Emit Single Photons';
      if (animFrameId) cancelAnimationFrame(animFrameId);
    }
    ['alpha', 'fermat', 'eraser', 'brick'].forEach(function (t) {
      el('panel-' + t).classList.toggle('wl-hidden', t !== tab);
      const btn = el('tab-btn-' + t);
      btn.className = t === tab ? 'wl-tab wl-tab-active' : 'wl-tab';
      btn.setAttribute('aria-selected', t === tab ? 'true' : 'false');
    });
    renderActive();
  }

  function renderActive() {
    if (state.activeTab === 'alpha') renderAlphaPanel();
    else if (state.activeTab === 'fermat') renderFermatPanel();
    else if (state.activeTab === 'eraser') renderEraserPanel();
    else if (state.activeTab === 'brick') renderBrickPanel();
  }

  window.addEventListener('DOMContentLoaded', function () {
    if (!el('tab-btn-alpha')) return;

    // Tab navigation
    el('tab-btn-alpha').addEventListener('click', function () { switchTab('alpha'); });
    el('tab-btn-fermat').addEventListener('click', function () { switchTab('fermat'); });
    el('tab-btn-eraser').addEventListener('click', function () { switchTab('eraser'); });
    el('tab-btn-brick').addEventListener('click', function () { switchTab('brick'); });

    // Guided 4-Step Tour buttons
    el('tour-step-1').addEventListener('click', function () {
      switchTab('alpha');
      state.lambdaNm = 1000;
      state.hRUm = ALPHA_HR_EXACT;
      state.hLUm = 0;
      state.comparePlate = true;
      el('inp-lambda').value = '1000';
      el('inp-hr').value = String(ALPHA_HR_EXACT);
      el('inp-hl').value = '0';
      el('chk-compare-plate').checked = true;
      resetPhotons();
      renderAlphaPanel();
    });
    el('tour-step-2').addEventListener('click', function () {
      switchTab('fermat');
      state.nR = 768;
      state.nL = 91;
      state.combM = 32;
      el('inp-nr').value = '768';
      el('inp-nl').value = '91';
      el('inp-comb-m').value = '32';
      el('inp-fermat-n').value = '581543';
      runFermatFactorizer();
    });
    el('tour-step-3').addEventListener('click', function () {
      switchTab('eraser');
      state.useCustomAce = false;
      state.fixtureIdx = 1;
      state.useRepairedSlitR = false;
      state.couplingDeg = 90;
      el('inp-eraser-gain').value = '90';
      renderEraserPanel();
    });
    el('tour-step-4').addEventListener('click', function () {
      switchTab('brick');
      el('inp-brick-a').value = '44';
      el('inp-brick-b').value = '117';
      el('inp-brick-c').value = '240';
      state.brickM = 48;
      el('inp-brick-m').value = '48';
      renderBrickPanel();
    });

    // Tab 1 controls + hover probe
    el('preset-alpha-500').addEventListener('click', function () {
      state.lambdaNm = 500;
      state.hRUm = ALPHA_HR_EXACT;
      state.hLUm = 0;
      el('inp-lambda').value = '500';
      el('inp-hr').value = String(ALPHA_HR_EXACT);
      el('inp-hl').value = '0';
      resetPhotons();
      renderAlphaPanel();
    });
    el('preset-alpha-1000').addEventListener('click', function () {
      state.lambdaNm = 1000;
      state.hRUm = ALPHA_HR_EXACT;
      state.hLUm = 0;
      el('inp-lambda').value = '1000';
      el('inp-hr').value = String(ALPHA_HR_EXACT);
      el('inp-hl').value = '0';
      resetPhotons();
      renderAlphaPanel();
    });
    el('preset-macro-200').addEventListener('click', function () {
      state.lambdaNm = 500;
      state.hRUm = 200.0;
      state.hLUm = 0;
      el('inp-lambda').value = '500';
      el('inp-hr').value = '200';
      el('inp-hl').value = '0';
      resetPhotons();
      renderAlphaPanel();
    });
    el('btn-photon-toggle').addEventListener('click', function () {
      state.photonStreamOn = !state.photonStreamOn;
      el('photon-btn-title').textContent = state.photonStreamOn ? 'Pause Photon Stream' : 'Emit Single Photons';
      if (state.photonStreamOn) {
        if (animFrameId) cancelAnimationFrame(animFrameId);
        animFrameId = requestAnimationFrame(stepPhotons);
      }
    });
    el('inp-lambda').addEventListener('input', function (e) { state.lambdaNm = Number(e.target.value); resetPhotons(); renderAlphaPanel(); });
    el('inp-hr').addEventListener('input', function (e) { state.hRUm = Number(e.target.value); resetPhotons(); renderAlphaPanel(); });
    el('inp-hl').addEventListener('input', function (e) { state.hLUm = Number(e.target.value); resetPhotons(); renderAlphaPanel(); });
    el('inp-hyp-r').addEventListener('input', function (e) { state.hypRUm = Number(e.target.value); renderAlphaPanel(); });
    el('chk-compare-plate').addEventListener('change', function (e) { state.comparePlate = e.target.checked; renderAlphaPanel(); });

    const cvAlpha = el('cv-alpha-screen');
    cvAlpha.addEventListener('mousemove', function (e) {
      const rect = cvAlpha.getBoundingClientRect();
      const padL = 44, padR = 18;
      const pw = rect.width - padL - padR;
      const rel = (e.clientX - rect.left - padL) / Math.max(1, pw);
      if (rel >= 0 && rel <= 1) {
        state.hoverXM = (rel * 2.0 - 1.0) * 4.5e-3;
        renderAlphaPanel();
      }
    });
    cvAlpha.addEventListener('mouseleave', function () {
      state.hoverXM = null;
      renderAlphaPanel();
    });

    // Tab 2 controls + semiprime chips
    el('preset-qs-35').addEventListener('click', function () {
      state.nR = 12; state.nL = 2; state.radiusAUm = 8.0;
      el('inp-nr').value = '12'; el('inp-nl').value = '2'; el('inp-radius-a').value = '8';
      renderFermatPanel();
    });
    el('preset-fermat-768').addEventListener('click', function () {
      state.nR = 768; state.nL = 91; state.radiusAUm = 8.0;
      el('inp-nr').value = '768'; el('inp-nl').value = '91'; el('inp-radius-a').value = '8';
      el('inp-fermat-n').value = '581543';
      runFermatFactorizer();
    });
    el('inp-nr').addEventListener('input', function (e) { state.nR = Number(e.target.value); renderFermatPanel(); });
    el('inp-nl').addEventListener('input', function (e) { state.nL = Number(e.target.value); renderFermatPanel(); });
    el('inp-radius-a').addEventListener('input', function (e) { state.radiusAUm = Number(e.target.value); renderFermatPanel(); });
    el('inp-comb-m').addEventListener('input', function (e) { state.combM = Number(e.target.value); renderFermatPanel(); });
    el('btn-chiral-flip').addEventListener('click', function () {
      state.nR = -state.nR;
      el('inp-nr').value = String(state.nR);
      renderFermatPanel();
    });
    el('btn-run-fermat').addEventListener('click', runFermatFactorizer);
    document.querySelectorAll('[data-fermat-n]').forEach(function (chip) {
      chip.addEventListener('click', function () {
        el('inp-fermat-n').value = chip.getAttribute('data-fermat-n');
        runFermatFactorizer();
      });
    });

    // Tab 3 controls + custom (a, c, e)
    for (let i = 0; i < FIXTURES.length; i++) {
      (function (idx) {
        el('fix-btn-' + idx).addEventListener('click', function () {
          state.useCustomAce = false;
          state.fixtureIdx = idx;
          renderEraserPanel();
        });
      })(i);
    }
    el('btn-apply-ace').addEventListener('click', function () {
      state.customA = parseBigIntSafe(el('inp-ace-a').value, 3n);
      state.customC = parseBigIntSafe(el('inp-ace-c').value, 5n);
      state.customE = parseBigIntSafe(el('inp-ace-e').value, 7n);
      state.useCustomAce = true;
      renderEraserPanel();
    });
    el('btn-toggle-repair').addEventListener('click', function () {
      state.useRepairedSlitR = !state.useRepairedSlitR;
      renderEraserPanel();
    });
    el('inp-eraser-gain').addEventListener('input', function (e) {
      state.couplingDeg = Number(e.target.value);
      renderEraserPanel();
    });

    // Tab 4 controls + 4th brick preset
    function setBrick(a, b, c) {
      el('inp-brick-a').value = String(a);
      el('inp-brick-b').value = String(b);
      el('inp-brick-c').value = String(c);
      renderBrickPanel();
    }
    el('brick-btn-halcke').addEventListener('click', function () { setBrick(44, 117, 240); });
    el('brick-btn-saunderson').addEventListener('click', function () { setBrick(240, 252, 275); });
    el('brick-btn-euler').addEventListener('click', function () { setBrick(85, 132, 720); });
    el('brick-btn-quad').addEventListener('click', function () { setBrick(12, 15, 16); });
    ['inp-brick-a', 'inp-brick-b', 'inp-brick-c'].forEach(function (id) {
      el(id).addEventListener('input', renderBrickPanel);
    });
    el('inp-brick-m').addEventListener('input', function (e) {
      state.brickM = Number(e.target.value);
      renderBrickPanel();
    });

    window.addEventListener('resize', renderActive);
    renderAlphaPanel();
  });
})();
