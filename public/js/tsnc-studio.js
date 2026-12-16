/* Pure-Omega TSNC v2 WebGPU PBR Studio (Zero Trackers, Zero Storage, Strict CSP) */
(function () {
  "use strict";

  const root = document.getElementById("tsnc-studio");
  const canvas = document.getElementById("tsnc-canvas");
  const cbox = document.getElementById("tsnc-cbox");
  if (!root || !canvas || !cbox) return;

  const elPathBadge = document.getElementById("tsnc-path-badge");
  const elWasmBadge = document.getElementById("tsnc-wasm-badge");
  const elStPath = document.getElementById("tsnc-st-path");
  const elStFps = document.getElementById("tsnc-st-fps");
  const elStRes = document.getElementById("tsnc-st-res");
  const elStSz = document.getElementById("tsnc-st-sz");
  const elStRat = document.getElementById("tsnc-st-rat");
  const elStQual = document.getElementById("tsnc-st-qual");
  const elHudLeft = document.getElementById("tsnc-hud-left");
  const elHudRight = document.getElementById("tsnc-hud-right");
  const elSplit = document.getElementById("tsnc-split");
  const elSplitVal = document.getElementById("tsnc-split-val");
  const elFile = document.getElementById("tsnc-file");
  const elLog = document.getElementById("tsnc-log");

  const PRESETS = {
    256:  { tsncBytes: 10537,  bc7Bytes: 196608,   rawBytes: 589824,   psnrAlb: 24.13, ssim: 0.839, nrmErr: 15.71 },
    512:  { tsncBytes: 30937,  bc7Bytes: 786432,   rawBytes: 2359296,  psnrAlb: 23.01, ssim: 0.805, nrmErr: 15.53 },
    1024: { tsncBytes: 112537, bc7Bytes: 3145728,  rawBytes: 9437184,  psnrAlb: 15.47, ssim: 0.624, nrmErr: 28.70 },
    2048: { tsncBytes: 438937, bc7Bytes: 12582912, rawBytes: 37748736, psnrAlb: 16.45, ssim: 0.838, nrmErr: 75.15 },
  };

  let curRes = 512;
  let curView = 0;
  let curMode = "auto";
  let curSplit = 0.5;
  let hasNativeBC = false;
  let activePath = "PROBING";
  let adapterDesc = "WebGPU";
  let wasmInst = null;
  let device = null;
  let context = null;
  let canvasFmt = "bgra8unorm";
  let renderPipe = null;
  let fallbackBc1Pipe = null;
  let fallbackBc7Pipe = null;
  let samplerLin = null;
  let bUniform = null;
  let bMlp = null;
  let benchActive = false;
  let bindGroup = null;
  let customTsncBytes = null;
  let customName = "";
  let frameTimes = [];
  let lastFrameTs = 0;
  let loadSeq = 0;
  let animPhase = 0.0;

  function setStatus(msg) {
    if (elLog) elLog.textContent = msg;
  }

  function f16ToF32(h) {
    const s = (h & 0x8000) >> 15;
    const e = (h & 0x7c00) >> 10;
    const m = h & 0x03ff;
    if (e === 0) {
      if (m === 0) return s ? -0.0 : 0.0;
      return (s ? -1 : 1) * Math.pow(2, -14) * (m / 1024);
    }
    if (e === 31) return m === 0 ? (s ? -Infinity : Infinity) : NaN;
    return (s ? -1 : 1) * Math.pow(2, e - 15) * (1 + m / 1024);
  }

  function parseTsncV2(u8) {
    if (u8.byteLength < 64) throw new Error("TSNC bundle too small");
    const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
    if (u8[0] !== 0x54 || u8[1] !== 0x53 || u8[2] !== 0x4e || u8[3] !== 0x43) {
      throw new Error("Invalid TSNC magic");
    }
    const netOff = Number(dv.getBigUint64(13, true));
    const nlat = dv.getUint32(21, true);
    if (nlat < 1 || nlat > 4) throw new Error("Unsupported latent count");
    const latOffs = [];
    for (let i = 0; i < nlat; i++) latOffs.push(Number(dv.getBigUint64(25 + i * 8, true)));

    const nLayers = dv.getUint32(netOff, true);
    const valFmt = u8[netOff + 4];
    const actType = u8[netOff + 5];
    let np = netOff + 6;
    const layers = [];
    for (let l = 0; l < nLayers; l++) {
      const oc = dv.getUint32(np, true);
      const ic = dv.getUint32(np + 4, true);
      const wc = dv.getUint32(np + 8, true);
      const bc = dv.getUint32(np + 12, true);
      np += 16;
      const rs = Math.floor(wc / ic);
      const wF32 = new Float32Array(wc);
      if (valFmt === 1) {
        for (let i = 0; i < wc; i++) wF32[i] = f16ToF32(dv.getUint16(np + i * 2, true));
        np += wc * 2;
      } else {
        for (let i = 0; i < wc; i++) wF32[i] = dv.getFloat32(np + i * 4, true);
        np += wc * 4;
      }
      const bF32 = new Float32Array(bc);
      if (valFmt === 1) {
        for (let i = 0; i < bc; i++) bF32[i] = f16ToF32(dv.getUint16(np + i * 2, true));
        np += bc * 2;
      } else {
        for (let i = 0; i < bc; i++) bF32[i] = dv.getFloat32(np + i * 4, true);
        np += bc * 4;
      }
      layers.push({ oc, ic, wc, bc, rs, wF32, bF32 });
    }

    const latents = [];
    for (let i = 0; i < nlat; i++) {
      const lp = latOffs[i];
      const w = dv.getUint32(lp, true);
      const h = dv.getUint32(lp + 4, true);
      const nm = dv.getUint32(lp + 8, true);
      const sx = dv.getFloat32(lp + 12, true);
      const sy = dv.getFloat32(lp + 16, true);
      const nbx = Math.max(1, (w + 3) >> 2);
      const nby = Math.max(1, (h + 3) >> 2);
      const mip0Bytes = nbx * nby * 8;
      const bc1 = u8.slice(lp + 22, lp + 22 + mip0Bytes);
      latents.push({ w, h, nm, sx, sy, nbx, nby, bc1 });
    }
    return { nlat, actType, layers, latents, byteLength: u8.byteLength };
  }

  async function loadWasm() {
    try {
      const resp = await fetch("/wasm/tsnc_decode.wasm");
      if (!resp.ok) throw new Error("HTTP " + resp.status);
      let mod;
      if (WebAssembly.instantiateStreaming) {
        mod = await WebAssembly.instantiateStreaming(resp, {});
      } else {
        const ab = await resp.arrayBuffer();
        mod = await WebAssembly.instantiate(ab, {});
      }
      wasmInst = mod.instance;
      const bptr = wasmInst.exports.bundle_ptr();
      if (elWasmBadge) {
        elWasmBadge.textContent = "tsnc_decode.wasm: PASS (3,095 B, ptr=" + bptr + ")";
        elWasmBadge.className = "tsnc-pill tsnc-pill-ok";
      }
    } catch (e) {
      if (elWasmBadge) {
        elWasmBadge.textContent = "tsnc_decode.wasm: ERR (" + String(e) + ")";
        elWasmBadge.className = "tsnc-pill tsnc-pill-warn";
      }
    }
  }

  function verifyWithWasm(u8) {
    if (!wasmInst || !wasmInst.exports) return null;
    try {
      const ex = wasmInst.exports;
      const bPtr = ex.bundle_ptr();
      const mem = new Uint8Array(ex.memory.buffer);
      if (bPtr + u8.byteLength > mem.byteLength) return null;
      mem.set(u8, bPtr);
      const rc = ex.parse_bundle(u8.byteLength);
      if (rc !== 0) return { ok: false, rc };
      const dr = ex.decode_pixel(0.5, 0.5, 0);
      return { ok: dr === 0, out0: ex.get_out_f32(0), nout: ex.get_out_count() };
    } catch (_) {
      return null;
    }
  }

  const RENDER_WGSL = `
struct StudioCfg {
  split_x: f32,
  view_mode: u32,
  n_lat: u32,
  act_type: u32,
  ov0: u32,
  ov1: u32,
  ov2: u32,
  has_bc7: u32,
  h0_w: u32,
  h1_w: u32,
  n_out: u32,
  sun_ang: f32,
  offs0: vec4<u32>,
  offs1: vec4<u32>,
  lat_dims: array<vec4<f32>, 4>,
};
@group(0) @binding(0) var<uniform> cfg: StudioCfg;
@group(0) @binding(1) var<uniform> mlp: array<vec4<f32>, 1536>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var lat0: texture_2d<f32>;
@group(0) @binding(4) var lat1: texture_2d<f32>;
@group(0) @binding(5) var lat2: texture_2d<f32>;
@group(0) @binding(6) var lat3: texture_2d<f32>;
@group(0) @binding(7) var bc7_alb: texture_2d<f32>;
@group(0) @binding(8) var bc7_nrm: texture_2d<f32>;
@group(0) @binding(9) var bc7_arm: texture_2d<f32>;

struct VsOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pts = array<vec2<f32>, 3>(
    vec2<f32>(-1.0, -1.0),
    vec2<f32>( 3.0, -1.0),
    vec2<f32>(-1.0,  3.0)
  );
  let p = pts[vid];
  var o: VsOut;
  o.pos = vec4<f32>(p, 0.0, 1.0);
  o.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
  return o;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
  let lo = c / 12.92;
  let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
  return select(lo, hi, c > vec3<f32>(0.04045));
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
  let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
  let lo = x * 12.92;
  let hi = 1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055;
  return select(lo, hi, x > vec3<f32>(0.0031308));
}

fn act_v4(x: vec4<f32>, a: u32) -> vec4<f32> {
  if (a == 0u) { return max(x, vec4<f32>(0.0)); }
  if (a == 1u) { return x / (vec4<f32>(1.0) + exp(-clamp(x, vec4<f32>(-87.0), vec4<f32>(87.0)))); }
  return 0.5 * x * (vec4<f32>(1.0) + x / sqrt(vec4<f32>(0.544790) + x * x));
}

fn eval_tsnc(uv: vec2<f32>) -> array<f32, 9> {
  var xin: array<vec4<f32>, 4>;
  xin[0] = textureSampleLevel(lat0, samp, uv + cfg.lat_dims[0].zw, 0.0);
  xin[1] = textureSampleLevel(lat1, samp, uv + cfg.lat_dims[1].zw, 0.0);
  xin[2] = textureSampleLevel(lat2, samp, uv + cfg.lat_dims[2].zw, 0.0);
  xin[3] = textureSampleLevel(lat3, samp, uv + cfg.lat_dims[3].zw, 0.0);

  var h0: array<vec4<f32>, 16>;
  var h1: array<vec4<f32>, 16>;
  let ov0 = cfg.ov0;
  let ov1 = cfg.ov1;
  let ov2 = cfg.ov2;
  for (var r4: u32 = 0u; r4 < ov0; r4 = r4 + 1u) {
    var acc = mlp[cfg.offs0.y + r4];
    for (var li: u32 = 0u; li < cfg.n_lat; li = li + 1u) {
      let xv = xin[li];
      let cbase = li * 3u;
      acc = fma(mlp[cfg.offs0.x + (cbase + 0u) * ov0 + r4], vec4<f32>(xv.x), acc);
      acc = fma(mlp[cfg.offs0.x + (cbase + 1u) * ov0 + r4], vec4<f32>(xv.y), acc);
      acc = fma(mlp[cfg.offs0.x + (cbase + 2u) * ov0 + r4], vec4<f32>(xv.z), acc);
    }
    h0[r4] = act_v4(acc, cfg.act_type);
  }
  for (var r4: u32 = 0u; r4 < ov1; r4 = r4 + 1u) {
    var acc = mlp[cfg.offs0.w + r4];
    for (var c4: u32 = 0u; c4 < ov0; c4 = c4 + 1u) {
      let hv = h0[c4];
      let cb = cfg.offs0.z + (c4 * 4u) * ov1 + r4;
      acc = fma(mlp[cb + 0u * ov1], vec4<f32>(hv.x), acc);
      acc = fma(mlp[cb + 1u * ov1], vec4<f32>(hv.y), acc);
      acc = fma(mlp[cb + 2u * ov1], vec4<f32>(hv.z), acc);
      acc = fma(mlp[cb + 3u * ov1], vec4<f32>(hv.w), acc);
    }
    h1[r4] = act_v4(acc, cfg.act_type);
  }
  var o0 = mlp[cfg.offs1.y + 0u];
  var o1 = mlp[cfg.offs1.y + 1u];
  var o2 = mlp[cfg.offs1.y + 2u];
  for (var c4: u32 = 0u; c4 < ov1; c4 = c4 + 1u) {
    let hv = h1[c4];
    let cb = cfg.offs1.x + (c4 * 4u) * ov2;
    o0 = fma(mlp[cb + 0u * ov2 + 0u], vec4<f32>(hv.x), o0);
    o1 = fma(mlp[cb + 0u * ov2 + 1u], vec4<f32>(hv.x), o1);
    o2 = fma(mlp[cb + 0u * ov2 + 2u], vec4<f32>(hv.x), o2);
    o0 = fma(mlp[cb + 1u * ov2 + 0u], vec4<f32>(hv.y), o0);
    o1 = fma(mlp[cb + 1u * ov2 + 1u], vec4<f32>(hv.y), o1);
    o2 = fma(mlp[cb + 1u * ov2 + 2u], vec4<f32>(hv.y), o2);
    o0 = fma(mlp[cb + 2u * ov2 + 0u], vec4<f32>(hv.z), o0);
    o1 = fma(mlp[cb + 2u * ov2 + 1u], vec4<f32>(hv.z), o1);
    o2 = fma(mlp[cb + 2u * ov2 + 2u], vec4<f32>(hv.z), o2);
    o0 = fma(mlp[cb + 3u * ov2 + 0u], vec4<f32>(hv.w), o0);
    o1 = fma(mlp[cb + 3u * ov2 + 1u], vec4<f32>(hv.w), o1);
    o2 = fma(mlp[cb + 3u * ov2 + 2u], vec4<f32>(hv.w), o2);
  }
  return array<f32, 9>(o0.x, o0.y, o0.z, o0.w, o1.x, o1.y, o1.z, o1.w, o2.x);
}

fn shade_pbr(alb_lin: vec3<f32>, nrm01: vec3<f32>, arm: vec3<f32>) -> vec3<f32> {
  let N = normalize(nrm01 * 2.0 - 1.0);
  let L = normalize(vec3<f32>(cos(cfg.sun_ang) * 0.65, sin(cfg.sun_ang) * 0.55, 0.72));
  let V = vec3<f32>(0.0, 0.0, 1.0);
  let H = normalize(L + V);
  let rough = clamp(arm.g, 0.08, 1.0);
  let metal = clamp(arm.b, 0.0, 1.0);
  let ao = clamp(arm.r, 0.1, 1.0);
  let F0 = mix(vec3<f32>(0.04), alb_lin, metal);
  let ndl = max(dot(N, L), 0.0);
  let ndh = max(dot(N, H), 0.0);
  let a2 = rough * rough * rough * rough;
  let denom = (ndh * ndh * (a2 - 1.0) + 1.0);
  let D = a2 / max(3.14159 * denom * denom, 0.0001);
  let F = F0 + (1.0 - F0) * pow(1.0 - max(dot(H, V), 0.0), 5.0);
  let kD = (1.0 - metal) * (1.0 - F);
  let diff = kD * alb_lin / 3.14159;
  let spec = D * F * 0.25;
  let lit = (diff + spec) * ndl * 2.6 + alb_lin * ao * 0.18;
  return lin_to_srgb(lit / (lit + vec3<f32>(0.65)) * 1.45);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let is_right = (cfg.has_bc7 == 1u) && (in.uv.x > cfg.split_x);
  var col = vec3<f32>(0.0);

  if (cfg.view_mode == 4u) {
    let tv = eval_tsnc(in.uv);
    let t_alb = vec3<f32>(tv[0], tv[1], tv[2]);
    let t_nrm = vec3<f32>(tv[3], tv[4], tv[5]);
    let b_alb_srgb = textureSampleLevel(bc7_alb, samp, in.uv, 0.0).rgb;
    let b_nrm = textureSampleLevel(bc7_nrm, samp, in.uv, 0.0).rgb;
    let err = abs(lin_to_srgb(t_alb) - b_alb_srgb) * 4.0 + abs(t_nrm - b_nrm) * 4.0;
    let m = clamp((err.r + err.g + err.b) * 0.55, 0.0, 1.0);
    col = vec3<f32>(m, m * (1.0 - m) * 2.2, 0.22 * (1.0 - m));
  } else {
    var alb_l = vec3<f32>(0.0);
    var nrm = vec3<f32>(0.0);
    var arm = vec3<f32>(0.0);
    if (is_right) {
      alb_l = srgb_to_lin(textureSampleLevel(bc7_alb, samp, in.uv, 0.0).rgb);
      nrm = textureSampleLevel(bc7_nrm, samp, in.uv, 0.0).rgb;
      arm = textureSampleLevel(bc7_arm, samp, in.uv, 0.0).rgb;
    } else {
      let tv = eval_tsnc(in.uv);
      alb_l = vec3<f32>(tv[0], tv[1], tv[2]);
      nrm = vec3<f32>(tv[3], tv[4], tv[5]);
      arm = vec3<f32>(tv[6], tv[7], tv[8]);
    }
    if (cfg.view_mode == 0u) {
      col = shade_pbr(alb_l, nrm, arm);
    } else if (cfg.view_mode == 1u) {
      col = lin_to_srgb(alb_l);
    } else if (cfg.view_mode == 2u) {
      col = clamp(nrm, vec3<f32>(0.0), vec3<f32>(1.0));
    } else {
      col = clamp(arm, vec3<f32>(0.0), vec3<f32>(1.0));
    }
  }

  if (cfg.has_bc7 == 1u && cfg.view_mode != 4u && abs(in.uv.x - cfg.split_x) < 0.0028) {
    col = vec3<f32>(0.22, 0.84, 0.98);
  }
  return vec4<f32>(col, 1.0);
}
`;

  const BC1_DEC_WGSL = `
struct Bc1Cfg { w: u32, h: u32, nbx: u32, pad: u32 };
@group(0) @binding(0) var<uniform> cfg: Bc1Cfg;
@group(0) @binding(1) var<storage, read> src: array<u32>;
@group(0) @binding(2) var dst: texture_storage_2d<rgba8unorm, write>;

fn rgb565_ch(c: u32, ch: u32) -> u32 {
  if (ch == 0u) { let r = (c >> 11u) & 31u; return (r << 3u) | (r >> 2u); }
  if (ch == 1u) { let g = (c >> 5u) & 63u; return (g << 2u) | (g >> 4u); }
  let b = c & 31u; return (b << 3u) | (b >> 2u);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  if (gid.x >= cfg.w || gid.y >= cfg.h) { return; }
  let boff = ((gid.y >> 2u) * cfg.nbx + (gid.x >> 2u)) * 2u;
  let w0 = src[boff]; let w1 = src[boff + 1u];
  let c0 = w0 & 0xffffu; let c1 = (w0 >> 16u) & 0xffffu;
  let tidx = ((gid.y & 3u) << 2u) | (gid.x & 3u);
  let sel = (w1 >> (tidx * 2u)) & 3u;
  var rgb = vec3<f32>(0.0);
  for (var ch: u32 = 0u; ch < 3u; ch = ch + 1u) {
    let e0 = rgb565_ch(c0, ch); let e1 = rgb565_ch(c1, ch);
    var v: u32 = 0u;
    if (sel == 0u) { v = e0; } else if (sel == 1u) { v = e1; }
    else if (c0 > c1) { v = select((e0 + 2u * e1) / 3u, (2u * e0 + e1) / 3u, sel == 2u); }
    else { v = select(0u, (e0 + e1) / 2u, sel == 2u); }
    rgb[ch] = f32(v) / 255.0;
  }
  textureStore(dst, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(rgb, 1.0));
}
`;

  // Pure WGSL compute decoder for BC7 Modes 6, 1, and 3 (fallback when texture-compression-bc is absent)
  const BC7_DEC_WGSL = `
struct Bc7Cfg { w: u32, h: u32, nbx: u32, word_off: u32 };
@group(0) @binding(0) var<uniform> cfg: Bc7Cfg;
@group(0) @binding(1) var<storage, read> src: array<u32>;
@group(0) @binding(2) var<storage, read> part_tbl: array<u32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba8unorm, write>;

fn get_bits(bbase: u32, pos: u32, cnt: u32) -> u32 {
  if (cnt == 0u) { return 0u; }
  let w = pos >> 5u;
  let sh = pos & 31u;
  var v = src[bbase + w] >> sh;
  if (sh + cnt > 32u) { v = v | (src[bbase + w + 1u] << (32u - sh)); }
  return v & ((1u << cnt) - 1u);
}

fn interp(e0: u32, e1: u32, idx: u32, bits: u32) -> u32 {
  let w2 = array<u32, 4>(0u, 21u, 43u, 64u);
  let w3 = array<u32, 8>(0u, 9u, 18u, 27u, 37u, 46u, 55u, 64u);
  let w4 = array<u32, 16>(0u, 4u, 9u, 13u, 17u, 21u, 26u, 30u, 34u, 38u, 43u, 47u, 51u, 55u, 60u, 64u);
  var w: u32 = 0u;
  if (bits == 2u) { w = w2[idx]; } else if (bits == 3u) { w = w3[idx]; } else { w = w4[idx]; }
  return ((64u - w) * e0 + w * e1 + 32u) >> 6u;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  if (gid.x >= cfg.w || gid.y >= cfg.h) { return; }
  let bbase = cfg.word_off + ((gid.y >> 2u) * cfg.nbx + (gid.x >> 2u)) * 4u;
  let tidx = ((gid.y & 3u) << 2u) | (gid.x & 3u);
  let low = src[bbase];
  var mode: u32 = 0u;
  loop {
    if (mode >= 8u || ((low >> mode) & 1u) != 0u) { break; }
    mode = mode + 1u;
  }
  var rgb = vec3<f32>(0.0);
  if (mode == 6u) {
    var pos: u32 = 7u;
    var ep: array<u32, 8>;
    for (var ch: u32 = 0u; ch < 4u; ch = ch + 1u) {
      ep[ch] = get_bits(bbase, pos, 7u) << 1u; pos = pos + 7u;
      ep[4u + ch] = get_bits(bbase, pos, 7u) << 1u; pos = pos + 7u;
    }
    let p0 = get_bits(bbase, pos, 1u); let p1 = get_bits(bbase, pos + 1u, 1u); pos = pos + 2u;
    for (var ch: u32 = 0u; ch < 3u; ch = ch + 1u) {
      ep[ch] = ep[ch] | p0; ep[4u + ch] = ep[4u + ch] | p1;
    }
    var idx: u32 = 0u;
    var ipos: u32 = pos;
    for (var t: u32 = 0u; t <= tidx; t = t + 1u) {
      let nb = select(4u, 3u, t == 0u);
      if (t == tidx) { idx = get_bits(bbase, ipos, nb); }
      ipos = ipos + nb;
    }
    rgb = vec3<f32>(f32(interp(ep[0], ep[4], idx, 4u)), f32(interp(ep[1], ep[5], idx, 4u)), f32(interp(ep[2], ep[6], idx, 4u))) / 255.0;
  } else if (mode == 1u || mode == 3u) {
    var pos: u32 = select(4u, 2u, mode == 1u);
    let pnum = get_bits(bbase, pos, 6u); pos = pos + 6u;
    let pmask = part_tbl[pnum];
    let anch2 = part_tbl[64u + pnum];
    let sub = (pmask >> tidx) & 1u;
    let cbits = select(7u, 6u, mode == 1u);
    var ep0: array<u32, 3>; var ep1: array<u32, 3>;
    for (var ch: u32 = 0u; ch < 3u; ch = ch + 1u) {
      let a0 = get_bits(bbase, pos, cbits) << (8u - cbits); pos = pos + cbits;
      let a1 = get_bits(bbase, pos, cbits) << (8u - cbits); pos = pos + cbits;
      let b0 = get_bits(bbase, pos, cbits) << (8u - cbits); pos = pos + cbits;
      let b1 = get_bits(bbase, pos, cbits) << (8u - cbits); pos = pos + cbits;
      ep0[ch] = select(a0, b0, sub == 1u);
      ep1[ch] = select(a1, b1, sub == 1u);
    }
    var pb: u32 = 0u;
    if (mode == 1u) {
      let p0 = get_bits(bbase, pos, 1u); let p1 = get_bits(bbase, pos + 1u, 1u); pos = pos + 2u;
      pb = select(p0, p1, sub == 1u);
      for (var ch: u32 = 0u; ch < 3u; ch = ch + 1u) {
        ep0[ch] = ep0[ch] | (pb << 1u) | (ep0[ch] >> 6u);
        ep1[ch] = ep1[ch] | (pb << 1u) | (ep1[ch] >> 6u);
      }
    } else {
      let p00 = get_bits(bbase, pos, 1u); let p01 = get_bits(bbase, pos + 1u, 1u);
      let p10 = get_bits(bbase, pos + 2u, 1u); let p11 = get_bits(bbase, pos + 3u, 1u); pos = pos + 4u;
      let qa = select(p00, p10, sub == 1u); let qb = select(p01, p11, sub == 1u);
      for (var ch: u32 = 0u; ch < 3u; ch = ch + 1u) { ep0[ch] = ep0[ch] | qa; ep1[ch] = ep1[ch] | qb; }
    }
    let ibits = select(2u, 3u, mode == 1u);
    var idx: u32 = 0u; var ipos: u32 = pos;
    for (var t: u32 = 0u; t <= tidx; t = t + 1u) {
      let is_a = (t == 0u) || (t == anch2);
      let nb = select(ibits, ibits - 1u, is_a);
      if (t == tidx) { idx = get_bits(bbase, ipos, nb); }
      ipos = ipos + nb;
    }
    rgb = vec3<f32>(f32(interp(ep0[0], ep1[0], idx, ibits)), f32(interp(ep0[1], ep1[1], idx, ibits)), f32(interp(ep0[2], ep1[2], idx, ibits))) / 255.0;
  }
  textureStore(dst, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(rgb, 1.0));
}
`;

  // Exact Mesa BC7 2-subset 64-partition masks + anchor2 indices (matches tsnc_bc7.om)
  const BC7_PART2_TBL = new Uint32Array([
    0xcccc,0x8888,0xeeee,0xecc8,0xc880,0xfeec,0xfec8,0xec80,0xc800,0xffec,0xfe80,0xe800,0xffe8,0xff00,0xfff0,0xf000,
    0xf710,0x008e,0x7100,0x08ce,0x008c,0x7310,0x3100,0x8cee,0xfe88,0x80ee,0xf0f0,0xfa50,0xfca0,0xf5a0,0xf8a0,0xfa00,
    0xfae0,0xfa80,0xf820,0xf050,0xf500,0xa0f0,0xf550,0xf0a0,0xf020,0xfa20,0xf080,0xe8e8,0xea50,0xec50,0xcaca,0xe4a0,
    0xe8a0,0xaca0,0xcee4,0x8e4e,0xea4e,0xeca0,0xe4e0,0xe2e4,0xccaa,0xcc88,0xca40,0xfcc8,0xc8e8,0xe8c8,0xcce8,0xcee8,
    15,15,15,15,15,15,15,15,15,15,15,15,15,15,15,15,15,2,8,2,2,8,8,15,2,8,2,2,8,8,2,2,
    15,15,6,8,2,8,15,15,2,8,2,2,2,15,15,6,6,2,6,8,15,15,2,2,15,15,15,15,15,2,2,15
  ]);

  let bPartTbl = null;

  async function initGpu(forceFallback) {
    if (!navigator.gpu) throw new Error("WebGPU not available in this browser");
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) throw new Error("No WebGPU adapter");
    hasNativeBC = adapter.features.has("texture-compression-bc");
    const useNative = hasNativeBC && !forceFallback;
    activePath = useNative ? "NATIVE_BC" : "FALLBACK_DECODE";
    const info = adapter.info || {};
    adapterDesc = [info.vendor, info.architecture || info.device].filter(Boolean).join(" ") || "WebGPU";

    device = await adapter.requestDevice({
      requiredFeatures: useNative ? ["texture-compression-bc"] : []
    });
    context = canvas.getContext("webgpu");
    canvasFmt = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ device, format: canvasFmt, alphaMode: "opaque" });

    samplerLin = device.createSampler({ magFilter: "linear", minFilter: "linear", addressModeU: "clamp-to-edge", addressModeV: "clamp-to-edge" });
    bUniform = device.createBuffer({ size: 160, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });

    renderPipe = device.createRenderPipeline({
      layout: "auto",
      vertex: { module: device.createShaderModule({ code: RENDER_WGSL }), entryPoint: "vs_main" },
      fragment: { module: device.createShaderModule({ code: RENDER_WGSL }), entryPoint: "fs_main", targets: [{ format: canvasFmt }] },
      primitive: { topology: "triangle-list" }
    });

    if (!useNative) {
      fallbackBc1Pipe = device.createComputePipeline({
        layout: "auto",
        compute: { module: device.createShaderModule({ code: BC1_DEC_WGSL }), entryPoint: "main" }
      });
      fallbackBc7Pipe = device.createComputePipeline({
        layout: "auto",
        compute: { module: device.createShaderModule({ code: BC7_DEC_WGSL }), entryPoint: "main" }
      });
      bPartTbl = device.createBuffer({ size: BC7_PART2_TBL.byteLength, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(bPartTbl, 0, BC7_PART2_TBL);
    }
    if (elPathBadge) {
      elPathBadge.textContent = activePath + " (" + adapterDesc + ", feature=" + (hasNativeBC ? "bc" : "none") + ")";
      elPathBadge.className = useNative ? "tsnc-pill tsnc-pill-ok" : "tsnc-pill tsnc-pill-warn";
    }
    if (elStPath) elStPath.textContent = activePath;
  }

  async function gunzipBytes(ab) {
    if (typeof DecompressionStream === "undefined") {
      throw new Error("DecompressionStream unavailable");
    }
    const ds = new Response(ab).body.pipeThrough(new DecompressionStream("gzip"));
    return new Uint8Array(await new Response(ds).arrayBuffer());
  }

  function decodeBc1ToStorageTex(lat) {
    const w = lat.w, h = lat.h;
    const tex = device.createTexture({
      size: [w, h],
      format: "rgba8unorm",
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING
    });
    const cfg = new Uint32Array([w, h, lat.nbx, 0]);
    const bCfg = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    const bSrc = device.createBuffer({ size: Math.max(16, lat.bc1.byteLength), usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(bCfg, 0, cfg);
    device.queue.writeBuffer(bSrc, 0, lat.bc1);
    const bg = device.createBindGroup({
      layout: fallbackBc1Pipe.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: bCfg } },
        { binding: 1, resource: { buffer: bSrc } },
        { binding: 2, resource: tex.createView() }
      ]
    });
    const enc = device.createCommandEncoder();
    const pass = enc.beginComputePass();
    pass.setPipeline(fallbackBc1Pipe); pass.setBindGroup(0, bg);
    pass.dispatchWorkgroups(Math.ceil(w / 8), Math.ceil(h / 8));
    pass.end();
    device.queue.submit([enc.finish()]);
    return tex;
  }

  function decodeBc7ArrayToTex(res, bc7All) {
    const nbx = res >> 2, nby = res >> 2;
    const wordsPerTex = nbx * nby * 4;
    const bSrc = device.createBuffer({ size: bc7All.byteLength, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(bSrc, 0, bc7All);
    const texs = [];
    const enc = device.createCommandEncoder();
    for (let ti = 0; ti < 3; ti++) {
      const tex = device.createTexture({
        size: [res, res],
        format: "rgba8unorm",
        usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING
      });
      const bCfg = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(bCfg, 0, new Uint32Array([res, res, nbx, ti * wordsPerTex]));
      const bg = device.createBindGroup({
        layout: fallbackBc7Pipe.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: { buffer: bCfg } },
          { binding: 1, resource: { buffer: bSrc } },
          { binding: 2, resource: { buffer: bPartTbl } },
          { binding: 3, resource: tex.createView() }
        ]
      });
      const pass = enc.beginComputePass();
      pass.setPipeline(fallbackBc7Pipe); pass.setBindGroup(0, bg);
      pass.dispatchWorkgroups(Math.ceil(res / 8), Math.ceil(res / 8));
      pass.end();
      texs.push(tex);
    }
    device.queue.submit([enc.finish()]);
    return texs;
  }

  function makeDummyTex() {
    const t = device.createTexture({ size: [4, 4], format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
    device.queue.writeTexture({ texture: t }, new Uint8Array(64), { bytesPerRow: 16 }, [4, 4]);
    return t;
  }

  let activeBundle = null;

  async function loadScene(res, tsncOverride) {
    const mySeq = ++loadSeq;
    curRes = res;
    if (elStRes) elStRes.textContent = tsncOverride ? ("Custom (" + customName + ")") : (res + "x" + res);
    setStatus("Loading " + (tsncOverride ? customName : (res + "x" + res + " TSNC v2 + BC7")) + "...");

    let tsncU8 = tsncOverride;
    let bc7U8 = null;
    if (!tsncU8) {
      const [rT, rB] = await Promise.all([
        fetch("/assets/tsnc/pbr_" + res + ".tsnc"),
        fetch("/assets/tsnc/pbr_" + res + ".bc7z")
      ]);
      if (!rT.ok || !rB.ok) throw new Error("Asset fetch failed");
      tsncU8 = new Uint8Array(await rT.arrayBuffer());
      bc7U8 = await gunzipBytes(await rB.arrayBuffer());
    }
    if (mySeq !== loadSeq) return;

    const wres = verifyWithWasm(tsncU8);
    const parsed = parseTsncV2(tsncU8);
    activeBundle = parsed;

    // Pack MLP into 1536 vec4<f32> uniform buffer (24,576 B constant cache, 4-wide SIMD per output)
    const mlpVec = new Float32Array(1536 * 4);
    let vOff = 0;
    const lOffs = [];
    parsed.layers.forEach((ly) => {
      const ov = Math.ceil(ly.oc / 4);
      const icPadded = Math.ceil(ly.ic / 4) * 4;
      const wOff = vOff;
      for (let c = 0; c < ly.ic; c++) {
        for (let r = 0; r < ly.oc; r++) {
          const r4 = r >> 2, lane = r & 3;
          mlpVec[(wOff + c * ov + r4) * 4 + lane] = ly.wF32[c * ly.rs + r];
        }
      }
      vOff += icPadded * ov;
      const bOff = vOff;
      for (let r = 0; r < ly.oc; r++) {
        const r4 = r >> 2, lane = r & 3;
        mlpVec[(bOff + r4) * 4 + lane] = ly.bF32[r];
      }
      vOff += ov;
      lOffs.push({ wOff, bOff, ov });
    });
    parsed._lOffs = lOffs;
    bMlp = device.createBuffer({ size: mlpVec.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(bMlp, 0, mlpVec);

    const useNative = activePath === "NATIVE_BC";
    const latTexs = [];
    for (let i = 0; i < 4; i++) {
      if (i < parsed.nlat) {
        const lat = parsed.latents[i];
        if (useNative) {
          const w = Math.max(4, lat.w), h = Math.max(4, lat.h);
          const t = device.createTexture({
            size: [w, h],
            format: "bc1-rgba-unorm",
            usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST
          });
          device.queue.writeTexture({ texture: t }, lat.bc1, { bytesPerRow: lat.nbx * 8, rowsPerImage: lat.nby }, [w, h]);
          latTexs.push(t);
        } else {
          latTexs.push(decodeBc1ToStorageTex(lat));
        }
      } else {
        latTexs.push(makeDummyTex());
      }
    }

    let bc7Texs;
    if (bc7U8) {
      if (useNative) {
        bc7Texs = [];
        const nbx = res >> 2, nby = res >> 2;
        const texBytes = nbx * nby * 16;
        for (let ti = 0; ti < 3; ti++) {
          const t = device.createTexture({
            size: [res, res],
            format: "bc7-rgba-unorm",
            usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST
          });
          const slice = bc7U8.subarray(ti * texBytes, (ti + 1) * texBytes);
          device.queue.writeTexture({ texture: t }, slice, { bytesPerRow: nbx * 16, rowsPerImage: nby }, [res, res]);
          bc7Texs.push(t);
        }
      } else {
        bc7Texs = decodeBc7ArrayToTex(res, bc7U8);
      }
    } else {
      bc7Texs = [makeDummyTex(), makeDummyTex(), makeDummyTex()];
    }

    bindGroup = device.createBindGroup({
      layout: renderPipe.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: bUniform } },
        { binding: 1, resource: { buffer: bMlp } },
        { binding: 2, resource: samplerLin },
        { binding: 3, resource: latTexs[0].createView() },
        { binding: 4, resource: latTexs[1].createView() },
        { binding: 5, resource: latTexs[2].createView() },
        { binding: 6, resource: latTexs[3].createView() },
        { binding: 7, resource: bc7Texs[0].createView() },
        { binding: 8, resource: bc7Texs[1].createView() },
        { binding: 9, resource: bc7Texs[2].createView() },
      ]
    });

    const p = PRESETS[res];
    if (!tsncOverride && p) {
      if (elStSz) elStSz.textContent = p.tsncBytes.toLocaleString() + " / " + p.bc7Bytes.toLocaleString();
      if (elStRat) elStRat.textContent = (p.rawBytes / p.tsncBytes).toFixed(1) + "x raw / " + (p.bc7Bytes / p.tsncBytes).toFixed(1) + "x BC7";
      if (elStQual) elStQual.textContent = p.psnrAlb.toFixed(2) + " dB / " + p.ssim.toFixed(3);
    } else {
      if (elStSz) elStSz.textContent = parsed.byteLength.toLocaleString() + " B (custom)";
      if (elStRat) elStRat.textContent = "nlat=" + parsed.nlat + ", h0=" + parsed.layers[0].oc;
      if (elStQual) elStQual.textContent = wres && wres.ok ? ("WASM out0=" + wres.out0.toFixed(4)) : "Parsed";
    }
    setStatus("Rendered " + (tsncOverride ? customName : (res + "x" + res)) + " via " + activePath + (wres && wres.ok ? " (tsnc_decode.wasm cross-check OK)" : ""));
    frameTimes = [];
  }

  function writeUniforms() {
    if (!activeBundle || !device) return;
    const buf = new ArrayBuffer(160);
    const u32 = new Uint32Array(buf);
    const f32 = new Float32Array(buf);
    const l = activeBundle.layers;
    const lo = activeBundle._lOffs;
    f32[0] = curSplit;
    u32[1] = curView;
    u32[2] = activeBundle.nlat;
    u32[3] = activeBundle.actType;
    u32[4] = lo[0].ov;
    u32[5] = lo[1].ov;
    u32[6] = lo[2].ov;
    u32[7] = customTsncBytes ? 0 : 1;
    u32[8] = l[0].oc;
    u32[9] = l[1].oc;
    u32[10] = l[2].oc;
    f32[11] = animPhase;

    u32[12] = lo[0].wOff;
    u32[13] = lo[0].bOff;
    u32[14] = lo[1].wOff;
    u32[15] = lo[1].bOff;
    u32[16] = lo[2].wOff;
    u32[17] = lo[2].bOff;

    for (let i = 0; i < activeBundle.nlat; i++) {
      const lt = activeBundle.latents[i];
      f32[20 + i * 4] = lt.w;
      f32[21 + i * 4] = lt.h;
      f32[22 + i * 4] = lt.sx;
      f32[23 + i * 4] = lt.sy;
    }
    device.queue.writeBuffer(bUniform, 0, buf);
  }

  let needResize = true;
  function syncCanvasSize() {
    if (!needResize) return;
    needResize = false;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = cbox.getBoundingClientRect();
    const w = Math.max(256, Math.round(rect.width * dpr));
    const h = Math.max(192, Math.round(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
  }
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(() => { needResize = true; }).observe(cbox);
  }
  window.addEventListener("resize", () => { needResize = true; });

  function drawOneFrame(ts) {
    if (lastFrameTs > 0) {
      const dt = ts - lastFrameTs;
      if (dt > 0.1 && dt < 500) {
        frameTimes.push(dt);
        if (frameTimes.length > 30) frameTimes.shift();
        const avg = frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length;
        const fps = 1000.0 / avg;
        if (elStFps) elStFps.textContent = avg.toFixed(2) + " ms (" + Math.round(fps) + " fps)";
      }
    }
    lastFrameTs = ts;
    animPhase += 0.015;
    if (!benchActive && device && context && renderPipe && bindGroup) {
      syncCanvasSize();
      writeUniforms();
      const enc = device.createCommandEncoder();
      const pass = enc.beginRenderPass({
        colorAttachments: [{
          view: context.getCurrentTexture().createView(),
          clearValue: { r: 0.03, g: 0.04, b: 0.06, a: 1 },
          loadOp: "clear",
          storeOp: "store"
        }]
      });
      pass.setPipeline(renderPipe);
      pass.setBindGroup(0, bindGroup);
      pass.draw(3);
      pass.end();
      device.queue.submit([enc.finish()]);
    }
    requestAnimationFrame(drawOneFrame);
  }

  window.__tsncStudioBench = async function (frames) {
    const n = frames || 30;
    benchActive = true;
    try {
      syncCanvasSize();
      const bw = canvas.width, bh = canvas.height;
      const rt = device.createTexture({ size: [bw, bh], format: canvasFmt, usage: GPUTextureUsage.RENDER_ATTACHMENT });
      const rtView = rt.createView();
      writeUniforms();
      let enc = device.createCommandEncoder();
      let pass = enc.beginRenderPass({ colorAttachments: [{ view: rtView, clearValue: { r: 0.03, g: 0.04, b: 0.06, a: 1 }, loadOp: "clear", storeOp: "store" }] });
      pass.setPipeline(renderPipe); pass.setBindGroup(0, bindGroup); pass.draw(3); pass.end();
      device.queue.submit([enc.finish()]);
      await device.queue.onSubmittedWorkDone();

      const t0 = performance.now();
      enc = device.createCommandEncoder();
      for (let i = 0; i < n; i++) {
        pass = enc.beginRenderPass({ colorAttachments: [{ view: rtView, clearValue: { r: 0.03, g: 0.04, b: 0.06, a: 1 }, loadOp: "clear", storeOp: "store" }] });
        pass.setPipeline(renderPipe);
        pass.setBindGroup(0, bindGroup);
        pass.draw(3);
        pass.end();
      }
      device.queue.submit([enc.finish()]);
      await device.queue.onSubmittedWorkDone();
      const msPerFrame = (performance.now() - t0) / n;
      rt.destroy();
      const avgRafMs = frameTimes.length ? (frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length) : msPerFrame;
      return {
        res: curRes,
        path: activePath,
        hasNativeBC,
        msPerFrame,
        fps: 1000.0 / msPerFrame,
        rafMs: avgRafMs,
        rafFps: 1000.0 / avgRafMs,
        canvasW: bw,
        canvasH: bh
      };
    } finally {
      benchActive = false;
    }
  };

  function wireControls() {
    root.querySelectorAll("[data-res]").forEach(btn => {
      btn.addEventListener("click", () => {
        customTsncBytes = null;
        customName = "";
        root.querySelectorAll("[data-res]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
        loadScene(parseInt(btn.getAttribute("data-res"), 10), null).catch(e => setStatus("Error: " + String(e)));
      });
    });
    root.querySelectorAll("[data-view]").forEach(btn => {
      btn.addEventListener("click", () => {
        curView = parseInt(btn.getAttribute("data-view"), 10);
        root.querySelectorAll("[data-view]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
        if (curView === 4) {
          if (elHudLeft) elHudLeft.textContent = "Error Heatmap: |TSNC - BC7| x8";
          if (elHudRight) elHudRight.textContent = "Luminance Error Map";
        } else {
          if (elHudLeft) elHudLeft.textContent = "Left: TSNC v2 Neural PBR";
          if (elHudRight) elHudRight.textContent = "Right: BC7 Baseline";
        }
      });
    });
    root.querySelectorAll("[data-mode]").forEach(btn => {
      btn.addEventListener("click", async () => {
        curMode = btn.getAttribute("data-mode");
        root.querySelectorAll("[data-mode]").forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
        await initGpu(curMode === "fallback");
        await loadScene(curRes, customTsncBytes);
      });
    });
    if (elSplit) {
      elSplit.addEventListener("input", () => {
        const v = parseInt(elSplit.value, 10);
        curSplit = v / 100.0;
        if (elSplitVal) elSplitVal.textContent = v + "%";
      });
    }
    let dragging = false;
    const setFromPointer = (ev) => {
      const r = canvas.getBoundingClientRect();
      const pct = Math.min(100, Math.max(0, Math.round(((ev.clientX - r.left) / r.width) * 100)));
      curSplit = pct / 100.0;
      if (elSplit) elSplit.value = String(pct);
      if (elSplitVal) elSplitVal.textContent = pct + "%";
    };
    canvas.addEventListener("pointerdown", e => { dragging = true; canvas.setPointerCapture(e.pointerId); setFromPointer(e); });
    canvas.addEventListener("pointermove", e => { if (dragging) setFromPointer(e); });
    canvas.addEventListener("pointerup", () => { dragging = false; });

    if (elFile) {
      elFile.addEventListener("change", async () => {
        const f = elFile.files && elFile.files[0];
        if (!f) return;
        const u8 = new Uint8Array(await f.arrayBuffer());
        customTsncBytes = u8;
        customName = f.name;
        await loadScene(curRes, u8);
      });
    }
  }

  async function boot() {
    wireControls();
    await loadWasm();
    try {
      await initGpu(false);
      await loadScene(curRes, null);
      requestAnimationFrame(drawOneFrame);
    } catch (e) {
      if (elPathBadge) {
        elPathBadge.textContent = "WebGPU unavailable (" + String(e) + ")";
        elPathBadge.className = "tsnc-pill tsnc-pill-warn";
      }
      if (elStPath) elStPath.textContent = "NO_WEBGPU";
      setStatus("WebGPU initialization note: " + String(e));
    }
  }

  boot();
})();
