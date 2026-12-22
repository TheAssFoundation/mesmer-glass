// Shared header for the liquidGL port (naughtyduk/liquidGL 88f681a, MIT, WEBGPU_LENS_WGSL).
// Uniform layout per lens (9 vec4, 36 floats):
//   a = (window width px, window height px, time s, specular on/off)
//   b = (lens centre x px, lens centre y px, lens width px, lens height px), y up as in upstream
//   c = (corner radius px, refraction, bevel depth, bevel width)
//   d = (aberration, frost, 0, 0)
//   e = tint (rgb, strength in alpha)
//   f = (magnify, tilt x deg, tilt y deg, 0)
//   g = (pointer x px, pointer y px, drag x px, drag y px); pointer in y-up window px
//   h = (interaction reach as a fraction of the lens size, 0, 0, 0); 0 means no interaction
//   i = (reveal 0..1, shadow strength, shadow offset px, shadow blur px)

struct U {
  a: vec4<f32>,
  b: vec4<f32>,
  c: vec4<f32>,
  d: vec4<f32>,
  e: vec4<f32>,
  f: vec4<f32>,
  g: vec4<f32>,
  h: vec4<f32>,
  i: vec4<f32>,
};

// One lens: a single uniform block at binding 0.
@group(0) @binding(0) var<uniform> ua: U;

struct VSOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VSOut {
  var corners = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: VSOut;
  o.pos = vec4<f32>(corners[i], 0.0, 1.0);
  o.uv = (corners[i] + vec2<f32>(1.0)) * 0.5;
  return o;
}

// Procedural backdrop. uv is window space, y down. The test backdrop stands in for the page under the lens.
fn backdrop(uv: vec2<f32>) -> vec3<f32> {
  let px = uv * ua.a.xy;
  let stripe = 0.5 + 0.5 * sin(px.x * 0.02 + px.y * 0.012);
  let base = mix(vec3<f32>(0.10, 0.22, 0.46), vec3<f32>(0.95, 0.52, 0.18), stripe);
  let cell_px = (fract(px / 48.0) - vec2<f32>(0.5)) * 48.0;
  let dot_mask = 1.0 - smoothstep(5.0, 7.0, length(cell_px));
  return mix(base, vec3<f32>(1.0), dot_mask * 0.9);
}

fn udRoundBox(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
  return length(max(abs(p) - b + vec2<f32>(r), vec2<f32>(0.0))) - r;
}

fn cornerNormal(p: vec2<f32>, b: vec2<f32>, r: f32, fb: vec2<f32>) -> vec2<f32> {
  let q = abs(p) - b + vec2<f32>(r);
  let m = max(q, vec2<f32>(0.0));
  let l = length(m);
  if (l <= 0.0) {
    return fb;
  }
  let w = smoothstep(0.0, max(r * 0.5, 1.0), min(m.x, m.y));
  if (w <= 0.0) {
    return fb;
  }
  let s = vec2<f32>(select(1.0, -1.0, p.x < 0.0), select(1.0, -1.0, p.y < 0.0));
  return normalize(mix(fb, s * (m / l), w));
}

// Upstream deformPoint: the lens bends toward a drag near the pointer, falling off with distance.
fn deformPoint(l: U, point: vec2<f32>) -> vec2<f32> {
  if (l.h.x <= 0.0) {
    return point;
  }
  let centre = l.g.xy - l.b.xy;
  let reach = l.h.x * min(l.b.z, l.b.w);
  let influence = 1.0 - smoothstep(0.0, reach, length(point - centre));
  return point - l.g.zw * influence;
}

fn edgeFactor(l: U, p_px: vec2<f32>, b_px: vec2<f32>, radius_px: f32) -> f32 {
  let d = -udRoundBox(p_px, b_px, radius_px);
  let bevel_px = l.c.w * min(l.b.z, l.b.w);
  return 1.0 - smoothstep(0.0, bevel_px, d);
}
