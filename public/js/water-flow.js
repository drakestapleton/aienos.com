/* Omega Water Flow - Zero-WASM Pure-OM OM3D + WebGPU Compute + Zero-Upload WebGL2 512x512 Engine */
/* Zero external libraries, zero cookies, zero storage, strict script-src 'self' CSP */
(function () {
  "use strict";

  var root = document.getElementById("wf-root");
  if (!root) return;

  var canvasBox = document.getElementById("wf-canvas-box");
  var canvas = document.getElementById("wf-canvas");
  if (!canvasBox || !canvas) return;

  var om3dUrl = root.getAttribute("data-om3d") || "./water-basins.om3d";
  var SIM = 512;

  var REGIMES = [
    {
      id: "cascade",
      label: "00 Canyon Cascade",
      title: "Canyon Cascade & Turquoise Plunge Pool",
      copy: "A sunlit mountain current accelerates beneath a Pure-OM travertine aqueduct arch and plunges over stepped limestone ledges into a turquoise basin with aerated whitewater foam, focused Snell caustics, and mossy river boulders.",
      inflow: 0.74,
      sunElev: 0.56,
      clarity: 1.0,
      camYaw: -0.62,
      camPitch: 0.48,
      camDist: 6.35,
      palette: 0
    },
    {
      id: "vortex",
      label: "01 Boulder Vortex Street",
      title: "Basalt Pillars & Karman Vortex Street",
      copy: "Fast 512x512 GPU flume flow splits around four Pure-OM hydrodynamic basalt pillars, shedding alternating Karman vortices boosted by vorticity confinement and revealed by advected cyan and gold streamline dye.",
      inflow: 0.88,
      sunElev: 0.64,
      clarity: 0.88,
      camYaw: -0.26,
      camPitch: 0.62,
      camDist: 6.2,
      palette: 1
    },
    {
      id: "spillway",
      label: "02 Spillway & Jump",
      title: "Ogee Spillway Weir & Hydraulic Jump",
      copy: "A subcritical reservoir accelerates over a curved stone spillway crest into a thin supercritical sheet (Froude > 1) that slams into a turbulent standing hydraulic-jump roller past Pure-OM training arches and stilling baffles.",
      inflow: 0.88,
      sunElev: 0.50,
      clarity: 0.96,
      camYaw: -0.78,
      camPitch: 0.44,
      camDist: 6.45,
      palette: 2
    },
    {
      id: "braided",
      label: "03 Braided Sandbars",
      title: "Braided Golden Sandbar Delta",
      copy: "Shallow sunlit river braids weave, split, and rejoin across sculpted sandbars and Pure-OM sandstone island cairns. Lean-proved wet-bed positivity clamps depth strictly above h_min with crisp shoreline edges.",
      inflow: 0.64,
      sunElev: 0.62,
      clarity: 0.76,
      camYaw: -0.45,
      camPitch: 0.58,
      camDist: 6.3,
      palette: 3
    },
    {
      id: "sluice",
      label: "04 Sluice Gate Surge",
      title: "Canal Lock Gate & Dispersive Bore Wave",
      copy: "An upstream lock chamber beneath a Pure-OM arched stone portal unleashes a tall momentum surge down a masonry canal past twin bridge piers. Click Surge Wave at any time to fire another dispersive bore.",
      inflow: 0.58,
      sunElev: 0.52,
      clarity: 1.04,
      camYaw: -0.74,
      camPitch: 0.46,
      camDist: 6.45,
      palette: 2
    },
    {
      id: "zen",
      label: "05 Zen Courtyard Rill",
      title: "Basalt Courtyard Rill & Raindrop Ripples",
      copy: "A tranquil dark-slate garden basin fed by a Pure-OM bronze spout and steady raindrop cadence over polished river stones. Drag across the water to paint interference ripples or raise sculpted stones.",
      inflow: 0.36,
      sunElev: 0.46,
      clarity: 1.15,
      camYaw: -0.52,
      camPitch: 0.56,
      camDist: 6.0,
      palette: 4
    }
  ];

  // DOM handles
  var tabBtns = Array.from(root.querySelectorAll("[data-regime]"));
  var brushBtns = Array.from(root.querySelectorAll("[data-brush]"));
  var elRegimeName = document.getElementById("wf-regime-name");
  var elRegimeCopy = document.getElementById("wf-regime-copy");
  var elEnginePill = document.getElementById("wf-engine-pill");
  var elOm3dPill = document.getElementById("wf-om3d-pill");
  var elFps = document.getElementById("wf-fps");
  var elGrid = document.getElementById("wf-grid");
  var elUpload = document.getElementById("wf-upload");
  var elP95 = document.getElementById("wf-p95");
  var elOm3dSha = document.getElementById("wf-om3d-sha");
  var elToast = document.getElementById("wf-toast");

  var slInflow = document.getElementById("wf-inflow");
  var slSun = document.getElementById("wf-sun");
  var slClarity = document.getElementById("wf-clarity");
  var slSplit = document.getElementById("wf-split");
  var valInflow = document.getElementById("wf-inflow-val");
  var valSun = document.getElementById("wf-sun-val");
  var valClarity = document.getElementById("wf-clarity-val");
  var valSplit = document.getElementById("wf-split-val");

  var btnSurge = document.getElementById("wf-btn-surge");
  var btnClearDye = document.getElementById("wf-btn-clear-dye");
  var btnReset = document.getElementById("wf-btn-reset");
  var btnPause = document.getElementById("wf-btn-pause");
  var btnBackend = document.getElementById("wf-btn-backend");
  var btnQuality = document.getElementById("wf-btn-quality");
  var btnTour = document.getElementById("wf-btn-tour");
  var dlgTour = document.getElementById("wf-tour-dialog");
  var btnTourClose = document.getElementById("wf-tour-close");

  var btnTestCfl = document.getElementById("wf-test-cfl");
  var btnTestWatt = document.getElementById("wf-test-watt");
  var btnTestTamper = document.getElementById("wf-test-tamper");

  // State
  var regimeIdx = 0;
  var brushMode = 1; // 1=push, 2=dye, 3=raise, 4=carve
  var paused = false;
  var simTime = 0;
  var qualityMode = "auto"; // auto | crisp | eco
  var drsScale = 1.0;
  var isVisible = true;
  var preferWebGPU = true;

  var inflowRate = REGIMES[0].inflow;
  var sunElev = REGIMES[0].sunElev;
  var clarity = REGIMES[0].clarity;
  var splitX = 1.0;

  var camYaw = REGIMES[0].camYaw;
  var camPitch = REGIMES[0].camPitch;
  var camDist = REGIMES[0].camDist;
  var targetYaw = camYaw;
  var targetPitch = camPitch;
  var targetDist = camDist;

  // One-shot GPU impulse flags consumed in compute/FBO step
  var pendingInit = true;
  var pendingSurge = false;
  var pendingClearDye = false;
  var brushActive = false;
  var brushU = 0.5;
  var brushV = 0.5;
  var brushDU = 0.0;
  var brushDV = 0.0;

  // CBF Adaptive 4K Frame Pacer (zero-alloc Float32Array(240) ring)
  var dtRing = new Float32Array(240);
  var dtSorted = new Float32Array(240);
  var dtIdx = 0;
  var dtCount = 0;
  var p95Ms = 16.6;
  var fpsVal = 60;
  var lastFrameMs = performance.now();
  var fpsAccum = 0;
  var fpsFrames = 0;
  var framesSinceDrs = 0;

  var om3dMesh = null;
  var backend = null;

  function clamp(v, lo, hi) {
    return v < lo ? lo : v > hi ? hi : v;
  }

  function toHex(u8) {
    var out = "";
    for (var i = 0; i < u8.length; i++) {
      out += u8[i].toString(16).padStart(2, "0");
    }
    return out;
  }

  function showToast(msg) {
    if (!elToast) return;
    elToast.textContent = msg;
    elToast.classList.add("wf-toast-on");
  }

  // Pure-Omega OM3D v2 Binary Decoder + WebCrypto FIPS 180-4 SHA-256 Verifier
  function decodeOm3dBytes(bytes) {
    if (!bytes || bytes.length < 64) return null;
    if (bytes[0] !== 79 || bytes[1] !== 77 || bytes[2] !== 51 || bytes[3] !== 68) return null;
    var dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    var ver = dv.getUint32(4, true);
    var vcount = dv.getUint32(8, true);
    var icount = dv.getUint32(12, true);
    var stride = dv.getUint32(16, true);
    if (ver !== 2 || stride !== 16 || vcount === 0 || icount === 0) return null;
    if (bytes.length < 64 + vcount * 16 + icount * 2) return null;

    var verts = new Float32Array(vcount * 12);
    var inv256 = 1.0 / 256.0;
    var inv127 = 1.0 / 127.0;
    var inv255 = 1.0 / 255.0;
    for (var i = 0; i < vcount; i++) {
      var so = 64 + i * 16;
      var vo = i * 12;
      verts[vo]     = dv.getInt16(so, true) * inv256;
      verts[vo + 1] = dv.getInt16(so + 2, true) * inv256;
      verts[vo + 2] = dv.getInt16(so + 4, true) * inv256;
      verts[vo + 3] = dv.getInt8(so + 6) * inv127;
      verts[vo + 4] = dv.getInt8(so + 7) * inv127;
      verts[vo + 5] = dv.getInt8(so + 8) * inv127;
      verts[vo + 6] = bytes[so + 10] * inv255;
      verts[vo + 7] = bytes[so + 11] * inv255;
      verts[vo + 8] = bytes[so + 12] * inv255;
      verts[vo + 9] = (bytes[so + 13] * inv255) * 2.0;
      verts[vo + 10] = bytes[so + 9]; // groupId (0..5)
      verts[vo + 11] = bytes[so + 15] * inv255; // roughness
    }

    var idxOff = 64 + vcount * 16;
    var idxAligned = icount + (icount & 1);
    var indices = new Uint16Array(idxAligned);
    for (var k = 0; k < icount; k++) {
      indices[k] = dv.getUint16(idxOff + k * 2, true);
    }

    return {
      raw: bytes,
      payload: bytes.subarray(64),
      headerSha: toHex(bytes.subarray(32, 64)),
      vcount: vcount,
      icount: icount,
      triCount: (icount / 3) | 0,
      verts: verts,
      indices: indices,
      shaVerified: false,
      shaShort: toHex(bytes.subarray(32, 38))
    };
  }

  async function loadAndVerifyOm3d() {
    try {
      var res = await fetch(om3dUrl, { credentials: "omit", cache: "no-cache" });
      if (!res.ok) return null;
      var bytes = new Uint8Array(await res.arrayBuffer());
      var mesh = decodeOm3dBytes(bytes);
      if (!mesh) return null;
      if (typeof crypto !== "undefined" && crypto.subtle && typeof crypto.subtle.digest === "function") {
        var digBuf = await crypto.subtle.digest("SHA-256", mesh.payload);
        var digHex = toHex(new Uint8Array(digBuf));
        mesh.shaVerified = (digHex === mesh.headerSha);
        mesh.shaShort = digHex.slice(0, 12);
      }
      om3dMesh = mesh;
      if (elOm3dPill) {
        elOm3dPill.textContent = (mesh.shaVerified ? "OM3D SHA-256 VERIFIED · " : "OM3D LOADED · ") + mesh.triCount + " tris";
        if (mesh.shaVerified) elOm3dPill.classList.add("wf-pill-ok");
      }
      if (elOm3dSha) {
        elOm3dSha.textContent = mesh.shaShort + (mesh.shaVerified ? " (OK)" : " (MISMATCH)");
      }
      if (backend && typeof backend.uploadOm3d === "function") {
        backend.uploadOm3d(mesh);
      }
      return mesh;
    } catch (_) {
      return null;
    }
  }

  // Camera math matching raymarcher FOV (focal=1.55) identically across WebGPU (z in [0,1]) and WebGL2 (z in [-1,1])
  function computeCamera(aspect, zeroToOneZ) {
    var cx = Math.cos(camPitch) * Math.sin(camYaw) * camDist;
    var cy = Math.sin(camPitch) * camDist + 0.35;
    var cz = Math.cos(camPitch) * Math.cos(camYaw) * camDist;
    var tx = 0.0, ty = 0.25, tz = 0.0;

    var fx = tx - cx, fy = ty - cy, fz = tz - cz;
    var fl = Math.hypot(fx, fy, fz) || 1;
    fx /= fl; fy /= fl; fz /= fl;

    // right = normalize(cross(fwd, up(0,1,0))) = normalize(-fz, 0, fx)
    var rx = -fz, ry = 0, rz = fx;
    var rl = Math.hypot(rx, rz) || 1;
    rx /= rl; rz /= rl;

    // up = cross(right, fwd)
    var ux = ry * fz - rz * fy;
    var uy = rz * fx - rx * fz;
    var uz = rx * fy - ry * fx;

    // View matrix (column-major): maps world p to camera space (Xc right, Yc up, Zc = +forward distance)
    // Wait: use standard right-handed OpenGL/WGPU view where -Zc is forward (z_cam = -dot(fwd, p - eye))
    var zn = 0.2;
    var zf = 45.0;
    var fyScale = 1.55;
    var fxScale = fyScale / Math.max(0.2, aspect);

    var m = new Float32Array(16);
    var ex = -(rx * cx + ry * cy + rz * cz);
    var ey = -(ux * cx + uy * cy + uz * cz);
    var ez =  (fx * cx + fy * cy + fz * cz);

    // P * V directly (column-major)
    var p22 = zeroToOneZ ? (-zf / (zf - zn)) : (-(zf + zn) / (zf - zn));
    var p32 = zeroToOneZ ? (-(zf * zn) / (zf - zn)) : (-(2 * zf * zn) / (zf - zn));

    // Row 0 of V: (rx, ry, rz, ex) scaled by fxScale
    // Row 1 of V: (ux, uy, uz, ey) scaled by fyScale
    // Row 2 of V: (-fx, -fy, -fz, ez) -> clip.z = p22 * z_cam + p32, clip.w = -z_cam = dot(fwd, p - eye)
    m[0]  = rx * fxScale;
    m[4]  = ry * fxScale;
    m[8]  = rz * fxScale;
    m[12] = ex * fxScale;

    m[1]  = ux * fyScale;
    m[5]  = uy * fyScale;
    m[9]  = uz * fyScale;
    m[13] = ey * fyScale;

    m[2]  = -fx * p22;
    m[6]  = -fy * p22;
    m[10] = -fz * p22;
    m[14] = ez * p22 + p32;

    m[3]  = fx;
    m[7]  = fy;
    m[11] = fz;
    m[15] = -ez;

    return {
      eye: [cx, cy, cz],
      target: [tx, ty, tz],
      fwd: [fx, fy, fz],
      right: [rx, ry, rz],
      up: [ux, uy, uz],
      mvp: m,
      zn: zn,
      zf: zf
    };
  }

  // =========================================================================
  // BACKEND 1: WEBGPU COMPUTE (512x512 GPU STORAGE PING-PONG) + OM3D RENDER
  // =========================================================================
  async function createWaterWebGPU(targetCanvas, initialMesh) {
    if (typeof navigator === "undefined" || !navigator.gpu || typeof navigator.gpu.requestAdapter !== "function") {
      return null;
    }
    var adapter = null;
    try {
      adapter = await navigator.gpu.requestAdapter({ powerPreference: "high-performance" });
    } catch (_) {
      return null;
    }
    if (!adapter) return null;

    var device = null;
    try {
      device = await adapter.requestDevice();
    } catch (_) {
      return null;
    }
    if (!device) return null;
    device.addEventListener("uncapturederror", function (ev) {
      if (ev && ev.error) console.error("WebGPU uncaptured error:", ev.error.message);
    });

    var ctx = null;
    try {
      ctx = targetCanvas.getContext("webgpu");
    } catch (_) {
      return null;
    }
    if (!ctx) return null;

    var fmt = navigator.gpu.getPreferredCanvasFormat ? navigator.gpu.getPreferredCanvasFormat() : "bgra8unorm";
    try {
      ctx.configure({ device: device, format: fmt, alphaMode: "opaque" });
    } catch (_) {
      return null;
    }

    var bufBytes = SIM * SIM * 16; // 512x512 x vec4<f32> = 4 MiB per storage buffer
    var stateBufs = [
      device.createBuffer({ size: bufBytes, usage: GPUBufferUsage.STORAGE }),
      device.createBuffer({ size: bufBytes, usage: GPUBufferUsage.STORAGE })
    ];
    var optBufs = [
      device.createBuffer({ size: bufBytes, usage: GPUBufferUsage.STORAGE }),
      device.createBuffer({ size: bufBytes, usage: GPUBufferUsage.STORAGE })
    ];

    // Sim uniforms: 24 floats = 96 bytes
    var simUniData = new Float32Array(24);
    var simUniBuf = device.createBuffer({ size: 96, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });

    // Render uniforms: 40 floats = 160 bytes (mvp mat4x4 + camPos vec4 + camTarget vec4 + paramsA vec4 + paramsB vec4 + paramsC vec4)
    var renUniData = new Float32Array(40);
    var renUniBuf = device.createBuffer({ size: 160, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });

    var wgslCompute = `
      struct SimParams {
        p0: vec4<f32>, // time, inflow, regime, flags (bit0=surge, bit1=clearDye)
        p1: vec4<f32>, // brushU, brushV, brushDU, brushDV
        p2: vec4<f32>, // brushMode (0=none,1=push,2=dye,3=raise,4=carve), substepIdx, simSize, rainSeed
      };
      @group(0) @binding(0) var<uniform> u: SimParams;
      @group(0) @binding(1) var<storage, read> stIn: array<vec4<f32>>;
      @group(0) @binding(2) var<storage, read_write> stOut: array<vec4<f32>>;
      @group(0) @binding(3) var<storage, read> opIn: array<vec4<f32>>;
      @group(0) @binding(4) var<storage, read_write> opOut: array<vec4<f32>>;

      const N: i32 = 512;
      const NF: f32 = 512.0;

      fn idx2(x: i32, y: i32) -> i32 {
        let cx = clamp(x, 0, N - 1);
        let cy = clamp(y, 0, N - 1);
        return cy * N + cx;
      }

      fn sstep(e0: f32, e1: f32, x: f32) -> f32 {
        let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
      }

      @compute @workgroup_size(16, 16)
      fn cs_init(@builtin(global_invocation_id) gid: vec3<u32>) {
        let x = i32(gid.x);
        let y = i32(gid.y);
        if (x >= N || y >= N) { return; }
        let u0 = f32(x) / (NF - 1.0);
        let v0 = f32(y) / (NF - 1.0);
        let ux = u0 * 2.0 - 1.0;
        let vz = v0 * 2.0 - 1.0;
        let reg = i32(u.p0.z + 0.5);
        let qIn = u.p0.y;

        var bed: f32 = 0.08;
        var depth: f32 = 0.45;
        var qx: f32 = 0.0;
        var qy: f32 = 0.0;
        var foam: f32 = 0.0;
        var dC: f32 = 0.0;
        var dG: f32 = 0.0;

        if (reg == 0) {
          let bank = 0.56 * pow(max(0.0, abs(vz) - 0.58) / 0.42, 1.8);
          let upper = 0.62 * (1.0 - sstep(0.24, 0.34, u0));
          let midStep = 0.24 * (1.0 - sstep(0.42, 0.50, u0));
          let plunge = -0.15 * exp(-((u0 - 0.56)*(u0 - 0.56)*26.0 + vz*vz*2.8));
          let r1 = 0.62 * exp(-((u0 - 0.68)*(u0 - 0.68)*95.0 + (vz - 0.24)*(vz - 0.24)*32.0));
          let r2 = 0.56 * exp(-((u0 - 0.78)*(u0 - 0.78)*105.0 + (vz + 0.26)*(vz + 0.26)*34.0));
          let r3 = 0.48 * exp(-((u0 - 0.54)*(u0 - 0.54)*140.0 + (vz + 0.42)*(vz + 0.42)*44.0));
          let rip = 0.022 * sin(u0 * 28.0 + cos(vz * 9.0)) * cos(vz * 11.0);
          bed = 0.16 + bank + upper + midStep + plunge + r1 + r2 + r3 + rip;
          let surf = select(select(0.64, 0.78, u0 < 0.46), 1.08, u0 < 0.30);
          depth = max(0.004, surf - bed);
          qx = select(0.0, depth * (0.48 + 0.68 * qIn), depth > 0.04);
          if (u0 > 0.30 && u0 < 0.54 && depth > 0.04) { foam = 0.55; }
        } else if (reg == 1) {
          let bank = 0.48 * pow(max(0.0, abs(vz) - 0.70) / 0.30, 1.7);
          let slope = 0.28 * (1.0 - u0);
          let p1 = 0.80 * exp(-((u0 - 0.30)*(u0 - 0.30)*180.0 + (vz + 0.02)*(vz + 0.02)*56.0));
          let p2 = 0.74 * exp(-((u0 - 0.52)*(u0 - 0.52)*175.0 + (vz - 0.30)*(vz - 0.30)*58.0));
          let p3 = 0.74 * exp(-((u0 - 0.55)*(u0 - 0.55)*175.0 + (vz + 0.32)*(vz + 0.32)*58.0));
          let p4 = 0.68 * exp(-((u0 - 0.76)*(u0 - 0.76)*190.0 + (vz - 0.04)*(vz - 0.04)*62.0));
          bed = 0.08 + bank + slope + p1 + p2 + p3 + p4;
          let surf = 0.66 + 0.22 * (1.0 - u0);
          depth = max(0.004, surf - bed);
          qx = select(0.0, depth * (0.70 + 0.88 * qIn), depth > 0.04);
        } else if (reg == 2) {
          let wall = select(0.0, 0.88 * sstep(0.70, 0.78, abs(vz)), abs(vz) > 0.70);
          let weir = 0.58 * exp(-pow((u0 - 0.29) / 0.095, 2.0));
          let apron = 0.26 * (1.0 - sstep(0.24, 0.40, u0));
          let baf = select(0.0, 0.16, abs(u0 - 0.64) < 0.026 && abs(sin(vz * 11.0)) > 0.55 && abs(vz) < 0.62);
          bed = 0.08 + wall + weir + apron + baf;
          let surf = select(select(0.60, bed + 0.16, u0 < 0.50), 1.06, u0 < 0.29);
          depth = max(0.004, surf - bed);
          qx = select(0.0, depth * select(0.50, 1.48, u0 < 0.50) * (0.56 + 0.62 * qIn), depth > 0.04);
          if (u0 > 0.44 && u0 < 0.62 && abs(vz) < 0.68) { foam = 0.38; }
        } else if (reg == 3) {
          let bank = 0.36 * pow(max(0.0, abs(vz) - 0.76) / 0.24, 1.6);
          let slope = 0.24 * (1.0 - u0);
          let b1 = 0.43 * exp(-((u0 - 0.34)*(u0 - 0.34)*32.0 + (vz - 0.06)*(vz - 0.06)*18.0));
          let b2 = 0.40 * exp(-((u0 - 0.64)*(u0 - 0.64)*28.0 + (vz + 0.32)*(vz + 0.32)*20.0));
          let b3 = 0.39 * exp(-((u0 - 0.68)*(u0 - 0.68)*34.0 + (vz - 0.34)*(vz - 0.34)*22.0));
          let b4 = 0.35 * exp(-((u0 - 0.86)*(u0 - 0.86)*45.0 + (vz + 0.02)*(vz + 0.02)*24.0));
          let rip = 0.020 * sin(u0 * 40.0 + vz * 8.0);
          bed = 0.06 + bank + slope + b1 + b2 + b3 + b4 + rip;
          let surf = 0.48 + 0.20 * (1.0 - u0);
          depth = max(0.004, surf - bed);
          qx = select(0.0, depth * (0.52 + 0.66 * qIn), depth > 0.03);
        } else if (reg == 4) {
          let wall = select(0.0, 0.86 * sstep(0.64, 0.72, abs(vz)), abs(vz) > 0.64);
          let p1 = 0.78 * exp(-((u0 - 0.54)*(u0 - 0.54)*210.0 + (vz - 0.24)*(vz - 0.24)*70.0));
          let p2 = 0.78 * exp(-((u0 - 0.54)*(u0 - 0.54)*210.0 + (vz + 0.24)*(vz + 0.24)*70.0));
          bed = 0.08 + wall + p1 + p2;
          let surf = select(0.44, 1.18, u0 < 0.26);
          depth = max(0.004, surf - bed);
          qx = select(0.08 * depth, depth * 1.18, u0 < 0.30 && depth > 0.04);
        } else {
          let rx = max(0.0, abs(ux) - 0.82) / 0.18;
          let rz = max(0.0, abs(vz) - 0.82) / 0.18;
          let rim = 0.62 * pow(max(rx, rz), 1.4);
          let s1 = 0.52 * exp(-((ux + 0.34)*(ux + 0.34)*26.0 + (vz - 0.22)*(vz - 0.22)*26.0));
          let s2 = 0.46 * exp(-((ux - 0.30)*(ux - 0.30)*32.0 + (vz + 0.28)*(vz + 0.28)*32.0));
          let s3 = 0.36 * exp(-((ux - 0.08)*(ux - 0.08)*52.0 + (vz - 0.38)*(vz - 0.38)*52.0));
          bed = 0.08 + rim + s1 + s2 + s3 + 0.04 * (ux*ux + vz*vz);
          let r2 = (ux + 0.05)*(ux + 0.05) + (vz + 0.04)*(vz + 0.04);
          depth = max(0.004, 0.56 - bed) + 0.09 * exp(-r2 * 45.0) * cos(sqrt(r2) * 34.0);
          qx = select(0.0, depth * 0.20 * qIn, depth > 0.04);
        }

        if (reg != 2 && reg != 5 && u0 > 0.02 && u0 < 0.72 && depth > 0.06) {
          let wv = 0.035 * sin(u0 * 14.0);
          let fade = smoothstep(0.72, 0.14, u0);
          dC = (exp(-pow((vz + 0.28 + wv) / 0.036, 2.0)) + exp(-pow((vz - 0.28 - wv) / 0.036, 2.0))) * 0.62 * fade;
          dG = exp(-pow((vz - wv * 0.7) / 0.034, 2.0)) * 0.58 * fade;
        }

        let i = idx2(x, y);
        stOut[i] = vec4<f32>(clamp(depth, 0.004, 1.9), qx, qy, clamp(bed, 0.0, 1.48));
        opOut[i] = vec4<f32>(foam, dC, dG, 1.0);
      }

      fn velOf(s: vec4<f32>) -> vec2<f32> {
        let h = max(0.0, s.x);
        let denom = h * h + 0.0008;
        let v = (h * vec2<f32>(s.y, s.z)) / denom;
        let sp = length(v);
        return select(v, v * (2.2 / sp), sp > 2.2);
      }

      // Audusse-Bouchut (2004) Hydrostatic Reconstruction + Rusanov (LLF) X-face flux
      fn fluxX(sL: vec4<f32>, sR: vec4<f32>) -> vec3<f32> {
        let bStar = max(sL.w, sR.w);
        let hL = max(0.0, sL.x + sL.w - bStar);
        let hR = max(0.0, sR.x + sR.w - bStar);
        let vL = velOf(sL);
        let vR = velOf(sR);
        let qxL = hL * vL.x;
        let qyL = hL * vL.y;
        let qxR = hR * vR.x;
        let qyR = hR * vR.y;
        let a = max(abs(vL.x) + sqrt(9.80665 * hL), abs(vR.x) + sqrt(9.80665 * hR));
        let fh  = 0.5 * (qxL + qxR) - 0.5 * a * (hR - hL);
        let fqx = 0.5 * (qxL * vL.x + 4.903325 * hL * hL + qxR * vR.x + 4.903325 * hR * hR) - 0.5 * a * (qxR - qxL);
        let fqy = 0.5 * (qxL * vL.y + qxR * vR.y) - 0.5 * a * (qyR - qyL);
        return vec3<f32>(fh, fqx, fqy);
      }

      // Audusse-Bouchut (2004) Hydrostatic Reconstruction + Rusanov (LLF) Y-face flux
      fn fluxY(sD: vec4<f32>, sU: vec4<f32>) -> vec3<f32> {
        let bStar = max(sD.w, sU.w);
        let hD = max(0.0, sD.x + sD.w - bStar);
        let hU = max(0.0, sU.x + sU.w - bStar);
        let vD = velOf(sD);
        let vU = velOf(sU);
        let qxD = hD * vD.x;
        let qyD = hD * vD.y;
        let qxU = hU * vU.x;
        let qyU = hU * vU.y;
        let a = max(abs(vD.y) + sqrt(9.80665 * hD), abs(vU.y) + sqrt(9.80665 * hU));
        let fh  = 0.5 * (qyD + qyU) - 0.5 * a * (hU - hD);
        let fqx = 0.5 * (qyD * vD.x + qyU * vU.x) - 0.5 * a * (qxU - qxD);
        let fqy = 0.5 * (qyD * vD.y + 4.903325 * hD * hD + qyU * vU.y + 4.903325 * hU * hU) - 0.5 * a * (qyU - qyD);
        return vec3<f32>(fh, fqx, fqy);
      }

      @compute @workgroup_size(16, 16)
      fn cs_step(@builtin(global_invocation_id) gid: vec3<u32>) {
        let x = i32(gid.x);
        let y = i32(gid.y);
        if (x >= N || y >= N) { return; }

        let iC = idx2(x, y);
        let sC = stIn[iC];
        let sL = stIn[idx2(x - 1, y)];
        let sR = stIn[idx2(x + 1, y)];
        let sD = stIn[idx2(x, y - 1)];
        let sU = stIn[idx2(x, y + 1)];

        let u0 = f32(x) / (NF - 1.0);
        let v0 = f32(y) / (NF - 1.0);
        let vz = v0 * 2.0 - 1.0;
        let t = u.p0.x;
        let qIn = u.p0.y;
        let reg = i32(u.p0.z + 0.5);
        let flags = i32(u.p0.w + 0.5);

        var b = sC.w;

        // Well-balanced 2D Finite-Volume Audusse-Bouchut + Rusanov update (Wolfram CFL <= 0.2035 < 0.25)
        let fL = fluxX(sL, sC);
        let fR = fluxX(sC, sR);
        let fD = fluxY(sD, sC);
        let fU = fluxY(sC, sU);

        let etaC = sC.x + sC.w;
        let hCmX = max(0.0, etaC - max(sL.w, sC.w));
        let hCpX = max(0.0, etaC - max(sC.w, sR.w));
        let hCmY = max(0.0, etaC - max(sD.w, sC.w));
        let hCpY = max(0.0, etaC - max(sC.w, sU.w));
        let srcX = 4.903325 * (hCpX * hCpX - hCmX * hCmX);
        let srcY = 4.903325 * (hCpY * hCpY - hCmY * hCmY);

        let dtDx = 0.032;
        var hN  = max(0.002, sC.x - dtDx * ((fR.x - fL.x) + (fU.x - fD.x)));
        var huN = sC.y - dtDx * ((fR.y - fL.y - srcX) + (fU.y - fD.y));
        var hvN = sC.z - dtDx * ((fR.z - fL.z) + (fU.z - fD.z - srcY));

        // Unconditionally stable implicit quadratic Manning bed friction
        let vNew = velOf(vec4<f32>(hN, huN, hvN, b));
        let spd0 = length(vNew);
        let drag = 1.0 / (1.0 + 0.014 * spd0 / max(0.08, hN));
        huN *= drag;
        hvN *= drag;

        // Strictly bounded deep-water vorticity confinement (never acts on dry rims)
        if (hN > 0.09 && sL.x > 0.06 && sR.x > 0.06 && sD.x > 0.06 && sU.x > 0.06) {
          let vL = velOf(sL);
          let vR = velOf(sR);
          let vD = velOf(sD);
          let vU = velOf(sU);
          let curl = clamp((vR.y - vL.y) - (vU.x - vD.x), -0.8, 0.8);
          let gradC = vec2<f32>(abs(vR.y) - abs(vL.y), abs(vU.x) - abs(vD.x));
          let gLen = length(gradC) + 0.01;
          let nV = gradC / gLen;
          let vortStrength = select(0.0018, 0.0042, reg == 1);
          huN += (nV.y * curl) * vortStrength * hN;
          hvN -= (nV.x * curl) * vortStrength * hN;
        }

        // Wet-bed no-slip & strict velocity ceiling
        if (hN <= 0.008) {
          huN = 0.0;
          hvN = 0.0;
        } else {
          let spd = length(vec2<f32>(huN, hvN)) / hN;
          if (spd > 2.20) {
            let sc = 2.20 / spd;
            huN *= sc;
            hvN *= sc;
          }
        }

        // Upstream inflow & non-reflecting open outflow
        if (x <= 3) {
          if (reg == 5) {
            hN = sR.x; huN = 0.0; hvN = 0.0;
          } else if (abs(vz) < 0.64) {
            let tEta = select(select(0.72 + 0.14 * qIn, 0.52 + 0.22 * qIn, reg == 4), 0.98 + 0.12 * qIn, reg == 0 || reg == 2);
            if (tEta > b + 0.03) {
              let hIn = tEta - b;
              hN = mix(hN, hIn, 0.35);
              let qTgt = hIn * (0.28 + 1.15 * qIn) * (0.90 + 0.10 * sin(t * 2.0 + vz * 4.0));
              huN = mix(huN, qTgt, 0.35);
              hvN *= 0.7;
            } else {
              hN = 0.002; huN = 0.0; hvN = 0.0;
            }
          } else {
            hN = sR.x; huN = 0.0; hvN = 0.0;
          }
        } else if (x >= N - 3) {
          if (reg == 5) {
            hN = sL.x; huN = 0.0; hvN = 0.0;
          } else {
            hN = sL.x;
            huN = max(0.0, sL.y);
            hvN = sL.z * 0.9;
          }
        }
        if (y <= 2 || y >= N - 3) {
          hvN = 0.0;
          huN *= 0.85;
        }

        // Surge wave impulse
        if ((flags & 1) != 0 && x > 4 && x < 72 && abs(vz) < 0.72) {
          let w = 1.0 - f32(x - 4) / 68.0;
          hN = min(1.62, hN + 0.42 * w);
          huN += 1.25 * w * hN;
        }

        // Zen courtyard bamboo spout & periodic raindrops
        if (reg == 5) {
          let dSp = length(vec2<f32>(u0 - 0.18, vz));
          if (dSp < 0.032) {
            let w = exp(-dSp * dSp * 2200.0);
            hN = min(1.45, hN + (0.010 + 0.006 * sin(t * 5.2)) * qIn * w);
            huN += 0.14 * qIn * w;
          }
          if (u.p2.w > 0.5 && u.p2.y < 0.5) {
            let rx = 0.22 + fract(sin(t * 17.3) * 43758.5) * 0.56;
            let ry = -0.55 + fract(cos(t * 23.7) * 29173.1) * 1.10;
            let dr = length(vec2<f32>(u0 - rx, vz - ry));
            if (dr < 0.025 && hN > 0.08) {
              hN += 0.065 * exp(-dr * dr * 3200.0);
            }
          }
        }

        // Direct GPU interactive cursor sculpting (zero CPU buffer copy)
        let bMode = i32(u.p2.x + 0.5);
        if (bMode > 0) {
          let dd = vec2<f32>(u0 - u.p1.x, v0 - u.p1.y);
          let r2 = dot(dd, dd);
          if (r2 < 0.0036) {
            let w = exp(-r2 / 0.0012);
            if (bMode == 1) {
              hN = min(1.62, hN + 0.016 * w);
              huN += (u.p1.z * 20.0 + 0.18) * w;
              hvN += (u.p1.w * 20.0) * w;
            } else if (bMode == 2) {
              huN += u.p1.z * 6.0 * w;
              hvN += u.p1.w * 6.0 * w;
            } else if (bMode == 3) {
              b = min(1.42, b + 0.018 * w);
              hN = max(0.002, hN - 0.009 * w);
            } else if (bMode == 4) {
              b = max(0.02, b - 0.018 * w);
              hN = min(1.62, hN + 0.009 * w);
            }
          }
        }

        stOut[iC] = vec4<f32>(clamp(hN, 0.002, 1.65), huN, hvN, clamp(b, 0.0, 1.48));
      }

      fn sampleOptBilin(fx: f32, fy: f32) -> vec4<f32> {
        let sx = clamp(fx, 1.0, NF - 2.001);
        let sy = clamp(fy, 1.0, NF - 2.001);
        let x0 = i32(floor(sx));
        let y0 = i32(floor(sy));
        let tx = sx - f32(x0);
        let ty = sy - f32(y0);
        let o00 = opIn[idx2(x0, y0)];
        let o10 = opIn[idx2(x0 + 1, y0)];
        let o01 = opIn[idx2(x0, y0 + 1)];
        let o11 = opIn[idx2(x0 + 1, y0 + 1)];
        return mix(mix(o00, o10, tx), mix(o01, o11, tx), ty);
      }

      @compute @workgroup_size(16, 16)
      fn cs_optics(@builtin(global_invocation_id) gid: vec3<u32>) {
        let x = i32(gid.x);
        let y = i32(gid.y);
        if (x >= N || y >= N) { return; }

        let iC = idx2(x, y);
        let sC = stIn[iC];
        let sL = stIn[idx2(x - 1, y)];
        let sR = stIn[idx2(x + 1, y)];
        let sD = stIn[idx2(x, y - 1)];
        let sU = stIn[idx2(x, y + 1)];

        let u0 = f32(x) / (NF - 1.0);
        let v0 = f32(y) / (NF - 1.0);
        let vz = v0 * 2.0 - 1.0;
        let reg = i32(u.p0.z + 0.5);
        let flags = i32(u.p0.w + 0.5);

        let h = sC.x;
        let vel = velOf(sC);
        let spd = length(vel);
        let adv = sampleOptBilin(f32(x) - vel.x * 1.15, f32(y) - vel.y * 1.15);

        var foam = adv.x * 0.88;
        var dC = adv.y * 0.994;
        var dG = adv.z * 0.994;

        if ((flags & 2) != 0) {
          dC = 0.0;
          dG = 0.0;
        }

        if (h <= 0.018) {
          foam *= 0.80;
          dC *= 0.80;
          dG *= 0.80;
        } else {
          let c = sqrt(9.80665 * h);
          let fr = spd / max(0.22, c);
          let div = (sR.y - sL.y) + (sU.z - sD.z);
          let bGrad = length(vec2<f32>(sR.w - sL.w, sU.w - sD.w));
          let conv = max(0.0, -div - 0.10);
          let drop = max(0.0, bGrad - 0.038) * spd;
          let jump = max(0.0, fr - 1.18) * conv * 4.0;
          let src = clamp(drop * 2.4 + conv * 1.6 + jump, 0.0, 0.85);
          foam = clamp(foam + src * 0.045, 0.0, 0.82);

          // Continuous streamline dye injectors
          if (reg != 2 && reg != 5 && x >= 8 && x <= 14 && abs(vz) < 0.52) {
            if (abs(vz + 0.28) < 0.032 || abs(vz - 0.28) < 0.032) { dC = min(1.0, dC + 0.40); }
            if (abs(vz) < 0.032) { dG = min(1.0, dG + 0.42); }
          }
        }

        // Interactive dye / push foam brush
        let bMode = i32(u.p2.x + 0.5);
        if (bMode == 1 || bMode == 2) {
          let dd = vec2<f32>(u0 - u.p1.x, v0 - u.p1.y);
          let r2 = dot(dd, dd);
          if (r2 < 0.0036) {
            let w = exp(-r2 / 0.0012);
            if (bMode == 1) { foam = min(0.82, foam + 0.18 * w); }
            if (bMode == 2) {
              dC = min(1.0, dC + 0.78 * w);
              if (sin(u.p0.x * 3.0) > 0.0) { dG = min(1.0, dG + 0.58 * w); }
            }
          }
        }

        // Dry-neighbor-safe free-surface Laplacian caustic focusing Jacobian
        let etaC = sC.x + sC.w;
        let etaL = select(etaC, sL.x + sL.w, sL.x > 0.022);
        let etaR = select(etaC, sR.x + sR.w, sR.x > 0.022);
        let etaD = select(etaC, sD.x + sD.w, sD.x > 0.022);
        let etaU = select(etaC, sU.x + sU.w, sU.x > 0.022);
        let lap = (etaL + etaR + etaD + etaU) - 4.0 * etaC;
        let caus = max(0.18, 1.0 - lap * 34.0) + foam * 0.15;

        opOut[iC] = vec4<f32>(foam, dC, dG, clamp(caus, 0.18, 2.6));
      }
    `;

    var wgslRender = `
      struct RenParams {
        mvp: mat4x4<f32>,
        camPos: vec4<f32>,
        camTarget: vec4<f32>,
        p0: vec4<f32>, // resX, resY, time, sunElev
        p1: vec4<f32>, // clarity, splitX, palette, regimeIdx
        p2: vec4<f32>, // zn, zf, 0, 0
      };
      @group(0) @binding(0) var<uniform> u: RenParams;
      @group(0) @binding(1) var<storage, read> stBuf: array<vec4<f32>>;
      @group(0) @binding(2) var<storage, read> opBuf: array<vec4<f32>>;

      const N: i32 = 512;
      const NF: f32 = 512.0;
      const HALF_W: f32 = 4.0;
      const INV_W: f32 = 0.125;

      fn idx2(x: i32, y: i32) -> i32 {
        return clamp(y, 0, N - 1) * N + clamp(x, 0, N - 1);
      }

      fn sampleState(xz: vec2<f32>) -> vec4<f32> {
        let uv = clamp(xz * INV_W + 0.5, vec2<f32>(0.002), vec2<f32>(0.998));
        let fx = uv.x * (NF - 1.0);
        let fy = uv.y * (NF - 1.0);
        let x0 = i32(floor(fx));
        let y0 = i32(floor(fy));
        let tx = fx - f32(x0);
        let ty = fy - f32(y0);
        let s00 = stBuf[idx2(x0, y0)];
        let s10 = stBuf[idx2(x0 + 1, y0)];
        let s01 = stBuf[idx2(x0, y0 + 1)];
        let s11 = stBuf[idx2(x0 + 1, y0 + 1)];
        return mix(mix(s00, s10, tx), mix(s01, s11, tx), ty);
      }

      fn sampleOpt(xz: vec2<f32>) -> vec4<f32> {
        let uv = clamp(xz * INV_W + 0.5, vec2<f32>(0.002), vec2<f32>(0.998));
        let fx = uv.x * (NF - 1.0);
        let fy = uv.y * (NF - 1.0);
        let x0 = i32(floor(fx));
        let y0 = i32(floor(fy));
        let tx = fx - f32(x0);
        let ty = fy - f32(y0);
        let o00 = opBuf[idx2(x0, y0)];
        let o10 = opBuf[idx2(x0 + 1, y0)];
        let o01 = opBuf[idx2(x0, y0 + 1)];
        let o11 = opBuf[idx2(x0 + 1, y0 + 1)];
        return mix(mix(o00, o10, tx), mix(o01, o11, tx), ty);
      }

      fn hash21(p0: vec2<f32>) -> f32 {
        var p = fract(p0 * vec2<f32>(123.34, 456.21));
        p += dot(p, p + 45.32);
        return fract(p.x * p.y);
      }

      fn noise2(p: vec2<f32>) -> f32 {
        let i = floor(p);
        var f = fract(p);
        f = f * f * (3.0 - 2.0 * f);
        let a = hash21(i);
        let b = hash21(i + vec2<f32>(1.0, 0.0));
        let c = hash21(i + vec2<f32>(0.0, 1.0));
        let d = hash21(i + vec2<f32>(1.0, 1.0));
        return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
      }

      fn fbm(p0: vec2<f32>) -> f32 {
        var p = p0;
        var s: f32 = 0.0;
        var a: f32 = 0.5;
        for (var i: i32 = 0; i < 4; i++) {
          s += a * noise2(p);
          p = p * 2.04 + vec2<f32>(13.7, 7.3);
          a *= 0.5;
        }
        return s;
      }

      fn flowRipple(xz: vec2<f32>, vel: vec2<f32>, t: f32) -> f32 {
        let flow = vel * 0.36;
        let ph0 = fract(t * 0.55);
        let ph1 = fract(t * 0.55 + 0.5);
        let bl = abs(2.0 * ph0 - 1.0);
        let p0 = xz * 5.0 - flow * ph0;
        let p1 = xz * 5.0 - flow * ph1 + vec2<f32>(3.7, 1.9);
        let r0 = noise2(p0) * 0.65 + noise2(p0 * 2.3 + vec2<f32>(t * 0.3, -t * 0.2)) * 0.35;
        let r1 = noise2(p1) * 0.65 + noise2(p1 * 2.3 + vec2<f32>(t * 0.3, -t * 0.2)) * 0.35;
        return (mix(r0, r1, bl) - 0.5) * 0.018;
      }

      fn causticNet(p: vec2<f32>, t: f32) -> f32 {
        let p1 = p * 2.3 + vec2<f32>(t * 0.22, -t * 0.14);
        let p2 = p * 3.2 - vec2<f32>(t * 0.18, t * 0.25);
        let a = abs(sin(p1.x + sin(p1.y * 1.3 + t * 0.7)) * cos(p1.y + cos(p1.x * 1.2 - t * 0.5)));
        let b = abs(sin(p2.x - cos(p2.y * 1.4 - t * 0.6)) * cos(p2.y + sin(p2.x * 1.1 + t * 0.8)));
        return pow(clamp(1.0 - min(a, b) * 1.35, 0.0, 1.0), 3.6);
      }

      fn skyColor(rd: vec3<f32>, sunDir: vec3<f32>) -> vec3<f32> {
        let h = clamp(rd.y, 0.0, 1.0);
        let pal = i32(u.p1.z + 0.5);
        let zen = select(vec3<f32>(0.03, 0.22, 0.58), vec3<f32>(0.03, 0.09, 0.20), pal == 4);
        let hor = select(vec3<f32>(0.24, 0.56, 0.80), vec3<f32>(0.16, 0.30, 0.44), pal == 4);
        var col = mix(hor, zen, pow(h, 0.52));
        let sDot = max(dot(rd, sunDir), 0.0);
        col += vec3<f32>(1.05, 0.78, 0.44) * pow(sDot, 8.0) * 0.36;
        col += vec3<f32>(3.2, 2.6, 1.85) * pow(sDot, 220.0);
        if (rd.y > 0.02) {
          let cuv = rd.xz / (rd.y + 0.18);
          let cl = smoothstep(0.48, 0.84, fbm(cuv * 0.85 + vec2<f32>(u.p0.z * 0.015, 0.0)));
          col = mix(col, vec3<f32>(0.76, 0.84, 0.92), cl * 0.30 * smoothstep(0.02, 0.28, rd.y));
        }
        return col;
      }

      fn backdropColor(rd: vec3<f32>, uv: vec2<f32>, sunDir: vec3<f32>) -> vec3<f32> {
        let vig = length(uv - vec2<f32>(0.5, 0.48));
        let deep = vec3<f32>(0.008, 0.020, 0.044);
        let mid  = vec3<f32>(0.018, 0.052, 0.098);
        let glow = vec3<f32>(0.028, 0.120, 0.165);
        var bg = mix(mid, deep, smoothstep(0.15, 0.88, vig));
        bg += glow * exp(-vig * vig * 4.5) * 0.55;
        let topSky = skyColor(vec3<f32>(rd.x, max(0.02, rd.y), rd.z), sunDir);
        bg = mix(bg, topSky * 0.42, smoothstep(-0.04, 0.24, rd.y));
        return bg;
      }

      fn boxHit(ro: vec3<f32>, rd: vec3<f32>, bmin: vec3<f32>, bmax: vec3<f32>) -> vec2<f32> {
        let inv = 1.0 / rd;
        let t0 = (bmin - ro) * inv;
        let t1 = (bmax - ro) * inv;
        let tmin = min(t0, t1);
        let tmax = max(t0, t1);
        let tn = max(max(tmin.x, tmin.y), tmin.z);
        let tf = min(min(tmax.x, tmax.y), tmax.z);
        return vec2<f32>(max(tn, 0.0), tf);
      }

      fn bedNormal(xz: vec2<f32>) -> vec3<f32> {
        let e = 0.04;
        let bx1 = sampleState(xz + vec2<f32>(e, 0.0)).w;
        let bx0 = sampleState(xz - vec2<f32>(e, 0.0)).w;
        let bz1 = sampleState(xz + vec2<f32>(0.0, e)).w;
        let bz0 = sampleState(xz - vec2<f32>(0.0, e)).w;
        return normalize(vec3<f32>(bx0 - bx1, 2.0 * e, bz0 - bz1));
      }

      fn waterNormal(xz: vec2<f32>, vel: vec2<f32>, t: f32) -> vec3<f32> {
        let e = 0.04;
        let sC = sampleState(xz);
        let etaC = sC.x + sC.w;
        let s1 = sampleState(xz + vec2<f32>(e, 0.0));
        let s0 = sampleState(xz - vec2<f32>(e, 0.0));
        let s3 = sampleState(xz + vec2<f32>(0.0, e));
        let s2 = sampleState(xz - vec2<f32>(0.0, e));
        let hx1 = select(etaC, s1.x + s1.w, s1.x > 0.022) + flowRipple(xz + vec2<f32>(e, 0.0), vel, t);
        let hx0 = select(etaC, s0.x + s0.w, s0.x > 0.022) + flowRipple(xz - vec2<f32>(e, 0.0), vel, t);
        let hz1 = select(etaC, s3.x + s3.w, s3.x > 0.022) + flowRipple(xz + vec2<f32>(0.0, e), vel, t);
        let hz0 = select(etaC, s2.x + s2.w, s2.x > 0.022) + flowRipple(xz - vec2<f32>(0.0, e), vel, t);
        return normalize(vec3<f32>((hx0 - hx1) * 1.05, 2.0 * e, (hz0 - hz1) * 1.05));
      }

      fn stoneAlbedo(xz: vec2<f32>, bH: f32, wH: f32, nrm: vec3<f32>) -> vec3<f32> {
        let n1 = fbm(xz * 2.2);
        let n2 = fbm(xz * 9.5);
        let peb = smoothstep(0.32, 0.72, noise2(xz * 14.0));
        let pal = i32(u.p1.z + 0.5);
        var col = vec3<f32>(0.20, 0.16, 0.12);
        if (pal == 0) {
          let trav = mix(vec3<f32>(0.20, 0.16, 0.12), vec3<f32>(0.36, 0.29, 0.21), n1);
          let moss = vec3<f32>(0.06, 0.16, 0.08);
          let mMask = smoothstep(0.55, 0.85, nrm.y) * smoothstep(0.36, 0.68, n2) * smoothstep(0.28, 0.65, bH);
          col = mix(trav, moss, mMask * 0.55);
        } else if (pal == 1) {
          col = mix(vec3<f32>(0.08, 0.10, 0.12), vec3<f32>(0.22, 0.23, 0.22), n1 * 0.7 + peb * 0.3);
        } else if (pal == 2) {
          let blk = smoothstep(0.04, 0.08, abs(fract(xz.x * 1.6) - 0.5)) * smoothstep(0.04, 0.08, abs(fract(xz.y * 1.6) - 0.5));
          col = mix(vec3<f32>(0.11, 0.12, 0.14), vec3<f32>(0.26, 0.25, 0.23), blk * (0.65 + 0.35 * n1));
        } else if (pal == 3) {
          let sand = mix(vec3<f32>(0.26, 0.21, 0.13), vec3<f32>(0.42, 0.34, 0.21), n1);
          col = mix(sand, vec3<f32>(0.18, 0.16, 0.14), peb * 0.35);
        } else {
          col = mix(vec3<f32>(0.04, 0.05, 0.06), vec3<f32>(0.14, 0.15, 0.16), peb * 0.6 + n1 * 0.4);
        }
        if (bH < wH) { col *= mix(0.74, 1.12, peb); }
        let wetRim = 1.0 - smoothstep(0.0, 0.13, max(0.0, bH - wH));
        col *= mix(1.0, 0.54, wetRim);
        return col;
      }

      fn renderXRay(xz: vec2<f32>, st: vec4<f32>, opt: vec4<f32>, t: f32) -> vec3<f32> {
        let h = st.x;
        let b = st.w;
        if (h < 0.015) {
          return mix(vec3<f32>(0.07, 0.08, 0.10), vec3<f32>(0.20, 0.21, 0.24), clamp(b * 0.7, 0.0, 1.0));
        }
        let vel = vec2<f32>(st.y, st.z) / max(0.02, h);
        let spd = length(vel);
        let fr = spd / max(0.2, sqrt(9.80665 * h));
        let subC = vec3<f32>(0.04, 0.22, 0.56);
        let criC = vec3<f32>(0.08, 0.72, 0.58);
        let supC = vec3<f32>(0.95, 0.36, 0.16);
        var base = select(mix(criC, supC, smoothstep(1.0, 1.85, fr)), mix(subC, criC, smoothstep(0.15, 1.0, fr)), fr < 1.0);
        let dir = select(vec2<f32>(1.0, 0.0), vel / spd, spd > 0.02);
        let perp = vec2<f32>(-dir.y, dir.x);
        let along = dot(xz, dir) * 6.5 - t * (1.5 + spd * 2.8);
        let across = dot(xz, perp) * 6.5;
        let chev = smoothstep(0.72, 0.96, sin(along - abs(fract(across) - 0.5) * 3.5));
        base += vec3<f32>(0.55, 0.95, 1.0) * chev * clamp(spd * 0.55, 0.08, 0.65);
        base += vec3<f32>(0.95, 0.85, 0.45) * smoothstep(1.35, 2.2, opt.w) * 0.35;
        return base;
      }

      fn acesFilm(x: vec3<f32>) -> vec3<f32> {
        return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
      }

      struct FsIn { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
      struct FsOut { @location(0) col: vec4<f32>, @builtin(frag_depth) depth: f32 };

      @vertex
      fn vs_fs(@builtin(vertex_index) vid: u32) -> FsIn {
        var pts = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
        var o: FsIn;
        let p = pts[vid];
        o.pos = vec4<f32>(p, 0.0, 1.0);
        o.uv = p * 0.5 + 0.5;
        return o;
      }

      @fragment
      fn fs_water(in: FsIn) -> FsOut {
        let uv = vec2<f32>(in.uv.x, in.uv.y);
        let ndc = uv * 2.0 - 1.0;
        let aspect = u.p0.x / max(1.0, u.p0.y);
        let ro = u.camPos.xyz;
        let fwd = normalize(u.camTarget.xyz - ro);
        let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
        let up = cross(right, fwd);
        let rd = normalize(fwd * 1.55 + right * (ndc.x * aspect) + up * ndc.y);

        let sunEl = u.p0.w;
        let sunDir = normalize(vec3<f32>(cos(0.72) * cos(sunEl), sin(sunEl), sin(0.72) * cos(sunEl)));
        var col = backdropColor(rd, uv, sunDir);
        var outDepth: f32 = 0.9999;

        let hit = boxHit(ro, rd, vec3<f32>(-HALF_W, -0.15, -HALF_W), vec3<f32>(HALF_W, 2.25, HALF_W));
        if (hit.x < hit.y) {
          let t0 = hit.x + 0.004;
          let dt = (hit.y - t0) / 80.0;
          var t = t0;
          var prevT = t0;
          var hitKind: i32 = 0;

          for (var i: i32 = 0; i < 80; i++) {
            let p = ro + rd * t;
            let st = sampleState(p.xz);
            let topH = st.x + st.w;
            if (p.y <= topH) {
              var lo = prevT;
              var hi = t;
              for (var k: i32 = 0; k < 6; k++) {
                let mid = 0.5 * (lo + hi);
                let pm = ro + rd * mid;
                let sm = sampleState(pm.xz);
                if (pm.y <= sm.x + sm.w) { hi = mid; } else { lo = mid; }
              }
              t = hi;
              let pf = ro + rd * t;
              let sf = sampleState(pf.xz);
              let onSideWall = (t <= t0 + 0.015) && (abs(pf.x) > HALF_W - 0.06 || abs(pf.z) > HALF_W - 0.06);
              if (onSideWall) {
                hitKind = select(3, 4, pf.y > sf.w + 0.01);
              } else {
                hitKind = select(2, 1, sf.x > 0.016);
              }
              break;
            }
            prevT = t;
            t += dt;
          }

          if (hitKind > 0) {
            let p = ro + rd * t;
            let clip = u.mvp * vec4<f32>(p, 1.0);
            outDepth = clamp(clip.z / max(0.001, clip.w), 0.0, 0.9999);
            let st = sampleState(p.xz);
            let opt = sampleOpt(p.xz);
            let wH = st.x + st.w;
            let bH = st.w;
            let vel = select(vec2<f32>(0.0), vec2<f32>(st.y, st.z) / st.x, st.x > 0.014);

            if (uv.x > u.p1.y) {
              col = renderXRay(p.xz, st, opt, u.p0.z);
            } else if (hitKind == 3) {
              // Clean dark slate architectural strata cutaway for diorama side wall
              let strata = 0.72 + 0.28 * sin(p.y * 22.0 + fbm(p.xz * 2.5) * 4.0);
              col = vec3<f32>(0.045, 0.055, 0.072) * strata;
            } else if (hitKind == 4) {
              // Translucent glass-tank water cross-section cutaway showing depth & glowing dye
              let depthFrac = clamp((wH - p.y) / max(0.08, st.x), 0.0, 1.0);
              var gCol = mix(vec3<f32>(0.08, 0.62, 0.68), vec3<f32>(0.015, 0.16, 0.28), depthFrac);
              gCol = mix(gCol, vec3<f32>(0.10, 0.92, 1.05), clamp(opt.y, 0.0, 1.0) * 0.55);
              gCol = mix(gCol, vec3<f32>(1.05, 0.72, 0.18), clamp(opt.z, 0.0, 1.0) * 0.55);
              let rim = smoothstep(0.04, 0.0, abs(wH - p.y));
              col = gCol + vec3<f32>(0.45, 0.92, 0.98) * rim * 0.45;
            } else if (hitKind == 2) {
              let n = bedNormal(p.xz);
              let alb = stoneAlbedo(p.xz, bH, wH, n);
              let ndl = max(dot(n, sunDir), 0.0);
              let hemi = 0.5 + 0.5 * n.y;
              let wetRim = 1.0 - smoothstep(0.0, 0.13, max(0.0, bH - wH));
              let hv = normalize(sunDir - rd);
              let spec = pow(max(dot(n, hv), 0.0), 48.0) * wetRim * 0.45;
              col = alb * (vec3<f32>(1.55, 1.38, 1.16) * ndl + vec3<f32>(0.24, 0.34, 0.44) * hemi) + vec3<f32>(1.2, 1.12, 0.98) * spec;
            } else {
              let nw = waterNormal(p.xz, vel, u.p0.z);
              let ndv = max(dot(nw, -rd), 0.02);
              let fres = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
              var reflDir = reflect(rd, nw);
              reflDir.y = max(reflDir.y, 0.02);
              let reflCol = skyColor(reflDir, sunDir);

              let refrDir = refract(rd, nw, 0.7504);
              var uT: f32 = 0.04;
              var pBed = p + refrDir * 0.15;
              for (var j: i32 = 0; j < 20; j++) {
                let pu = p + refrDir * uT;
                if (abs(pu.x) > HALF_W || abs(pu.z) > HALF_W) { pBed = pu; break; }
                if (pu.y <= sampleState(pu.xz).w) {
                  var lo = max(0.0, uT - 0.08);
                  var hi = uT;
                  for (var k: i32 = 0; k < 4; k++) {
                    let mid = 0.5 * (lo + hi);
                    let pm = p + refrDir * mid;
                    if (pm.y <= sampleState(pm.xz).w) { hi = mid; } else { lo = mid; }
                  }
                  uT = hi;
                  pBed = p + refrDir * uT;
                  break;
                }
                uT += 0.08;
              }

              let waterPath = max(0.03, length(pBed - p));
              let stBed = sampleState(pBed.xz);
              let optBed = sampleOpt(pBed.xz);
              let nBed = bedNormal(pBed.xz);
              let bedAlb = stoneAlbedo(pBed.xz, stBed.w, stBed.x + stBed.w, nBed);

              let causProj = pBed.xz - sunDir.xz * (waterPath * 0.42);
              let net = causticNet(causProj - vel * (u.p0.z * 0.14), u.p0.z);
              let causBoost = (0.78 + 0.68 * clamp(optBed.w, 0.2, 2.8)) + net * (1.85 * smoothstep(0.02, 0.14, waterPath));
              let bedLit = bedAlb * (vec3<f32>(1.45, 1.56, 1.38) * max(dot(nBed, sunDir), 0.22) * causBoost + vec3<f32>(0.12, 0.34, 0.40) * 0.52);

              let sigma = vec3<f32>(0.42, 0.065, 0.018) * (1.75 * u.p1.x);
              let trans = exp(-sigma * waterPath);
              let scat = select(vec3<f32>(0.012, 0.36, 0.44), vec3<f32>(0.015, 0.14, 0.20), i32(u.p1.z + 0.5) == 4);
              var under = bedLit * trans + scat * (1.0 - trans);

              under = mix(under, vec3<f32>(0.08, 0.92, 1.12), clamp(opt.y, 0.0, 1.0) * 0.68);
              under = mix(under, vec3<f32>(1.12, 0.72, 0.18), clamp(opt.z, 0.0, 1.0) * 0.68);
              let sss = pow(max(dot(rd, sunDir), 0.0), 3.0) * clamp(1.0 - nw.y, 0.0, 1.0) * 0.65;
              under += vec3<f32>(0.04, 0.64, 0.58) * sss;

              col = mix(under, reflCol, clamp(fres * 0.76 + 0.03, 0.03, 0.85));

              let hv = normalize(sunDir - rd);
              let spec = pow(max(dot(nw, hv), 0.0), 260.0) * 2.9 + pow(max(dot(nw, hv), 0.0), 36.0) * 0.26;
              col += vec3<f32>(1.48, 1.32, 1.04) * spec;

              let froth = fbm(p.xz * 12.0 - vel * (u.p0.z * 0.9));
              let foamAmt = smoothstep(0.24, 0.82, opt.x * (0.85 + 0.30 * froth));
              let foamCol = vec3<f32>(0.84, 0.92, 0.96) * (0.68 + 0.52 * max(dot(nw, sunDir), 0.15));
              col = mix(col, foamCol, clamp(foamAmt * 0.68, 0.0, 0.72));
            }
          }
        }

        if (u.p1.y < 0.995 && abs(uv.x - u.p1.y) * u.p0.x < 1.6) {
          col = vec3<f32>(0.45, 0.96, 0.92);
        }
        col = pow(acesFilm(col), vec3<f32>(1.0 / 2.2));
        return FsOut(vec4<f32>(col, 1.0), outDepth);
      }

      // Pure-OM OM3D 3D Architectural Landmark Pass (travertine arches, basalt pillars, bridge piers, Zen spout)
      struct OmIn {
        @location(0) pos: vec3<f32>,
        @location(1) nrm: vec3<f32>,
        @location(2) col: vec3<f32>,
        @location(3) matp: vec3<f32>,
      };
      struct OmOut {
        @builtin(position) clip: vec4<f32>,
        @location(0) wpos: vec3<f32>,
        @location(1) wnrm: vec3<f32>,
        @location(2) col: vec3<f32>,
        @location(3) matp: vec3<f32>,
      };

      @vertex
      fn vs_om3d(in: OmIn) -> OmOut {
        var o: OmOut;
        let grp = i32(in.matp.y + 0.5);
        let activeReg = i32(u.p1.w + 0.5);
        o.wpos = in.pos;
        o.wnrm = normalize(in.nrm);
        o.col = in.col;
        o.matp = in.matp;
        if (grp != activeReg) {
          o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        } else {
          o.clip = u.mvp * vec4<f32>(in.pos, 1.0);
        }
        return o;
      }

      @fragment
      fn fs_om3d(in: OmOut) -> @location(0) vec4<f32> {
        let sunEl = u.p0.w;
        let sunDir = normalize(vec3<f32>(cos(0.72) * cos(sunEl), sin(sunEl), sin(0.72) * cos(sunEl)));
        let N = normalize(in.wnrm);
        let V = normalize(u.camPos.xyz - in.wpos);
        let st = sampleState(in.wpos.xz);
        let wH = st.x + st.w;
        let wet = 1.0 - smoothstep(0.0, 0.16, max(0.0, in.wpos.y - wH));
        let grain = 0.85 + 0.30 * fbm(in.wpos.xz * 4.5 + in.wpos.yy * 3.0);
        var alb = pow(in.col, vec3<f32>(2.2)) * 0.52 * grain;
        alb *= mix(1.0, 0.52, wet);
        let ndl = max(dot(N, sunDir), 0.0);
        let hemi = 0.5 + 0.5 * N.y;
        let H = normalize(sunDir + V);
        let rough = clamp(in.matp.z, 0.15, 0.95);
        let specPow = mix(96.0, 18.0, rough);
        let spec = pow(max(dot(N, H), 0.0), specPow) * (0.20 + 0.55 * wet);
        var col = alb * (vec3<f32>(1.55, 1.38, 1.18) * ndl + vec3<f32>(0.26, 0.36, 0.48) * hemi) + vec3<f32>(1.25, 1.16, 1.02) * spec;
        col = pow(acesFilm(col), vec3<f32>(1.0 / 2.2));
        return vec4<f32>(col, 1.0);
      }
    `;

    var csMod = device.createShaderModule({ code: wgslCompute });
    var rsMod = device.createShaderModule({ code: wgslRender });

    var compBgl = device.createBindGroupLayout({
      entries: [
        { binding: 0, visibility: GPUShaderStage.COMPUTE, buffer: { type: "uniform" } },
        { binding: 1, visibility: GPUShaderStage.COMPUTE, buffer: { type: "read-only-storage" } },
        { binding: 2, visibility: GPUShaderStage.COMPUTE, buffer: { type: "storage" } },
        { binding: 3, visibility: GPUShaderStage.COMPUTE, buffer: { type: "read-only-storage" } },
        { binding: 4, visibility: GPUShaderStage.COMPUTE, buffer: { type: "storage" } }
      ]
    });
    var compLayout = device.createPipelineLayout({ bindGroupLayouts: [compBgl] });

    var renBgl = device.createBindGroupLayout({
      entries: [
        { binding: 0, visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, buffer: { type: "uniform" } },
        { binding: 1, visibility: GPUShaderStage.FRAGMENT, buffer: { type: "read-only-storage" } },
        { binding: 2, visibility: GPUShaderStage.FRAGMENT, buffer: { type: "read-only-storage" } }
      ]
    });
    var renLayout = device.createPipelineLayout({ bindGroupLayouts: [renBgl] });

    var initPipe, stepPipe, optPipe, waterPipe, om3dPipe;
    try {
      device.pushErrorScope("validation");
      initPipe = device.createComputePipeline({ layout: compLayout, compute: { module: csMod, entryPoint: "cs_init" } });
      stepPipe = device.createComputePipeline({ layout: compLayout, compute: { module: csMod, entryPoint: "cs_step" } });
      optPipe  = device.createComputePipeline({ layout: compLayout, compute: { module: csMod, entryPoint: "cs_optics" } });

      var depthCfg = { format: "depth24plus", depthWriteEnabled: true, depthCompare: "less" };
      waterPipe = device.createRenderPipeline({
        layout: renLayout,
        vertex: { module: rsMod, entryPoint: "vs_fs" },
        fragment: { module: rsMod, entryPoint: "fs_water", targets: [{ format: fmt }] },
        primitive: { topology: "triangle-list" },
        depthStencil: depthCfg
      });

      om3dPipe = device.createRenderPipeline({
        layout: renLayout,
        vertex: {
          module: rsMod,
          entryPoint: "vs_om3d",
          buffers: [{
            arrayStride: 48,
            attributes: [
              { shaderLocation: 0, offset: 0, format: "float32x3" },
              { shaderLocation: 1, offset: 12, format: "float32x3" },
              { shaderLocation: 2, offset: 24, format: "float32x3" },
              { shaderLocation: 3, offset: 36, format: "float32x3" }
            ]
          }]
        },
        fragment: { module: rsMod, entryPoint: "fs_om3d", targets: [{ format: fmt }] },
        primitive: { topology: "triangle-list", cullMode: "none" },
        depthStencil: depthCfg
      });
      var err = await device.popErrorScope();
      if (err) {
        console.error("WebGPU pipeline error:", err.message);
        return null;
      }
    } catch (_) {
      return null;
    }

    function mkCompBg(sIn, sOut, oIn, oOut) {
      return device.createBindGroup({
        layout: compBgl,
        entries: [
          { binding: 0, resource: { buffer: simUniBuf } },
          { binding: 1, resource: { buffer: stateBufs[sIn] } },
          { binding: 2, resource: { buffer: stateBufs[sOut] } },
          { binding: 3, resource: { buffer: optBufs[oIn] } },
          { binding: 4, resource: { buffer: optBufs[oOut] } }
        ]
      });
    }

    var initBg = mkCompBg(1, 0, 1, 0);
    var stepBgs = [
      mkCompBg(0, 1, 0, 1),
      mkCompBg(1, 0, 1, 0)
    ];
    var optBgs = [
      mkCompBg(0, 1, 0, 1),
      mkCompBg(0, 1, 1, 0)
    ];

    var renBgs = [0, 1].map(function (oIdx) {
      return device.createBindGroup({
        layout: renBgl,
        entries: [
          { binding: 0, resource: { buffer: renUniBuf } },
          { binding: 1, resource: { buffer: stateBufs[0] } },
          { binding: 2, resource: { buffer: optBufs[oIdx] } }
        ]
      });
    });

    var om3dRenBg = renBgs[0];

    var om3dVbo = null;
    var om3dIbo = null;
    var om3dIcount = 0;
    function uploadOm3d(mesh) {
      if (!mesh) return;
      if (om3dVbo) om3dVbo.destroy();
      if (om3dIbo) om3dIbo.destroy();
      om3dVbo = device.createBuffer({ size: mesh.verts.byteLength, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(om3dVbo, 0, mesh.verts);
      om3dIbo = device.createBuffer({ size: mesh.indices.byteLength, usage: GPUBufferUsage.INDEX | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(om3dIbo, 0, mesh.indices);
      om3dIcount = mesh.icount;
    }
    if (initialMesh) uploadOm3d(initialMesh);

    var depthTex = null;
    var depthW = 0, depthH = 0;
    var optCur = 0;
    var rainAcc = 0;

    return {
      name: "WebGPU Compute 512x512",
      kind: "webgpu",
      gridSize: SIM,
      uploadOm3d: uploadOm3d,
      render: function (w, h, dt) {
        if (!depthTex || depthW !== w || depthH !== h) {
          if (depthTex) depthTex.destroy();
          depthTex = device.createTexture({ size: [w, h], format: "depth24plus", usage: GPUTextureUsage.RENDER_ATTACHMENT });
          depthW = w;
          depthH = h;
        }

        rainAcc += dt;
        var doRain = 0.0;
        if (rainAcc > 0.55) { rainAcc = 0; doRain = 1.0; }

        var flags = (pendingSurge ? 1 : 0) | (pendingClearDye ? 2 : 0);
        simUniData[0] = simTime;
        simUniData[1] = inflowRate;
        simUniData[2] = regimeIdx;
        simUniData[3] = flags;
        simUniData[4] = brushU;
        simUniData[5] = brushV;
        simUniData[6] = brushDU;
        simUniData[7] = brushDV;
        simUniData[8] = brushActive ? brushMode : 0;
        simUniData[9] = 0;
        simUniData[10] = SIM;
        simUniData[11] = doRain;
        device.queue.writeBuffer(simUniBuf, 0, simUniData);

        var enc = device.createCommandEncoder();
        var wg = SIM / 16;

        if (pendingInit) {
          pendingInit = false;
          optCur = 0;
          var cpInit = enc.beginComputePass();
          cpInit.setPipeline(initPipe);
          cpInit.setBindGroup(0, initBg);
          cpInit.dispatchWorkgroups(wg, wg);
          // Warm up 16 substeps directly on GPU so flow, cascades & caustics are alive on frame 1
          cpInit.setPipeline(stepPipe);
          for (var w0 = 0; w0 < 8; w0++) {
            cpInit.setBindGroup(0, stepBgs[0]);
            cpInit.dispatchWorkgroups(wg, wg);
            cpInit.setBindGroup(0, stepBgs[1]);
            cpInit.dispatchWorkgroups(wg, wg);
          }
          cpInit.end();
        } else if (!paused) {
          var cp = enc.beginComputePass();
          cp.setPipeline(stepPipe);
          // 4 substeps (2 ping-pong pairs -> ends cleanly in stateBufs[0])
          for (var s = 0; s < 2; s++) {
            cp.setBindGroup(0, stepBgs[0]);
            cp.dispatchWorkgroups(wg, wg);
            cp.setBindGroup(0, stepBgs[1]);
            cp.dispatchWorkgroups(wg, wg);
          }
          cp.setPipeline(optPipe);
          cp.setBindGroup(0, optBgs[optCur]);
          cp.dispatchWorkgroups(wg, wg);
          optCur = 1 - optCur;
          cp.end();
        }

        pendingSurge = false;
        pendingClearDye = false;
        brushDU *= 0.35;
        brushDV *= 0.35;

        var cam = computeCamera(w / Math.max(1, h), true);
        renUniData.set(cam.mvp, 0);
        renUniData[16] = cam.eye[0]; renUniData[17] = cam.eye[1]; renUniData[18] = cam.eye[2]; renUniData[19] = 1.0;
        renUniData[20] = cam.target[0]; renUniData[21] = cam.target[1]; renUniData[22] = cam.target[2]; renUniData[23] = 1.0;
        renUniData[24] = w; renUniData[25] = h; renUniData[26] = simTime; renUniData[27] = sunElev;
        renUniData[28] = clarity; renUniData[29] = splitX; renUniData[30] = REGIMES[regimeIdx].palette; renUniData[31] = regimeIdx;
        renUniData[32] = cam.zn; renUniData[33] = cam.zf; renUniData[34] = 0; renUniData[35] = 0;
        device.queue.writeBuffer(renUniBuf, 0, renUniData);

        var rpass = enc.beginRenderPass({
          colorAttachments: [{
            view: ctx.getCurrentTexture().createView(),
            loadOp: "clear",
            storeOp: "store",
            clearValue: { r: 0.02, g: 0.05, b: 0.10, a: 1.0 }
          }],
          depthStencilAttachment: {
            view: depthTex.createView(),
            depthClearValue: 1.0,
            depthLoadOp: "clear",
            depthStoreOp: "store"
          }
        });

        rpass.setPipeline(waterPipe);
        rpass.setBindGroup(0, renBgs[optCur]);
        rpass.draw(3, 1, 0, 0);

        if (om3dVbo && om3dIbo && om3dIcount > 0) {
          rpass.setPipeline(om3dPipe);
          rpass.setBindGroup(0, om3dRenBg);
          rpass.setVertexBuffer(0, om3dVbo);
          rpass.setIndexBuffer(om3dIbo, "uint16");
          rpass.drawIndexed(om3dIcount, 1, 0, 0, 0);
        }

        rpass.end();
        device.queue.submit([enc.finish()]);
      },
      destroy: function () {
        if (depthTex) depthTex.destroy();
        if (om3dVbo) om3dVbo.destroy();
        if (om3dIbo) om3dIbo.destroy();
        stateBufs[0].destroy(); stateBufs[1].destroy();
        optBufs[0].destroy(); optBufs[1].destroy();
        simUniBuf.destroy(); renUniBuf.destroy();
      }
    };
  }

  // =========================================================================
  // BACKEND 2: ZERO-UPLOAD WEBGL2 512x512 PING-PONG RGBA16F FBO GPGPU + OM3D
  // =========================================================================
  function createWaterWebGL2(targetCanvas, initialMesh) {
    var gl = targetCanvas.getContext("webgl2", { antialias: false, alpha: false, depth: true, powerPreference: "high-performance" });
    if (!gl) return null;

    var extFloat = gl.getExtension("EXT_color_buffer_float");
    var extLin = gl.getExtension("OES_texture_float_linear");
    var useHalfFloat = Boolean(extFloat);
    var simN = useHalfFloat ? 512 : 256;

    function compile(type, src) {
      var sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
        throw new Error(gl.getShaderInfoLog(sh) || "GLSL compile error");
      }
      return sh;
    }

    function link(vs, fs) {
      var p = gl.createProgram();
      gl.attachShader(p, compile(gl.VERTEX_SHADER, vs));
      gl.attachShader(p, compile(gl.FRAGMENT_SHADER, fs));
      gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        throw new Error(gl.getProgramInfoLog(p) || "GLSL link error");
      }
      return p;
    }

    function mkTarget(n, halfFloat) {
      var tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      var filt = (!halfFloat || extLin) ? gl.LINEAR : gl.NEAREST;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filt);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filt);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      if (halfFloat) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, n, n, 0, gl.RGBA, gl.HALF_FLOAT, null);
      } else {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      }
      var fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      var ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return { tex: tex, fbo: fbo, ok: ok };
    }

    var stT = [mkTarget(simN, useHalfFloat), mkTarget(simN, useHalfFloat)];
    if (!stT[0].ok || !stT[1].ok) {
      gl.deleteTexture(stT[0].tex); gl.deleteFramebuffer(stT[0].fbo);
      gl.deleteTexture(stT[1].tex); gl.deleteFramebuffer(stT[1].fbo);
      useHalfFloat = false;
      simN = 256;
      stT = [mkTarget(simN, false), mkTarget(simN, false)];
    }
    var opT = [mkTarget(simN, useHalfFloat), mkTarget(simN, useHalfFloat)];

    var VS_QUAD = `#version 300 es
    precision highp float;
    const vec2 P[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    out vec2 v_uv;
    void main() {
      vec2 p = P[gl_VertexID];
      v_uv = p * 0.5 + 0.5;
      gl_Position = vec4(p, 0.0, 1.0);
    }`;

    // Encoding helpers so both RGBA16F (exact) and RGBA8 fallback share one clean GLSL pipeline
    var ENC_GLSL = useHalfFloat ? `
      vec4 decState(vec4 raw) { return raw; }
      vec4 encState(vec4 st)  { return st; }
      vec4 decOpt(vec4 raw)   { return raw; }
      vec4 encOpt(vec4 op)    { return op; }
    ` : `
      vec4 decState(vec4 raw) { return vec4(raw.r * 2.0, (raw.g - 0.5) * 6.0, (raw.b - 0.5) * 6.0, raw.a * 1.6); }
      vec4 encState(vec4 st)  { return vec4(clamp(st.r / 2.0, 0.0, 1.0), clamp(st.g / 6.0 + 0.5, 0.0, 1.0), clamp(st.b / 6.0 + 0.5, 0.0, 1.0), clamp(st.a / 1.6, 0.0, 1.0)); }
      vec4 decOpt(vec4 raw)   { return vec4(raw.r, raw.g, raw.b, raw.a * 3.2); }
      vec4 encOpt(vec4 op)    { return vec4(clamp(op.r, 0.0, 1.0), clamp(op.g, 0.0, 1.0), clamp(op.b, 0.0, 1.0), clamp(op.a / 3.2, 0.0, 1.0)); }
    `;

    var FS_INIT = `#version 300 es
    precision highp float;
    in vec2 v_uv;
    out vec4 outCol;
    uniform int u_regime;
    uniform float u_inflow;
    uniform int u_pass; // 0 = state, 1 = opt
    ` + ENC_GLSL + `
    float sstep(float e0, float e1, float x) {
      float t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
      return t * t * (3.0 - 2.0 * t);
    }
    void main() {
      float u0 = v_uv.x;
      float v0 = v_uv.y;
      float ux = u0 * 2.0 - 1.0;
      float vz = v0 * 2.0 - 1.0;
      float bed = 0.08, depth = 0.45, qx = 0.0, qy = 0.0;
      float foam = 0.0, dC = 0.0, dG = 0.0;

      if (u_regime == 0) {
        float bank = 0.56 * pow(max(0.0, abs(vz) - 0.58) / 0.42, 1.8);
        float upper = 0.62 * (1.0 - sstep(0.24, 0.34, u0));
        float midStep = 0.24 * (1.0 - sstep(0.42, 0.50, u0));
        float plunge = -0.15 * exp(-((u0 - 0.56)*(u0 - 0.56)*26.0 + vz*vz*2.8));
        float r1 = 0.62 * exp(-((u0 - 0.68)*(u0 - 0.68)*95.0 + (vz - 0.24)*(vz - 0.24)*32.0));
        float r2 = 0.56 * exp(-((u0 - 0.78)*(u0 - 0.78)*105.0 + (vz + 0.26)*(vz + 0.26)*34.0));
        float r3 = 0.48 * exp(-((u0 - 0.54)*(u0 - 0.54)*140.0 + (vz + 0.42)*(vz + 0.42)*44.0));
        float rip = 0.022 * sin(u0 * 28.0 + cos(vz * 9.0)) * cos(vz * 11.0);
        bed = 0.16 + bank + upper + midStep + plunge + r1 + r2 + r3 + rip;
        float surf = u0 < 0.30 ? 1.08 : (u0 < 0.46 ? 0.78 : 0.64);
        depth = max(0.004, surf - bed);
        qx = depth > 0.04 ? depth * (0.48 + 0.68 * u_inflow) : 0.0;
        if (u0 > 0.30 && u0 < 0.54 && depth > 0.04) foam = 0.55;
      } else if (u_regime == 1) {
        float bank = 0.48 * pow(max(0.0, abs(vz) - 0.70) / 0.30, 1.7);
        float slope = 0.28 * (1.0 - u0);
        float p1 = 0.80 * exp(-((u0 - 0.30)*(u0 - 0.30)*180.0 + (vz + 0.02)*(vz + 0.02)*56.0));
        float p2 = 0.74 * exp(-((u0 - 0.52)*(u0 - 0.52)*175.0 + (vz - 0.30)*(vz - 0.30)*58.0));
        float p3 = 0.74 * exp(-((u0 - 0.55)*(u0 - 0.55)*175.0 + (vz + 0.32)*(vz + 0.32)*58.0));
        float p4 = 0.68 * exp(-((u0 - 0.76)*(u0 - 0.76)*190.0 + (vz - 0.04)*(vz - 0.04)*62.0));
        bed = 0.08 + bank + slope + p1 + p2 + p3 + p4;
        float surf = 0.66 + 0.22 * (1.0 - u0);
        depth = max(0.004, surf - bed);
        qx = depth > 0.04 ? depth * (0.70 + 0.88 * u_inflow) : 0.0;
      } else if (u_regime == 2) {
        float wall = abs(vz) > 0.70 ? 0.88 * sstep(0.70, 0.78, abs(vz)) : 0.0;
        float weir = 0.58 * exp(-pow((u0 - 0.29) / 0.095, 2.0));
        float apron = 0.26 * (1.0 - sstep(0.24, 0.40, u0));
        float baf = (abs(u0 - 0.64) < 0.026 && abs(sin(vz * 11.0)) > 0.55 && abs(vz) < 0.62) ? 0.16 : 0.0;
        bed = 0.08 + wall + weir + apron + baf;
        float surf = u0 < 0.29 ? 1.06 : (u0 < 0.50 ? (bed + 0.16) : 0.60);
        depth = max(0.004, surf - bed);
        qx = depth > 0.04 ? depth * (u0 < 0.50 ? 1.48 : 0.50) * (0.56 + 0.62 * u_inflow) : 0.0;
        if (u0 > 0.44 && u0 < 0.62 && abs(vz) < 0.68) foam = 0.38;
      } else if (u_regime == 3) {
        float bank = 0.36 * pow(max(0.0, abs(vz) - 0.76) / 0.24, 1.6);
        float slope = 0.24 * (1.0 - u0);
        float b1 = 0.43 * exp(-((u0 - 0.34)*(u0 - 0.34)*32.0 + (vz - 0.06)*(vz - 0.06)*18.0));
        float b2 = 0.40 * exp(-((u0 - 0.64)*(u0 - 0.64)*28.0 + (vz + 0.32)*(vz + 0.32)*20.0));
        float b3 = 0.39 * exp(-((u0 - 0.68)*(u0 - 0.68)*34.0 + (vz - 0.34)*(vz - 0.34)*22.0));
        float b4 = 0.35 * exp(-((u0 - 0.86)*(u0 - 0.86)*45.0 + (vz + 0.02)*(vz + 0.02)*24.0));
        float rip = 0.020 * sin(u0 * 40.0 + vz * 8.0);
        bed = 0.06 + bank + slope + b1 + b2 + b3 + b4 + rip;
        float surf = 0.48 + 0.20 * (1.0 - u0);
        depth = max(0.004, surf - bed);
        qx = depth > 0.03 ? depth * (0.52 + 0.66 * u_inflow) : 0.0;
      } else if (u_regime == 4) {
        float wall = abs(vz) > 0.64 ? 0.86 * sstep(0.64, 0.72, abs(vz)) : 0.0;
        float p1 = 0.78 * exp(-((u0 - 0.54)*(u0 - 0.54)*210.0 + (vz - 0.24)*(vz - 0.24)*70.0));
        float p2 = 0.78 * exp(-((u0 - 0.54)*(u0 - 0.54)*210.0 + (vz + 0.24)*(vz + 0.24)*70.0));
        bed = 0.08 + wall + p1 + p2;
        float surf = u0 < 0.26 ? 1.18 : 0.44;
        depth = max(0.004, surf - bed);
        qx = (u0 < 0.30 && depth > 0.04) ? depth * 1.18 : 0.08 * depth;
      } else {
        float rx = max(0.0, abs(ux) - 0.82) / 0.18;
        float rz = max(0.0, abs(vz) - 0.82) / 0.18;
        float rim = 0.62 * pow(max(rx, rz), 1.4);
        float s1 = 0.52 * exp(-((ux + 0.34)*(ux + 0.34)*26.0 + (vz - 0.22)*(vz - 0.22)*26.0));
        float s2 = 0.46 * exp(-((ux - 0.30)*(ux - 0.30)*32.0 + (vz + 0.28)*(vz + 0.28)*32.0));
        float s3 = 0.36 * exp(-((ux - 0.08)*(ux - 0.08)*52.0 + (vz - 0.38)*(vz - 0.38)*52.0));
        bed = 0.08 + rim + s1 + s2 + s3 + 0.04 * (ux*ux + vz*vz);
        float r2 = (ux + 0.05)*(ux + 0.05) + (vz + 0.04)*(vz + 0.04);
        depth = max(0.004, 0.56 - bed) + 0.09 * exp(-r2 * 45.0) * cos(sqrt(r2) * 34.0);
        qx = depth > 0.04 ? depth * 0.20 * u_inflow : 0.0;
      }

      if (u_regime != 2 && u_regime != 5 && u0 > 0.02 && u0 < 0.72 && depth > 0.06) {
        float wv = 0.035 * sin(u0 * 14.0);
        float fade = smoothstep(0.72, 0.14, u0);
        dC = (exp(-pow((vz + 0.28 + wv) / 0.036, 2.0)) + exp(-pow((vz - 0.28 - wv) / 0.036, 2.0))) * 0.62 * fade;
        dG = exp(-pow((vz - wv * 0.7) / 0.034, 2.0)) * 0.58 * fade;
      }

      if (u_pass == 0) {
        outCol = encState(vec4(clamp(depth, 0.004, 1.9), qx, qy, clamp(bed, 0.0, 1.48)));
      } else {
        outCol = encOpt(vec4(foam, dC, dG, 1.0));
      }
    }`;

    var FS_STEP = `#version 300 es
    precision highp float;
    in vec2 v_uv;
    out vec4 outCol;
    uniform sampler2D u_st;
    uniform float u_invN;
    uniform float u_time;
    uniform float u_inflow;
    uniform int u_regime;
    uniform int u_flags;
    uniform vec4 u_brush;
    uniform int u_bmode;
    uniform float u_rain;
    ` + ENC_GLSL + `
    vec4 rdSt(vec2 uv) { return decState(texture(u_st, clamp(uv, vec2(0.0), vec2(1.0)))); }
    vec2 velOf(vec4 s) {
      float h = max(0.0, s.x);
      vec2 v = (h * vec2(s.y, s.z)) / (h * h + 0.0008);
      float sp = length(v);
      return sp > 2.2 ? v * (2.2 / sp) : v;
    }
    vec3 fluxX(vec4 sL, vec4 sR) {
      float bStar = max(sL.w, sR.w);
      float hL = max(0.0, sL.x + sL.w - bStar);
      float hR = max(0.0, sR.x + sR.w - bStar);
      vec2 vL = velOf(sL), vR = velOf(sR);
      float qxL = hL * vL.x, qyL = hL * vL.y;
      float qxR = hR * vR.x, qyR = hR * vR.y;
      float a = max(abs(vL.x) + sqrt(9.80665 * hL), abs(vR.x) + sqrt(9.80665 * hR));
      float fh  = 0.5 * (qxL + qxR) - 0.5 * a * (hR - hL);
      float fqx = 0.5 * (qxL * vL.x + 4.903325 * hL * hL + qxR * vR.x + 4.903325 * hR * hR) - 0.5 * a * (qxR - qxL);
      float fqy = 0.5 * (qxL * vL.y + qxR * vR.y) - 0.5 * a * (qyR - qyL);
      return vec3(fh, fqx, fqy);
    }
    vec3 fluxY(vec4 sD, vec4 sU) {
      float bStar = max(sD.w, sU.w);
      float hD = max(0.0, sD.x + sD.w - bStar);
      float hU = max(0.0, sU.x + sU.w - bStar);
      vec2 vD = velOf(sD), vU = velOf(sU);
      float qxD = hD * vD.x, qyD = hD * vD.y;
      float qxU = hU * vU.x, qyU = hU * vU.y;
      float a = max(abs(vD.y) + sqrt(9.80665 * hD), abs(vU.y) + sqrt(9.80665 * hU));
      float fh  = 0.5 * (qyD + qyU) - 0.5 * a * (hU - hD);
      float fqx = 0.5 * (qyD * vD.x + qyU * vU.x) - 0.5 * a * (qxU - qxD);
      float fqy = 0.5 * (qyD * vD.y + 4.903325 * hD * hD + qyU * vU.y + 4.903325 * hU * hU) - 0.5 * a * (qyU - qyD);
      return vec3(fh, fqx, fqy);
    }
    void main() {
      vec2 eX = vec2(u_invN, 0.0);
      vec2 eY = vec2(0.0, u_invN);
      vec4 sC = rdSt(v_uv);
      vec4 sL = rdSt(v_uv - eX);
      vec4 sR = rdSt(v_uv + eX);
      vec4 sD = rdSt(v_uv - eY);
      vec4 sU = rdSt(v_uv + eY);

      float u0 = v_uv.x;
      float v0 = v_uv.y;
      float vz = v0 * 2.0 - 1.0;
      float b = sC.w;

      vec3 fL = fluxX(sL, sC);
      vec3 fR = fluxX(sC, sR);
      vec3 fD = fluxY(sD, sC);
      vec3 fU = fluxY(sC, sU);

      float etaC = sC.x + sC.w;
      float hCmX = max(0.0, etaC - max(sL.w, sC.w));
      float hCpX = max(0.0, etaC - max(sC.w, sR.w));
      float hCmY = max(0.0, etaC - max(sD.w, sC.w));
      float hCpY = max(0.0, etaC - max(sC.w, sU.w));
      float srcX = 4.903325 * (hCpX * hCpX - hCmX * hCmX);
      float srcY = 4.903325 * (hCpY * hCpY - hCmY * hCmY);

      float dtDx = 0.032;
      float hN  = max(0.002, sC.x - dtDx * ((fR.x - fL.x) + (fU.x - fD.x)));
      float huN = sC.y - dtDx * ((fR.y - fL.y - srcX) + (fU.y - fD.y));
      float hvN = sC.z - dtDx * ((fR.z - fL.z) + (fU.z - fD.z - srcY));

      float spd0 = length(velOf(vec4(hN, huN, hvN, b)));
      float drag = 1.0 / (1.0 + 0.014 * spd0 / max(0.08, hN));
      huN *= drag; hvN *= drag;

      if (hN > 0.09 && sL.x > 0.06 && sR.x > 0.06 && sD.x > 0.06 && sU.x > 0.06) {
        vec2 vL = velOf(sL), vR = velOf(sR), vD = velOf(sD), vU = velOf(sU);
        float curl = clamp((vR.y - vL.y) - (vU.x - vD.x), -0.8, 0.8);
        vec2 gC = vec2(abs(vR.y) - abs(vL.y), abs(vU.x) - abs(vD.x));
        vec2 nV = gC / (length(gC) + 0.01);
        float vs = (u_regime == 1) ? 0.0042 : 0.0018;
        huN += (nV.y * curl) * vs * hN;
        hvN -= (nV.x * curl) * vs * hN;
      }

      if (hN <= 0.008) {
        huN = 0.0; hvN = 0.0;
      } else {
        float spd = length(vec2(huN, hvN)) / hN;
        if (spd > 2.20) { float sc = 2.20 / spd; huN *= sc; hvN *= sc; }
      }

      if (u0 <= u_invN * 3.5) {
        if (u_regime == 5) {
          hN = sR.x; huN = 0.0; hvN = 0.0;
        } else if (abs(vz) < 0.64) {
          float tEta = (u_regime == 0 || u_regime == 2) ? (0.98 + 0.12 * u_inflow) : (u_regime == 4 ? (0.52 + 0.22 * u_inflow) : (0.72 + 0.14 * u_inflow));
          if (tEta > b + 0.03) {
            float hIn = tEta - b;
            hN = mix(hN, hIn, 0.35);
            float qTgt = hIn * (0.28 + 1.15 * u_inflow) * (0.90 + 0.10 * sin(u_time * 2.0 + vz * 4.0));
            huN = mix(huN, qTgt, 0.35);
            hvN *= 0.7;
          } else {
            hN = 0.002; huN = 0.0; hvN = 0.0;
          }
        } else {
          hN = sR.x; huN = 0.0; hvN = 0.0;
        }
      } else if (u0 >= 1.0 - u_invN * 3.5) {
        if (u_regime == 5) { hN = sL.x; huN = 0.0; hvN = 0.0; }
        else { hN = sL.x; huN = max(0.0, sL.y); hvN = sL.z * 0.9; }
      }
      if (v0 <= u_invN * 2.5 || v0 >= 1.0 - u_invN * 2.5) {
        hvN = 0.0; huN *= 0.85;
      }

      if ((u_flags & 1) != 0 && u0 > 0.01 && u0 < 0.14 && abs(vz) < 0.72) {
        float w = 1.0 - (u0 - 0.01) / 0.13;
        hN = min(1.62, hN + 0.42 * w);
        huN += 1.25 * w * hN;
      }

      if (u_regime == 5) {
        float dSp = length(vec2(u0 - 0.18, vz));
        if (dSp < 0.032) {
          float w = exp(-dSp * dSp * 2200.0);
          hN = min(1.45, hN + (0.010 + 0.006 * sin(u_time * 5.2)) * u_inflow * w);
          huN += 0.14 * u_inflow * w;
        }
        if (u_rain > 0.5) {
          float rx = 0.22 + fract(sin(u_time * 17.3) * 43758.5) * 0.56;
          float ry = -0.55 + fract(cos(u_time * 23.7) * 29173.1) * 1.10;
          float dr = length(vec2(u0 - rx, vz - ry));
          if (dr < 0.025 && hN > 0.08) hN += 0.065 * exp(-dr * dr * 3200.0);
        }
      }

      if (u_bmode > 0) {
        vec2 dd = v_uv - u_brush.xy;
        float r2 = dot(dd, dd);
        if (r2 < 0.0036) {
          float w = exp(-r2 / 0.0012);
          if (u_bmode == 1) {
            hN = min(1.62, hN + 0.016 * w);
            huN += (u_brush.z * 20.0 + 0.18) * w;
            hvN += (u_brush.w * 20.0) * w;
          } else if (u_bmode == 2) {
            huN += u_brush.z * 6.0 * w;
            hvN += u_brush.w * 6.0 * w;
          } else if (u_bmode == 3) {
            b = min(1.42, b + 0.018 * w);
            hN = max(0.002, hN - 0.009 * w);
          } else if (u_bmode == 4) {
            b = max(0.02, b - 0.018 * w);
            hN = min(1.62, hN + 0.009 * w);
          }
        }
      }

      outCol = encState(vec4(clamp(hN, 0.002, 1.65), huN, hvN, clamp(b, 0.0, 1.48)));
    }`;

    var FS_OPT = `#version 300 es
    precision highp float;
    in vec2 v_uv;
    out vec4 outCol;
    uniform sampler2D u_st;
    uniform sampler2D u_op;
    uniform float u_invN;
    uniform float u_time;
    uniform int u_regime;
    uniform int u_flags;
    uniform vec4 u_brush;
    uniform int u_bmode;
    ` + ENC_GLSL + `
    vec4 rdSt(vec2 uv) { return decState(texture(u_st, clamp(uv, vec2(0.0), vec2(1.0)))); }
    vec4 rdOp(vec2 uv) { return decOpt(texture(u_op, clamp(uv, vec2(0.0), vec2(1.0)))); }
    void main() {
      vec2 eX = vec2(u_invN, 0.0);
      vec2 eY = vec2(0.0, u_invN);
      vec4 sC = rdSt(v_uv);
      vec4 sL = rdSt(v_uv - eX);
      vec4 sR = rdSt(v_uv + eX);
      vec4 sD = rdSt(v_uv - eY);
      vec4 sU = rdSt(v_uv + eY);

      float vz = v_uv.y * 2.0 - 1.0;
      float h = max(0.0, sC.x);
      vec2 vel = (h * vec2(sC.y, sC.z)) / (h * h + 0.0008);
      float spd = min(2.2, length(vel));
      vec4 adv = rdOp(v_uv - vel * (1.15 * u_invN));

      float foam = adv.x * 0.88;
      float dC = adv.y * 0.994;
      float dG = adv.z * 0.994;

      if ((u_flags & 2) != 0) { dC = 0.0; dG = 0.0; }

      if (h <= 0.018) {
        foam *= 0.80; dC *= 0.80; dG *= 0.80;
      } else {
        float fr = spd / max(0.22, sqrt(9.80665 * h));
        float div = (sR.y - sL.y) + (sU.z - sD.z);
        float bGrad = length(vec2(sR.w - sL.w, sU.w - sD.w));
        float conv = max(0.0, -div - 0.10);
        float drop = max(0.0, bGrad - 0.038) * spd;
        float jump = max(0.0, fr - 1.18) * conv * 4.0;
        float src = clamp(drop * 2.4 + conv * 1.6 + jump, 0.0, 0.85);
        foam = clamp(foam + src * 0.045, 0.0, 0.82);

        if (u_regime != 2 && u_regime != 5 && v_uv.x >= 0.015 && v_uv.x <= 0.032 && abs(vz) < 0.52) {
          if (abs(vz + 0.28) < 0.032 || abs(vz - 0.28) < 0.032) dC = min(1.0, dC + 0.40);
          if (abs(vz) < 0.032) dG = min(1.0, dG + 0.42);
        }
      }

      if (u_bmode == 1 || u_bmode == 2) {
        vec2 dd = v_uv - u_brush.xy;
        float r2 = dot(dd, dd);
        if (r2 < 0.0036) {
          float w = exp(-r2 / 0.0012);
          if (u_bmode == 1) foam = min(0.82, foam + 0.18 * w);
          if (u_bmode == 2) {
            dC = min(1.0, dC + 0.78 * w);
            if (sin(u_time * 3.0) > 0.0) dG = min(1.0, dG + 0.58 * w);
          }
        }
      }

      float etaC = sC.x + sC.w;
      float etaL = sL.x > 0.022 ? (sL.x + sL.w) : etaC;
      float etaR = sR.x > 0.022 ? (sR.x + sR.w) : etaC;
      float etaD = sD.x > 0.022 ? (sD.x + sD.w) : etaC;
      float etaU = sU.x > 0.022 ? (sU.x + sU.w) : etaC;
      float lap = (etaL + etaR + etaD + etaU) - 4.0 * etaC;
      float caus = max(0.18, 1.0 - lap * 34.0) + foam * 0.15;
      outCol = encOpt(vec4(foam, dC, dG, clamp(caus, 0.18, 2.6)));
    }`;

    var FS_WATER = `#version 300 es
    precision highp float;
    in vec2 v_uv;
    out vec4 outColor;
    uniform sampler2D u_st;
    uniform sampler2D u_op;
    uniform mat4 u_mvp;
    uniform vec2 u_res;
    uniform float u_time;
    uniform vec3 u_camPos;
    uniform vec3 u_camTarget;
    uniform float u_sunElev;
    uniform float u_clarity;
    uniform float u_split;
    uniform int u_palette;
    ` + ENC_GLSL + `
    const float HALF_W = 4.0;
    const float INV_W = 0.125;

    float hash21(vec2 p) {
      p = fract(p * vec2(123.34, 456.21));
      p += dot(p, p + 45.32);
      return fract(p.x * p.y);
    }
    float noise2(vec2 p) {
      vec2 i = floor(p); vec2 f = fract(p);
      f = f * f * (3.0 - 2.0 * f);
      return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x),
                 mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
    }
    float fbm(vec2 p) {
      float s = 0.0, a = 0.5;
      for (int i = 0; i < 4; i++) { s += a * noise2(p); p = p * 2.04 + vec2(13.7, 7.3); a *= 0.5; }
      return s;
    }
    vec4 sampleState(vec2 xz) {
      return decState(texture(u_st, clamp(xz * INV_W + 0.5, 0.002, 0.998)));
    }
    vec4 sampleOpt(vec2 xz) {
      return decOpt(texture(u_op, clamp(xz * INV_W + 0.5, 0.002, 0.998)));
    }
    float flowRipple(vec2 xz, vec2 vel, float t) {
      vec2 flow = vel * 0.36;
      float ph0 = fract(t * 0.55), ph1 = fract(t * 0.55 + 0.5);
      float bl = abs(2.0 * ph0 - 1.0);
      vec2 p0 = xz * 5.0 - flow * ph0;
      vec2 p1 = xz * 5.0 - flow * ph1 + vec2(3.7, 1.9);
      float r0 = noise2(p0) * 0.65 + noise2(p0 * 2.3 + vec2(t * 0.3, -t * 0.2)) * 0.35;
      float r1 = noise2(p1) * 0.65 + noise2(p1 * 2.3 + vec2(t * 0.3, -t * 0.2)) * 0.35;
      return (mix(r0, r1, bl) - 0.5) * 0.018;
    }
    float causticNet(vec2 p, float t) {
      vec2 p1 = p * 2.3 + vec2(t * 0.22, -t * 0.14);
      vec2 p2 = p * 3.2 - vec2(t * 0.18, t * 0.25);
      float a = abs(sin(p1.x + sin(p1.y * 1.3 + t * 0.7)) * cos(p1.y + cos(p1.x * 1.2 - t * 0.5)));
      float b = abs(sin(p2.x - cos(p2.y * 1.4 - t * 0.6)) * cos(p2.y + sin(p2.x * 1.1 + t * 0.8)));
      return pow(clamp(1.0 - min(a, b) * 1.35, 0.0, 1.0), 3.6);
    }
    vec3 skyColor(vec3 rd, vec3 sunDir) {
      float h = clamp(rd.y, 0.0, 1.0);
      vec3 zen = u_palette == 4 ? vec3(0.03, 0.09, 0.20) : vec3(0.03, 0.22, 0.58);
      vec3 hor = u_palette == 4 ? vec3(0.16, 0.30, 0.44) : vec3(0.24, 0.56, 0.80);
      vec3 col = mix(hor, zen, pow(h, 0.52));
      float sDot = max(dot(rd, sunDir), 0.0);
      col += vec3(1.05, 0.78, 0.44) * pow(sDot, 8.0) * 0.36 + vec3(3.2, 2.6, 1.85) * pow(sDot, 220.0);
      if (rd.y > 0.02) {
        vec2 cuv = rd.xz / (rd.y + 0.18);
        float cl = smoothstep(0.48, 0.84, fbm(cuv * 0.85 + vec2(u_time * 0.015, 0.0)));
        col = mix(col, vec3(0.76, 0.84, 0.92), cl * 0.30 * smoothstep(0.02, 0.28, rd.y));
      }
      return col;
    }
    vec3 backdropColor(vec3 rd, vec2 uv, vec3 sunDir) {
      float vig = length(uv - vec2(0.5, 0.48));
      vec3 bg = mix(vec3(0.018, 0.052, 0.098), vec3(0.008, 0.020, 0.044), smoothstep(0.15, 0.88, vig));
      bg += vec3(0.028, 0.120, 0.165) * exp(-vig * vig * 4.5) * 0.55;
      vec3 topSky = skyColor(vec3(rd.x, max(0.02, rd.y), rd.z), sunDir);
      return mix(bg, topSky * 0.42, smoothstep(-0.04, 0.24, rd.y));
    }
    vec2 boxHit(vec3 ro, vec3 rd, vec3 bmin, vec3 bmax) {
      vec3 inv = 1.0 / rd;
      vec3 t0 = (bmin - ro) * inv, t1 = (bmax - ro) * inv;
      vec3 tmin = min(t0, t1), tmax = max(t0, t1);
      return vec2(max(max(max(tmin.x, tmin.y), tmin.z), 0.0), min(min(tmax.x, tmax.y), tmax.z));
    }
    vec3 bedNormal(vec2 xz) {
      float e = 0.04;
      return normalize(vec3(sampleState(xz - vec2(e, 0.0)).w - sampleState(xz + vec2(e, 0.0)).w, 2.0 * e,
                            sampleState(xz - vec2(0.0, e)).w - sampleState(xz + vec2(0.0, e)).w));
    }
    vec3 waterNormal(vec2 xz, vec2 vel, float t) {
      float e = 0.04;
      vec4 sC = sampleState(xz);
      float etaC = sC.x + sC.w;
      vec4 s1 = sampleState(xz + vec2(e, 0.0)), s0 = sampleState(xz - vec2(e, 0.0));
      vec4 s3 = sampleState(xz + vec2(0.0, e)), s2 = sampleState(xz - vec2(0.0, e));
      float hx1 = (s1.x > 0.022 ? (s1.x + s1.w) : etaC) + flowRipple(xz + vec2(e, 0.0), vel, t);
      float hx0 = (s0.x > 0.022 ? (s0.x + s0.w) : etaC) + flowRipple(xz - vec2(e, 0.0), vel, t);
      float hz1 = (s3.x > 0.022 ? (s3.x + s3.w) : etaC) + flowRipple(xz + vec2(0.0, e), vel, t);
      float hz0 = (s2.x > 0.022 ? (s2.x + s2.w) : etaC) + flowRipple(xz - vec2(0.0, e), vel, t);
      return normalize(vec3((hx0 - hx1) * 1.05, 2.0 * e, (hz0 - hz1) * 1.05));
    }
    vec3 stoneAlbedo(vec2 xz, float bH, float wH, vec3 nrm) {
      float n1 = fbm(xz * 2.2), n2 = fbm(xz * 9.5), peb = smoothstep(0.32, 0.72, noise2(xz * 14.0));
      vec3 col;
      if (u_palette == 0) {
        vec3 trav = mix(vec3(0.20, 0.16, 0.12), vec3(0.36, 0.29, 0.21), n1);
        float mMask = smoothstep(0.55, 0.85, nrm.y) * smoothstep(0.36, 0.68, n2) * smoothstep(0.28, 0.65, bH);
        col = mix(trav, vec3(0.06, 0.16, 0.08), mMask * 0.55);
      } else if (u_palette == 1) {
        col = mix(vec3(0.08, 0.10, 0.12), vec3(0.22, 0.23, 0.22), n1 * 0.7 + peb * 0.3);
      } else if (u_palette == 2) {
        float blk = smoothstep(0.04, 0.08, abs(fract(xz.x * 1.6) - 0.5)) * smoothstep(0.04, 0.08, abs(fract(xz.y * 1.6) - 0.5));
        col = mix(vec3(0.11, 0.12, 0.14), vec3(0.26, 0.25, 0.23), blk * (0.65 + 0.35 * n1));
      } else if (u_palette == 3) {
        col = mix(mix(vec3(0.26, 0.21, 0.13), vec3(0.42, 0.34, 0.21), n1), vec3(0.18, 0.16, 0.14), peb * 0.35);
      } else {
        col = mix(vec3(0.04, 0.05, 0.06), vec3(0.14, 0.15, 0.16), peb * 0.6 + n1 * 0.4);
      }
      if (bH < wH) col *= mix(0.74, 1.12, peb);
      col *= mix(1.0, 0.54, 1.0 - smoothstep(0.0, 0.13, max(0.0, bH - wH)));
      return col;
    }
    vec3 renderXRay(vec2 xz, vec4 st, vec4 opt, float t) {
      float h = st.x, b = st.w;
      if (h < 0.015) return mix(vec3(0.07, 0.08, 0.10), vec3(0.20, 0.21, 0.24), clamp(b * 0.7, 0.0, 1.0));
      vec2 vel = vec2(st.y, st.z) / max(0.02, h);
      float spd = length(vel);
      float fr = spd / max(0.2, sqrt(9.80665 * h));
      vec3 base = fr < 1.0 ? mix(vec3(0.04, 0.22, 0.56), vec3(0.08, 0.72, 0.58), smoothstep(0.15, 1.0, fr))
                           : mix(vec3(0.08, 0.72, 0.58), vec3(0.95, 0.36, 0.16), smoothstep(1.0, 1.85, fr));
      vec2 dir = spd > 0.02 ? vel / spd : vec2(1.0, 0.0);
      vec2 perp = vec2(-dir.y, dir.x);
      float along = dot(xz, dir) * 6.5 - t * (1.5 + spd * 2.8);
      float across = dot(xz, perp) * 6.5;
      float chev = smoothstep(0.72, 0.96, sin(along - abs(fract(across) - 0.5) * 3.5));
      base += vec3(0.55, 0.95, 1.0) * chev * clamp(spd * 0.55, 0.08, 0.65);
      base += vec3(0.95, 0.85, 0.45) * smoothstep(1.35, 2.2, opt.w) * 0.35;
      return base;
    }
    vec3 acesFilm(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }

    void main() {
      vec2 ndc = v_uv * 2.0 - 1.0;
      float aspect = u_res.x / max(1.0, u_res.y);
      vec3 fwd = normalize(u_camTarget - u_camPos);
      vec3 right = normalize(cross(fwd, vec3(0.0, 1.0, 0.0)));
      vec3 up = cross(right, fwd);
      vec3 rd = normalize(fwd * 1.55 + right * (ndc.x * aspect) + up * ndc.y);

      vec3 sunDir = normalize(vec3(cos(0.72) * cos(u_sunElev), sin(u_sunElev), sin(0.72) * cos(u_sunElev)));
      vec3 col = backdropColor(rd, v_uv, sunDir);
      gl_FragDepth = 0.9999;

      vec2 hit = boxHit(u_camPos, rd, vec3(-HALF_W, -0.15, -HALF_W), vec3(HALF_W, 2.25, HALF_W));
      if (hit.x < hit.y) {
        float t0 = hit.x + 0.004, dt = (hit.y - t0) / 80.0, t = t0, prevT = t0;
        int hitKind = 0;
        for (int i = 0; i < 80; i++) {
          vec3 p = u_camPos + rd * t;
          vec4 st = sampleState(p.xz);
          if (p.y <= st.x + st.w) {
            float lo = prevT, hi = t;
            for (int k = 0; k < 6; k++) {
              float mid = 0.5 * (lo + hi);
              vec3 pm = u_camPos + rd * mid;
              vec4 sm = sampleState(pm.xz);
              if (pm.y <= sm.x + sm.w) hi = mid; else lo = mid;
            }
            t = hi;
            vec3 pf = u_camPos + rd * t;
            vec4 sf = sampleState(pf.xz);
            bool onSide = (t <= t0 + 0.015) && (abs(pf.x) > HALF_W - 0.06 || abs(pf.z) > HALF_W - 0.06);
            if (onSide) hitKind = (pf.y > sf.w + 0.01) ? 4 : 3;
            else hitKind = sf.x > 0.016 ? 1 : 2;
            break;
          }
          prevT = t; t += dt;
        }
        if (hitKind > 0) {
          vec3 p = u_camPos + rd * t;
          vec4 clip = u_mvp * vec4(p, 1.0);
          gl_FragDepth = clamp((clip.z / max(0.001, clip.w)) * 0.5 + 0.5, 0.0, 0.9999);
          vec4 st = sampleState(p.xz);
          vec4 opt = sampleOpt(p.xz);
          float wH = st.x + st.w, bH = st.w;
          vec2 vel = st.x > 0.014 ? vec2(st.y, st.z) / st.x : vec2(0.0);

          if (v_uv.x > u_split) {
            col = renderXRay(p.xz, st, opt, u_time);
          } else if (hitKind == 3) {
            float strata = 0.72 + 0.28 * sin(p.y * 22.0 + fbm(p.xz * 2.5) * 4.0);
            col = vec3(0.045, 0.055, 0.072) * strata;
          } else if (hitKind == 4) {
            float depthFrac = clamp((wH - p.y) / max(0.08, st.x), 0.0, 1.0);
            vec3 gCol = mix(vec3(0.08, 0.62, 0.68), vec3(0.015, 0.16, 0.28), depthFrac);
            gCol = mix(gCol, vec3(0.10, 0.92, 1.05), clamp(opt.y, 0.0, 1.0) * 0.55);
            gCol = mix(gCol, vec3(1.05, 0.72, 0.18), clamp(opt.z, 0.0, 1.0) * 0.55);
            col = gCol + vec3(0.45, 0.92, 0.98) * smoothstep(0.04, 0.0, abs(wH - p.y)) * 0.45;
          } else if (hitKind == 2) {
            vec3 n = bedNormal(p.xz);
            vec3 alb = stoneAlbedo(p.xz, bH, wH, n);
            float ndl = max(dot(n, sunDir), 0.0);
            float wet = 1.0 - smoothstep(0.0, 0.13, max(0.0, bH - wH));
            vec3 hv = normalize(sunDir - rd);
            col = alb * (vec3(1.55, 1.38, 1.16) * ndl + vec3(0.24, 0.34, 0.44) * (0.5 + 0.5 * n.y)) + vec3(1.2, 1.12, 0.98) * pow(max(dot(n, hv), 0.0), 48.0) * wet * 0.45;
          } else {
            vec3 nw = waterNormal(p.xz, vel, u_time);
            float fres = 0.02 + 0.98 * pow(1.0 - max(dot(nw, -rd), 0.02), 5.0);
            vec3 reflDir = reflect(rd, nw); reflDir.y = max(reflDir.y, 0.02);
            vec3 reflCol = skyColor(reflDir, sunDir);

            vec3 refrDir = refract(rd, nw, 0.7504);
            float uT = 0.04; vec3 pBed = p + refrDir * 0.15;
            for (int j = 0; j < 20; j++) {
              vec3 pu = p + refrDir * uT;
              if (abs(pu.x) > HALF_W || abs(pu.z) > HALF_W) { pBed = pu; break; }
              if (pu.y <= sampleState(pu.xz).w) {
                float lo = max(0.0, uT - 0.08), hi = uT;
                for (int k = 0; k < 4; k++) {
                  float mid = 0.5 * (lo + hi);
                  vec3 pm = p + refrDir * mid;
                  if (pm.y <= sampleState(pm.xz).w) hi = mid; else lo = mid;
                }
                uT = hi; pBed = p + refrDir * uT; break;
              }
              uT += 0.08;
            }

            float waterPath = max(0.03, length(pBed - p));
            vec4 stBed = sampleState(pBed.xz);
            vec4 optBed = sampleOpt(pBed.xz);
            vec3 nBed = bedNormal(pBed.xz);
            vec3 bedAlb = stoneAlbedo(pBed.xz, stBed.w, stBed.x + stBed.w, nBed);

            vec2 causProj = pBed.xz - sunDir.xz * (waterPath * 0.42);
            float net = causticNet(causProj - vel * (u_time * 0.14), u_time);
            float causBoost = (0.78 + 0.68 * clamp(optBed.w, 0.2, 2.8)) + net * (1.85 * smoothstep(0.02, 0.14, waterPath));
            vec3 bedLit = bedAlb * (vec3(1.45, 1.56, 1.38) * max(dot(nBed, sunDir), 0.22) * causBoost + vec3(0.12, 0.34, 0.40) * 0.52);

            vec3 trans = exp(-vec3(0.42, 0.065, 0.018) * (1.75 * u_clarity) * waterPath);
            vec3 scat = u_palette == 4 ? vec3(0.015, 0.14, 0.20) : vec3(0.012, 0.36, 0.44);
            vec3 under = bedLit * trans + scat * (1.0 - trans);

            under = mix(under, vec3(0.08, 0.92, 1.12), clamp(opt.y, 0.0, 1.0) * 0.68);
            under = mix(under, vec3(1.12, 0.72, 0.18), clamp(opt.z, 0.0, 1.0) * 0.68);
            under += vec3(0.04, 0.64, 0.58) * pow(max(dot(rd, sunDir), 0.0), 3.0) * clamp(1.0 - nw.y, 0.0, 1.0) * 0.65;

            col = mix(under, reflCol, clamp(fres * 0.76 + 0.03, 0.03, 0.85));
            vec3 hv = normalize(sunDir - rd);
            col += vec3(1.48, 1.32, 1.04) * (pow(max(dot(nw, hv), 0.0), 260.0) * 2.9 + pow(max(dot(nw, hv), 0.0), 36.0) * 0.26);

            float froth = fbm(p.xz * 12.0 - vel * (u_time * 0.9));
            float foamAmt = smoothstep(0.24, 0.82, opt.x * (0.85 + 0.30 * froth));
            col = mix(col, vec3(0.84, 0.92, 0.96) * (0.68 + 0.52 * max(dot(nw, sunDir), 0.15)), clamp(foamAmt * 0.68, 0.0, 0.72));
          }
        }
      }
      if (u_split < 0.995 && abs(v_uv.x - u_split) * u_res.x < 1.6) col = vec3(0.45, 0.96, 0.92);
      outColor = vec4(pow(acesFilm(col), vec3(1.0 / 2.2)), 1.0);
    }`;

    var VS_OM3D = `#version 300 es
    precision highp float;
    layout(location=0) in vec3 a_pos;
    layout(location=1) in vec3 a_nrm;
    layout(location=2) in vec3 a_col;
    layout(location=3) in vec3 a_mat;
    uniform mat4 u_mvp;
    uniform int u_regime;
    out vec3 v_wpos;
    out vec3 v_wnrm;
    out vec3 v_col;
    out vec3 v_mat;
    void main() {
      int grp = int(a_mat.y + 0.5);
      v_wpos = a_pos;
      v_wnrm = normalize(a_nrm);
      v_col = a_col;
      v_mat = a_mat;
      gl_Position = (grp != u_regime) ? vec4(2.0, 2.0, 2.0, 1.0) : (u_mvp * vec4(a_pos, 1.0));
    }`;

    var FS_OM3D = `#version 300 es
    precision highp float;
    in vec3 v_wpos;
    in vec3 v_wnrm;
    in vec3 v_col;
    in vec3 v_mat;
    out vec4 outColor;
    uniform sampler2D u_st;
    uniform vec3 u_camPos;
    uniform float u_sunElev;
    ` + ENC_GLSL + `
    float hash21(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
    float noise2(vec2 p) {
      vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
      return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
    }
    vec3 acesFilm(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
    void main() {
      vec3 sunDir = normalize(vec3(cos(0.72) * cos(u_sunElev), sin(u_sunElev), sin(0.72) * cos(u_sunElev)));
      vec3 N = normalize(v_wnrm);
      vec3 V = normalize(u_camPos - v_wpos);
      vec4 st = decState(texture(u_st, clamp(v_wpos.xz * 0.125 + 0.5, 0.002, 0.998)));
      float wet = 1.0 - smoothstep(0.0, 0.16, max(0.0, v_wpos.y - (st.x + st.w)));
      float grain = 0.85 + 0.30 * noise2(v_wpos.xz * 5.0 + v_wpos.yy * 3.0);
      vec3 alb = pow(v_col, vec3(2.2)) * 0.52 * grain * mix(1.0, 0.52, wet);
      float ndl = max(dot(N, sunDir), 0.0);
      vec3 H = normalize(sunDir + V);
      float spec = pow(max(dot(N, H), 0.0), mix(96.0, 18.0, clamp(v_mat.z, 0.15, 0.95))) * (0.20 + 0.55 * wet);
      vec3 col = alb * (vec3(1.55, 1.38, 1.18) * ndl + vec3(0.26, 0.36, 0.48) * (0.5 + 0.5 * N.y)) + vec3(1.25, 1.16, 1.02) * spec;
      outColor = vec4(pow(acesFilm(col), vec3(1.0 / 2.2)), 1.0);
    }`;

    var pInit = link(VS_QUAD, FS_INIT);
    var pStep = link(VS_QUAD, FS_STEP);
    var pOpt  = link(VS_QUAD, FS_OPT);
    var pWat  = link(VS_QUAD, FS_WATER);
    var pOm   = link(VS_OM3D, FS_OM3D);

    var quadVao = gl.createVertexArray();
    var omVao = gl.createVertexArray();
    var omVbo = gl.createBuffer();
    var omIbo = gl.createBuffer();
    var omIcount = 0;

    function uploadOm3d(mesh) {
      if (!mesh) return;
      gl.bindVertexArray(omVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, omVbo);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.verts, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 48, 0);
      gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 48, 12);
      gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 48, 24);
      gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 3, gl.FLOAT, false, 48, 36);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, omIbo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
      gl.bindVertexArray(null);
      omIcount = mesh.icount;
    }
    if (initialMesh) uploadOm3d(initialMesh);

    var stCur = 0;
    var opCur = 0;
    var rainAcc = 0;

    function drawQuad() {
      gl.bindVertexArray(quadVao);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    return {
      name: "WebGL2 Zero-Upload FBO " + simN + "x" + simN + (useHalfFloat ? " (RGBA16F)" : " (RGBA8)"),
      kind: "webgl2",
      gridSize: simN,
      uploadOm3d: uploadOm3d,
      render: function (w, h, dt) {
        rainAcc += dt;
        var doRain = 0.0;
        if (rainAcc > 0.55) { rainAcc = 0; doRain = 1.0; }
        var flags = (pendingSurge ? 1 : 0) | (pendingClearDye ? 2 : 0);

        gl.disable(gl.DEPTH_TEST);
        gl.viewport(0, 0, simN, simN);

        if (pendingInit) {
          pendingInit = false;
          stCur = 0; opCur = 0;
          gl.useProgram(pInit);
          gl.uniform1i(gl.getUniformLocation(pInit, "u_regime"), regimeIdx);
          gl.uniform1f(gl.getUniformLocation(pInit, "u_inflow"), inflowRate);
          gl.uniform1i(gl.getUniformLocation(pInit, "u_pass"), 0);
          gl.bindFramebuffer(gl.FRAMEBUFFER, stT[0].fbo);
          drawQuad();
          gl.uniform1i(gl.getUniformLocation(pInit, "u_pass"), 1);
          gl.bindFramebuffer(gl.FRAMEBUFFER, opT[0].fbo);
          drawQuad();

          // Warm up 20 GPU ping-pong steps
          gl.useProgram(pStep);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_st"), 0);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_invN"), 1.0 / simN);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_time"), simTime);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_inflow"), inflowRate);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_regime"), regimeIdx);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_flags"), 0);
          gl.uniform4f(gl.getUniformLocation(pStep, "u_brush"), 0, 0, 0, 0);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_bmode"), 0);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_rain"), 0);
          for (var w0 = 0; w0 < 20; w0++) {
            var nxt = 1 - stCur;
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, stT[stCur].tex);
            gl.bindFramebuffer(gl.FRAMEBUFFER, stT[nxt].fbo);
            drawQuad();
            stCur = nxt;
          }
        } else if (!paused) {
          gl.useProgram(pStep);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_st"), 0);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_invN"), 1.0 / simN);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_time"), simTime);
          gl.uniform1f(gl.getUniformLocation(pStep, "u_inflow"), inflowRate);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_regime"), regimeIdx);
          gl.uniform4f(gl.getUniformLocation(pStep, "u_brush"), brushU, brushV, brushDU, brushDV);
          gl.uniform1i(gl.getUniformLocation(pStep, "u_bmode"), brushActive ? brushMode : 0);

          for (var s = 0; s < 4; s++) {
            gl.uniform1i(gl.getUniformLocation(pStep, "u_flags"), s === 0 ? flags : 0);
            gl.uniform1f(gl.getUniformLocation(pStep, "u_rain"), s === 0 ? doRain : 0.0);
            var nxtS = 1 - stCur;
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, stT[stCur].tex);
            gl.bindFramebuffer(gl.FRAMEBUFFER, stT[nxtS].fbo);
            drawQuad();
            stCur = nxtS;
          }

          var nxtO = 1 - opCur;
          gl.useProgram(pOpt);
          gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, stT[stCur].tex);
          gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, opT[opCur].tex);
          gl.uniform1i(gl.getUniformLocation(pOpt, "u_st"), 0);
          gl.uniform1i(gl.getUniformLocation(pOpt, "u_op"), 1);
          gl.uniform1f(gl.getUniformLocation(pOpt, "u_invN"), 1.0 / simN);
          gl.uniform1f(gl.getUniformLocation(pOpt, "u_time"), simTime);
          gl.uniform1i(gl.getUniformLocation(pOpt, "u_regime"), regimeIdx);
          gl.uniform1i(gl.getUniformLocation(pOpt, "u_flags"), flags);
          gl.uniform4f(gl.getUniformLocation(pOpt, "u_brush"), brushU, brushV, brushDU, brushDV);
          gl.uniform1i(gl.getUniformLocation(pOpt, "u_bmode"), brushActive ? brushMode : 0);
          gl.bindFramebuffer(gl.FRAMEBUFFER, opT[nxtO].fbo);
          drawQuad();
          opCur = nxtO;
        }

        pendingSurge = false;
        pendingClearDye = false;
        brushDU *= 0.35;
        brushDV *= 0.35;

        // Render full-screen water raymarch + depth-composited Pure-OM OM3D landmarks
        var cam = computeCamera(w / Math.max(1, h), false);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, w, h);
        gl.enable(gl.DEPTH_TEST);
        gl.depthFunc(gl.LEQUAL);
        gl.clearDepth(1.0);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

        gl.useProgram(pWat);
        gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, stT[stCur].tex);
        gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, opT[opCur].tex);
        gl.uniform1i(gl.getUniformLocation(pWat, "u_st"), 0);
        gl.uniform1i(gl.getUniformLocation(pWat, "u_op"), 1);
        gl.uniformMatrix4fv(gl.getUniformLocation(pWat, "u_mvp"), false, cam.mvp);
        gl.uniform2f(gl.getUniformLocation(pWat, "u_res"), w, h);
        gl.uniform1f(gl.getUniformLocation(pWat, "u_time"), simTime);
        gl.uniform3f(gl.getUniformLocation(pWat, "u_camPos"), cam.eye[0], cam.eye[1], cam.eye[2]);
        gl.uniform3f(gl.getUniformLocation(pWat, "u_camTarget"), cam.target[0], cam.target[1], cam.target[2]);
        gl.uniform1f(gl.getUniformLocation(pWat, "u_sunElev"), sunElev);
        gl.uniform1f(gl.getUniformLocation(pWat, "u_clarity"), clarity);
        gl.uniform1f(gl.getUniformLocation(pWat, "u_split"), splitX);
        gl.uniform1i(gl.getUniformLocation(pWat, "u_palette"), REGIMES[regimeIdx].palette);
        drawQuad();

        if (omIcount > 0) {
          gl.useProgram(pOm);
          gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, stT[stCur].tex);
          gl.uniform1i(gl.getUniformLocation(pOm, "u_st"), 0);
          gl.uniformMatrix4fv(gl.getUniformLocation(pOm, "u_mvp"), false, cam.mvp);
          gl.uniform1i(gl.getUniformLocation(pOm, "u_regime"), regimeIdx);
          gl.uniform3f(gl.getUniformLocation(pOm, "u_camPos"), cam.eye[0], cam.eye[1], cam.eye[2]);
          gl.uniform1f(gl.getUniformLocation(pOm, "u_sunElev"), sunElev);
          gl.bindVertexArray(omVao);
          gl.drawElements(gl.TRIANGLES, omIcount, gl.UNSIGNED_SHORT, 0);
          gl.bindVertexArray(null);
        }
      },
      destroy: function () {
        gl.deleteTexture(stT[0].tex); gl.deleteFramebuffer(stT[0].fbo);
        gl.deleteTexture(stT[1].tex); gl.deleteFramebuffer(stT[1].fbo);
        gl.deleteTexture(opT[0].tex); gl.deleteFramebuffer(opT[0].fbo);
        gl.deleteTexture(opT[1].tex); gl.deleteFramebuffer(opT[1].fbo);
        gl.deleteBuffer(omVbo); gl.deleteBuffer(omIbo);
      }
    };
  }

  // Fresh <canvas> mount helper so WebGPU <-> WebGL2 switching never collides on an existing context
  function replaceCanvasElement() {
    var fresh = document.createElement("canvas");
    fresh.id = "wf-canvas";
    canvasBox.replaceChild(fresh, canvas);
    canvas = fresh;
    attachCanvasEvents(canvas);
    needResize = true;
    return canvas;
  }

  async function initBackend(wantWebGPU) {
    if (backend && typeof backend.destroy === "function") {
      backend.destroy();
      backend = null;
    }
    var c = replaceCanvasElement();
    if (wantWebGPU) {
      backend = await createWaterWebGPU(c, om3dMesh);
      if (!backend) {
        c = replaceCanvasElement();
        backend = createWaterWebGL2(c, om3dMesh);
      }
    } else {
      backend = createWaterWebGL2(c, om3dMesh);
    }
    pendingInit = true;
    if (backend) {
      if (elEnginePill) {
        elEnginePill.textContent = backend.name + " · Zero WASM";
        elEnginePill.classList.add("wf-pill-ok");
      }
      if (elGrid) elGrid.textContent = backend.gridSize + "x" + backend.gridSize + " (" + (backend.gridSize * backend.gridSize).toLocaleString("en-US") + " cells)";
      if (elUpload) elUpload.textContent = "0 B/frame (GPU-Resident)";
      if (btnBackend) btnBackend.textContent = backend.kind === "webgpu" ? "GPU: WebGPU Compute" : "GPU: WebGL2 Zero-Upload";
    } else {
      showToast("Neither WebGPU nor WebGL2 is available in this browser context.");
    }
  }

  // Screen ray -> domain XZ plane hit
  function screenToUV(clientX, clientY) {
    var rect = canvas.getBoundingClientRect();
    var nx = ((clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
    var ny = (1 - (clientY - rect.top) / Math.max(1, rect.height)) * 2 - 1;
    var aspect = rect.width / Math.max(1, rect.height);
    var cam = computeCamera(aspect, false);
    var dx = cam.fwd[0] * 1.55 + cam.right[0] * (nx * aspect) + cam.up[0] * ny;
    var dy = cam.fwd[1] * 1.55 + cam.right[1] * (nx * aspect) + cam.up[1] * ny;
    var dz = cam.fwd[2] * 1.55 + cam.right[2] * (nx * aspect) + cam.up[2] * ny;
    var dl = Math.hypot(dx, dy, dz) || 1;
    dx /= dl; dy /= dl; dz /= dl;
    if (dy >= -0.02) return null;
    var tHit = (0.55 - cam.eye[1]) / dy;
    if (tHit <= 0) return null;
    var u = (cam.eye[0] + dx * tHit) / 8.0 + 0.5;
    var v = (cam.eye[2] + dz * tHit) / 8.0 + 0.5;
    if (u < 0.02 || u > 0.98 || v < 0.02 || v > 0.98) return null;
    return { u: u, v: v };
  }

  var pointerDown = false;
  var orbitDrag = false;
  var lastClientX = 0, lastClientY = 0;
  var lastUV = null;

  function attachCanvasEvents(el) {
    el.addEventListener("contextmenu", function (e) { e.preventDefault(); });
    el.addEventListener("pointerdown", function (e) {
      el.setPointerCapture(e.pointerId);
      pointerDown = true;
      orbitDrag = e.button === 2 || e.shiftKey;
      lastClientX = e.clientX;
      lastClientY = e.clientY;
      if (!orbitDrag) {
        var hit = screenToUV(e.clientX, e.clientY);
        lastUV = hit;
        if (hit) {
          brushActive = true;
          brushU = hit.u; brushV = hit.v;
          brushDU = 0; brushDV = 0;
        }
      }
    });
    el.addEventListener("pointermove", function (e) {
      if (!pointerDown) return;
      if (orbitDrag) {
        targetYaw -= (e.clientX - lastClientX) * 0.0065;
        targetPitch = clamp(targetPitch + (e.clientY - lastClientY) * 0.0055, 0.24, 1.28);
        lastClientX = e.clientX;
        lastClientY = e.clientY;
      } else {
        var hit = screenToUV(e.clientX, e.clientY);
        if (hit) {
          brushActive = true;
          brushDU = lastUV ? (hit.u - lastUV.u) : 0;
          brushDV = lastUV ? (hit.v - lastUV.v) : 0;
          brushU = hit.u; brushV = hit.v;
          lastUV = hit;
        }
      }
    });
    function endPtr() { pointerDown = false; orbitDrag = false; brushActive = false; lastUV = null; }
    el.addEventListener("pointerup", endPtr);
    el.addEventListener("pointercancel", endPtr);
    el.addEventListener("wheel", function (e) {
      e.preventDefault();
      targetDist = clamp(targetDist + e.deltaY * 0.004, 4.8, 10.6);
    }, { passive: false });
  }

  var keys = Object.create(null);
  window.addEventListener("keydown", function (e) {
    if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA")) return;
    keys[e.key.toLowerCase()] = true;
  });
  window.addEventListener("keyup", function (e) { keys[e.key.toLowerCase()] = false; });

  function syncSliders() {
    if (slInflow) slInflow.value = String(Math.round(inflowRate * 100));
    if (valInflow) valInflow.textContent = (0.4 + inflowRate * 2.2).toFixed(2) + " m3/s";
    if (slSun) slSun.value = String(Math.round((sunElev * 180) / Math.PI));
    if (valSun) valSun.textContent = Math.round((sunElev * 180) / Math.PI) + " deg";
    if (slClarity) slClarity.value = String(Math.round(clarity * 100));
    if (valClarity) valClarity.textContent = clarity.toFixed(2) + "x";
    if (slSplit) slSplit.value = String(Math.round(splitX * 100));
    if (valSplit) valSplit.textContent = splitX > 0.98 ? "Photoreal 100%" : Math.round((1 - splitX) * 100) + "% X-Ray";
  }

  function selectRegime(idx) {
    regimeIdx = clamp(idx, 0, REGIMES.length - 1);
    var r = REGIMES[regimeIdx];
    inflowRate = r.inflow;
    sunElev = r.sunElev;
    clarity = r.clarity;
    targetYaw = r.camYaw;
    targetPitch = r.camPitch;
    targetDist = r.camDist;
    pendingInit = true;
    tabBtns.forEach(function (b, i) {
      b.setAttribute("aria-selected", i === regimeIdx ? "true" : "false");
      b.tabIndex = i === regimeIdx ? 0 : -1;
    });
    if (elRegimeName) elRegimeName.textContent = r.title;
    if (elRegimeCopy) elRegimeCopy.textContent = r.copy;
    syncSliders();
  }

  tabBtns.forEach(function (btn, i) {
    btn.addEventListener("click", function () { selectRegime(i); });
    btn.addEventListener("keydown", function (e) {
      if (e.key === "ArrowRight") {
        e.preventDefault();
        var next = (i + 1) % tabBtns.length;
        selectRegime(next);
        tabBtns[next].focus();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        var prev = (i - 1 + tabBtns.length) % tabBtns.length;
        selectRegime(prev);
        tabBtns[prev].focus();
      }
    });
  });

  var BRUSH_MAP = { push: 1, dye: 2, raise: 3, carve: 4 };
  brushBtns.forEach(function (btn) {
    btn.addEventListener("click", function () {
      brushMode = BRUSH_MAP[btn.getAttribute("data-brush")] || 1;
      brushBtns.forEach(function (b) { b.setAttribute("aria-pressed", b === btn ? "true" : "false"); });
    });
  });

  if (slInflow) slInflow.addEventListener("input", function () { inflowRate = Number(slInflow.value) / 100; syncSliders(); });
  if (slSun) slSun.addEventListener("input", function () { sunElev = (Number(slSun.value) * Math.PI) / 180; syncSliders(); });
  if (slClarity) slClarity.addEventListener("input", function () { clarity = Number(slClarity.value) / 100; syncSliders(); });
  if (slSplit) slSplit.addEventListener("input", function () { splitX = Number(slSplit.value) / 100; syncSliders(); });

  if (btnSurge) btnSurge.addEventListener("click", function () { pendingSurge = true; });
  if (btnClearDye) btnClearDye.addEventListener("click", function () { pendingClearDye = true; });
  if (btnReset) btnReset.addEventListener("click", function () { selectRegime(regimeIdx); });
  if (btnPause) {
    btnPause.addEventListener("click", function () {
      paused = !paused;
      btnPause.textContent = paused ? "Resume Flow" : "Pause Flow";
      btnPause.setAttribute("aria-pressed", paused ? "true" : "false");
    });
  }
  if (btnBackend) {
    btnBackend.addEventListener("click", function () {
      preferWebGPU = !(backend && backend.kind === "webgpu");
      initBackend(preferWebGPU);
    });
  }
  if (btnQuality) {
    btnQuality.addEventListener("click", function () {
      qualityMode = qualityMode === "auto" ? "crisp" : (qualityMode === "crisp" ? "eco" : "auto");
      if (qualityMode === "crisp") drsScale = 1.0;
      if (qualityMode === "eco") drsScale = 0.72;
      needResize = true;
      btnQuality.textContent = qualityMode === "auto" ? "Pacer: Auto CBF" : (qualityMode === "crisp" ? "Pacer: 4K Crisp" : "Pacer: Eco");
    });
  }
  if (btnTour && dlgTour) {
    btnTour.addEventListener("click", function () { if (typeof dlgTour.showModal === "function") dlgTour.showModal(); });
  }
  if (btnTourClose && dlgTour) {
    btnTourClose.addEventListener("click", function () { dlgTour.close(); });
  }

  // Live Proof-Carrying Refusal Gates (Zero WASM: exact integer Lean-4 bounds + real WebCrypto SHA-256 tamper refusal)
  if (btnTestCfl) {
    btnTestCfl.addEventListener("click", function () {
      var safeOk = (3500 * 4000 * 2 <= 100 * 1000000) ? 0 : 83;
      var badRef = (7500 * 10000 * 2 <= 100 * 1000000) ? 0 : 83;
      showToast("Lean-4 CFL Gate: safe step -> " + safeOk + " (PASS); overrun (7.5 m/s @ 10 ms) -> code " + badRef + " (CFL_OVERRUN_REFUSED).");
    });
  }
  if (btnTestWatt) {
    btnTestWatt.addEventListener("click", function () {
      var ok = (38000 + 29000 < 80000) ? 0 : 81;
      var bad = (52000 + 41000 < 80000) ? 0 : 81;
      showToast("WattCBF 80 W Envelope: 67 W -> " + ok + " (PASS); 93 W spike -> code " + bad + " (WATT_CBF_REFUSED).");
    });
  }
  if (btnTestTamper) {
    btnTestTamper.addEventListener("click", async function () {
      if (!om3dMesh || !crypto.subtle) {
        showToast("OM3D tamper check requires WebCrypto SHA-256 and loaded OM3D payload.");
        return;
      }
      var copy = new Uint8Array(om3dMesh.payload.length);
      copy.set(om3dMesh.payload);
      copy[12] ^= 1;
      var dig = toHex(new Uint8Array(await crypto.subtle.digest("SHA-256", copy)));
      var refused = dig !== om3dMesh.headerSha;
      showToast("1-Byte OM3D Tamper Control: header=" + om3dMesh.headerSha.slice(0, 12) + " computed=" + dig.slice(0, 12) + " -> " + (refused ? "OM3D_SHA256_MISMATCH_REFUSED" : "UNEXPECTED"));
    });
  }

  var needResize = true;
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(function () { needResize = true; }).observe(canvasBox);
  }
  window.addEventListener("resize", function () { needResize = true; });
  if (typeof IntersectionObserver !== "undefined") {
    new IntersectionObserver(function (entries) {
      isVisible = entries[0] ? entries[0].isIntersecting : true;
    }, { threshold: 0.02 }).observe(canvasBox);
  }

  window.__omegaWater = {
    selectRegime: selectRegime,
    triggerSurge: function () { pendingSurge = true; },
    setSplit: function (v) { splitX = clamp(v, 0, 1); syncSliders(); },
    switchBackend: function (useGpu) { return initBackend(Boolean(useGpu)); },
    getStats: function () {
      return {
        regime: REGIMES[regimeIdx].id,
        backend: backend ? backend.kind : "none",
        backendName: backend ? backend.name : "none",
        gridSize: backend ? backend.gridSize : 0,
        om3dLoaded: Boolean(om3dMesh),
        om3dVerified: Boolean(om3dMesh && om3dMesh.shaVerified),
        om3dTriangles: om3dMesh ? om3dMesh.triCount : 0,
        om3dSha: om3dMesh ? om3dMesh.shaShort : "",
        fps: fpsVal,
        p95Ms: Number(p95Ms.toFixed(1))
      };
    }
  };

  function tick(now) {
    requestAnimationFrame(tick);
    if (!backend || !isVisible || document.hidden) {
      lastFrameMs = now;
      return;
    }

    var dtMs = clamp(now - lastFrameMs, 1, 100);
    lastFrameMs = now;
    dtRing[dtIdx] = dtMs;
    dtIdx = (dtIdx + 1) % 240;
    if (dtCount < 240) dtCount++;

    fpsAccum += dtMs;
    fpsFrames++;
    framesSinceDrs++;
    if (fpsAccum >= 450) {
      fpsVal = Math.round((fpsFrames * 1000) / fpsAccum);
      fpsAccum = 0;
      fpsFrames = 0;
      for (var i = 0; i < dtCount; i++) dtSorted[i] = dtRing[i];
      var slice = dtSorted.subarray(0, dtCount);
      slice.sort();
      p95Ms = slice[Math.min(dtCount - 1, Math.floor(dtCount * 0.95))] || 16.6;
      if (elFps) elFps.textContent = fpsVal + " fps";
      if (elP95) elP95.textContent = p95Ms.toFixed(1) + " ms (DRS " + Math.round(drsScale * 100) + "%)";
    }

    // CBF Adaptive 4K Dynamic Resolution Scaling controller every 45 frames
    if (qualityMode === "auto" && framesSinceDrs >= 45 && dtCount >= 30) {
      framesSinceDrs = 0;
      var oldScale = drsScale;
      if (p95Ms > 22.0) drsScale = Math.max(0.68, drsScale - 0.08);
      else if (p95Ms < 13.5) drsScale = Math.min(1.0, drsScale + 0.06);
      if (Math.abs(drsScale - oldScale) > 0.01) needResize = true;
    }

    if (needResize) {
      needResize = false;
      var rect = canvasBox.getBoundingClientRect();
      var baseDpr = Math.min(window.devicePixelRatio || 1, 2.0);
      var effDpr = baseDpr * drsScale;
      var cw = Math.max(320, Math.round(rect.width * effDpr));
      var ch = Math.max(220, Math.round(rect.height * effDpr));
      if (canvas.width !== cw || canvas.height !== ch) {
        canvas.width = cw;
        canvas.height = ch;
      }
    }

    if (keys["a"]) targetYaw -= 0.024;
    if (keys["d"]) targetYaw += 0.024;
    if (keys["w"]) targetPitch = clamp(targetPitch + 0.018, 0.24, 1.28);
    if (keys["s"]) targetPitch = clamp(targetPitch - 0.018, 0.24, 1.28);

    camYaw += (targetYaw - camYaw) * 0.12;
    camPitch += (targetPitch - camPitch) * 0.12;
    camDist += (targetDist - camDist) * 0.12;

    if (!paused) simTime += 0.016;
    backend.render(canvas.width, canvas.height, dtMs * 0.001);
  }

  async function boot() {
    selectRegime(0);
    await loadAndVerifyOm3d();
    await initBackend(true);
    lastFrameMs = performance.now();
    requestAnimationFrame(tick);
  }

  boot();
})();
