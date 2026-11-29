(function () {
  'use strict';

  var DATASETS = {
    global: {
      title: 'Global data center electricity (TWh, zero baseline, Gartner June 2026)',
      max: 640,
      ticks: [0, 200, 400, 600],
      suffix: ' TWh',
      defaultNote: 'Gartner June 2026 estimate: 447 TWh in 2025 rising +26.4% to 565 TWh in 2026. Click or hover a bar for details.',
      values: [
        { label: '2025', value: 447, col: 'var(--strand-a)', detail: '2025 baseline: 447 TWh global data-center electricity demand (Gartner June 2026).' },
        { label: '2026', value: 565, col: 'var(--strand-d)', detail: '2026 estimate: 565 TWh (+118 TWh, +26.4% YoY; Gartner June 2026).' }
      ]
    },
    ai: {
      title: 'AI-optimized server electricity (TWh, zero baseline, Gartner June 2026)',
      max: 300,
      ticks: [0, 100, 200, 300],
      suffix: ' TWh',
      defaultNote: 'Gartner June 2026 estimate: AI-optimized server electricity rising from 95 TWh (2025) to 175 TWh (2026) and 258 TWh projected in 2027*.',
      values: [
        { label: '2025', value: 95, col: 'var(--strand-c)', detail: '2025 estimate: 95 TWh for AI-optimized servers (Gartner June 2026).' },
        { label: '2026', value: 175, col: 'var(--strand-a)', detail: '2026 estimate: 175 TWh (+84.2% vs 2025; Gartner June 2026).' },
        { label: '2027*', value: 258, col: 'var(--strand-b)', detail: '2027* projection: 258 TWh (+171.6% vs 2025; projection, not metered consumption).' }
      ]
    },
    poll: {
      title: 'Local data-center voter survey (%, Heatmap Pro / Embold Aug 2026, n = 2,045)',
      max: 100,
      ticks: [0, 25, 50, 75, 100],
      suffix: '%',
      defaultNote: 'Heatmap Pro / Embold (Aug 8 to 13, 2026, n = 2,045 registered voters, +/-2.3 pts): opposition jumped from 42% (2025) to 75% (2026).',
      values: [
        { label: '2025 Oppose', value: 42, col: 'var(--strand-c)', detail: '2025 baseline: 42% of registered voters opposed a data center in their community.' },
        { label: '2025 Support', value: 43, col: 'var(--strand-d)', detail: '2025 baseline: 43% supported a local data center (virtual tie).' },
        { label: '2026 Oppose', value: 75, col: 'var(--strand-b)', detail: '2026 survey: 75% opposed (+33 percentage points in one year; +/-2.3 pts MoE).' },
        { label: '2026 Support', value: 15, col: 'var(--strand-a)', detail: '2026 survey: 15% supported (-28 percentage points vs 2025).' }
      ]
    }
  };

  var PIPELINE_STEPS = [
    {
      title: '01 · Task Specification',
      badge: 'BUILT IN OMEGA',
      plan: false,
      body: 'Every run starts from an explicit objective with falsifiable acceptance criteria and negative controls, never an uncheckable open-ended prompt.'
    },
    {
      title: '02 · Formal State Representation',
      badge: 'BUILT IN OMEGA',
      plan: false,
      body: 'Current bounds, types, memory slabs, and remaining obligations are encoded deterministically so both search and verifiers see the exact same state.'
    },
    {
      title: '03 · Legal Candidate Operations',
      badge: 'BUILT IN OMEGA',
      plan: false,
      body: 'Grammar and effect rules restrict candidate moves to bounded, inspectable OM-2 / OM-3 transformations rather than arbitrary unconstrained text.'
    },
    {
      title: '04 · Planned AIEN_0 Neural Ranking',
      badge: 'PLANNED · NOT TRAINED YET',
      plan: true,
      body: 'The planned Synthesis Policy Model (AIEN_0) is intended to score which legal operation to try next based on prior synthesis traces. It ranks search order only and holds zero authority over correctness.'
    },
    {
      title: '05 · Omega Search & Refinement',
      badge: 'BUILT IN OMEGA',
      plan: false,
      body: 'Pure seeded-Omega search loops (such as the 24/7 Moosbauer-Poole flip-graph walker in omega-refinery) explore candidate programs under strict invariant budgets.'
    },
    {
      title: '06 · External Verifier (Hard Gate)',
      badge: 'BUILT · LEAN 4 + EXACT 512-BIT',
      plan: false,
      body: 'Independent exact-arithmetic filters, broken-model negative controls, and Lean 4 proofs (0 sorry, 0 native_decide) decide pass or fail outside any neural model.'
    },
    {
      title: '07 · Native Machine Execution',
      badge: 'BUILT ON APPLE SILICON, SPARK & PI 5',
      plan: false,
      body: 'Surviving programs compile via the 4-strand seeded omc into static zero-libc executables and run directly on Grace ARMv9, Blackwell GB10, Cortex-A76, or Apple Silicon.'
    },
    {
      title: '08 · Measured Hardware Evidence',
      badge: 'BUILT · SHA-256 RECEIPTS',
      plan: false,
      body: 'Throughput, memory ceilings, bit-exact cross-host digests, and failures stay published side-by-side in immutable SHA-256 manifests.'
    },
    {
      title: '09 · Governed Procedure Library + Traces',
      badge: 'BUILT · OLLMSP01 / OMSC01',
      plan: false,
      body: 'Verified procedures and epistemic traces are sealed into compact binary capsules (672-byte OMSC01 capsules and OLLMSP01 strands) for future reuse.'
    }
  ];

  var NS = 'http://www.w3.org/2000/svg';
  function svgNode(name, attrs, text) {
    var el = document.createElementNS(NS, name);
    Object.keys(attrs || {}).forEach(function (k) { el.setAttribute(k, attrs[k]); });
    if (text !== undefined) el.textContent = text;
    return el;
  }

  function renderChart(key) {
    var data = DATASETS[key];
    var stage = document.getElementById('plc-chart-stage');
    var titleEl = document.getElementById('plc-chart-title');
    var readout = document.getElementById('plc-chart-readout');
    if (!data || !stage) return;

    if (titleEl) titleEl.textContent = data.title;
    if (readout) readout.textContent = data.defaultNote;
    stage.innerHTML = '';

    ['global', 'ai', 'poll'].forEach(function (k) {
      var btn = document.getElementById('plc-tab-' + k);
      if (btn) {
        btn.classList.toggle('is-active', k === key);
        btn.setAttribute('aria-selected', k === key ? 'true' : 'false');
      }
    });

    var width = 720, height = 250, left = 56, right = 24, top = 24, bottom = 42;
    var plotW = width - left - right, plotH = height - top - bottom;
    var svg = svgNode('svg', { viewBox: '0 0 ' + width + ' ' + height });

    data.ticks.forEach(function (tick) {
      var y = top + plotH - (tick / data.max) * plotH;
      svg.appendChild(svgNode('line', {
        x1: left, y1: y, x2: width - right, y2: y,
        stroke: 'currentColor', 'stroke-opacity': '0.16', 'stroke-width': '1'
      }));
      svg.appendChild(svgNode('text', {
        x: left - 10, y: y + 4, 'text-anchor': 'end',
        fill: 'currentColor', 'fill-opacity': '0.65', 'font-size': '11',
        'font-family': 'ui-monospace, SFMono-Regular, Menlo, monospace'
      }, String(tick)));
    });

    var slot = plotW / data.values.length;
    var barW = Math.min(110, slot * 0.46);
    data.values.forEach(function (d, i) {
      var h = (d.value / data.max) * plotH;
      var x = left + slot * i + (slot - barW) / 2;
      var y = top + plotH - h;
      var g = svgNode('g', { style: 'cursor:pointer', tabindex: '0' });
      var rect = svgNode('rect', {
        x: x, y: y, width: barW, height: h, rx: '5',
        fill: d.col, 'fill-opacity': '0.88'
      });
      g.appendChild(rect);
      g.appendChild(svgNode('text', {
        x: x + barW / 2, y: y - 9, 'text-anchor': 'middle',
        fill: 'currentColor', 'font-size': '13', 'font-weight': '700',
        'font-family': 'ui-monospace, SFMono-Regular, Menlo, monospace'
      }, d.value + data.suffix));
      g.appendChild(svgNode('text', {
        x: x + barW / 2, y: height - 14, 'text-anchor': 'middle',
        fill: 'currentColor', 'fill-opacity': '0.78', 'font-size': '12',
        'font-family': 'ui-monospace, SFMono-Regular, Menlo, monospace'
      }, d.label));

      function showDetail() {
        if (readout) readout.textContent = d.detail;
      }
      g.addEventListener('mouseenter', showDetail);
      g.addEventListener('focus', showDetail);
      g.addEventListener('click', showDetail);
      svg.appendChild(g);
    });

    stage.appendChild(svg);
  }

  function initPipeline() {
    var cur = 0;
    var btns = document.querySelectorAll('[data-plc-step]');
    var tEl = document.getElementById('plc-step-title');
    var bEl = document.getElementById('plc-step-badge');
    var pEl = document.getElementById('plc-step-body');
    if (!btns.length || !tEl) return;

    function selectStep(idx) {
      cur = ((idx % PIPELINE_STEPS.length) + PIPELINE_STEPS.length) % PIPELINE_STEPS.length;
      var st = PIPELINE_STEPS[cur];
      tEl.textContent = st.title;
      if (bEl) {
        bEl.textContent = st.badge;
        bEl.className = st.plan ? 'plc-pill plc-pill-plan' : 'plc-pill plc-pill-ok';
      }
      if (pEl) pEl.textContent = st.body;
      btns.forEach(function (btn) {
        var isOn = Number(btn.getAttribute('data-plc-step')) === cur;
        btn.classList.toggle('is-active', isOn);
        btn.setAttribute('aria-selected', isOn ? 'true' : 'false');
      });
    }

    btns.forEach(function (btn) {
      btn.addEventListener('click', function () {
        selectStep(Number(btn.getAttribute('data-plc-step')));
      });
    });
    var nextBtn = document.getElementById('plc-step-next');
    if (nextBtn) nextBtn.addEventListener('click', function () { selectStep(cur + 1); });
    var resetBtn = document.getElementById('plc-step-reset');
    if (resetBtn) resetBtn.addEventListener('click', function () { selectStep(0); });
    selectStep(0);
  }

  window.addEventListener('DOMContentLoaded', function () {
    ['global', 'ai', 'poll'].forEach(function (k) {
      var btn = document.getElementById('plc-tab-' + k);
      if (btn) btn.addEventListener('click', function () { renderChart(k); });
    });
    renderChart('global');
    initPipeline();
  });
})();
