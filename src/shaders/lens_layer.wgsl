// One lens layer. The template is instantiated twice: __NAME__ = lens_base over the backdrop, and
// __NAME__ = lens_top over lens_base (so the top lens refracts what the bottom lens shows).
// __UNDER__ is the function that returns what lies under this lens, in window uv, y down.
fn __NAME__(l: U, uv: vec2<f32>) -> vec3<f32> {
  let res = l.a.xy;
  let size = l.b.zw;
  let radius = l.c.x;
  let refraction = l.c.y;
  let bevel_depth = l.c.z;
  let aberration = l.d.x;
  let frost = l.d.y;
  let reveal = l.i.x;

  // Pixel space is y up, as upstream; the sample space is y down.
  let pos = uv * res;
  let original_px = pos - l.b.xy;
  let p_px = deformPoint(l, original_px);
  let b_px = 0.5 * size;
  let p = p_px / size.y;
  let window_down = vec2<f32>(uv.x, 1.0 - uv.y);

  // Upstream maps the lens area of the page; magnify and tilt act on the lens-local coordinate.
  let magnify = l.f.x;
  let lensUV = original_px / size + vec2<f32>(0.5);
  let localUV = (lensUV - vec2<f32>(0.5)) / magnify + vec2<f32>(0.5);
  let flippedUV = vec2<f32>(localUV.x, 1.0 - localUV.y);
  let rect0 = vec2<f32>((l.b.x - size.x * 0.5) / res.x, 1.0 - (l.b.y + size.y * 0.5) / res.y);
  let mapped = rect0 + flippedUV * (size / res);
  let deg2rad = 0.017453292519943295;
  let tiltOffset = vec2<f32>(tan(l.f.z * deg2rad), -tan(l.f.y * deg2rad)) * 0.05;

  let dmask = udRoundBox(p_px, b_px, radius);
  let inShape = 1.0 - smoothstep(-0.5, 0.5, dmask);
  // Procedural drop shadow (upstream uses a rendered shadow texture, which this port does not have yet).
  let shadow_sd = udRoundBox(p_px - vec2<f32>(0.0, -l.i.z), b_px, radius);
  let shadow = l.i.y * (1.0 - smoothstep(-l.i.w, l.i.w, shadow_sd)) * (1.0 - inShape);
  let under_here = __UNDER__(window_down);
  if (inShape <= 0.0) {
    return under_here * (1.0 - shadow);
  }

  let edge = edgeFactor(l, p_px, b_px, radius);
  let offsetAmt = edge * refraction + pow(edge, 10.0) * bevel_depth;
  let centreBlend = smoothstep(0.15, 0.45, length(p));
  var refractDir = cornerNormal(p_px, b_px, radius, normalize(p + vec2<f32>(0.000001)));
  if (l.h.x > 0.0) {
    // Upstream: near a drag, the refraction direction follows the gradient of the deformed shape.
    let gradient = vec2<f32>(
      udRoundBox(deformPoint(l, original_px + vec2<f32>(0.5, 0.0)), b_px, radius) - udRoundBox(deformPoint(l, original_px - vec2<f32>(0.5, 0.0)), b_px, radius),
      udRoundBox(deformPoint(l, original_px + vec2<f32>(0.0, 0.5)), b_px, radius) - udRoundBox(deformPoint(l, original_px - vec2<f32>(0.0, 0.5)), b_px, radius)
    );
    if (length(gradient) > 0.0001) {
      refractDir = normalize(mix(refractDir, normalize(gradient), min(length(original_px - p_px), 1.0)));
    }
  }
  let offset = refractDir * offsetAmt * centreBlend;

  let refracted = mapped + offset - tiltOffset;
  let oob = max(max(-refracted.x, refracted.x - 1.0), max(-refracted.y, refracted.y - 1.0));
  let blend = 1.0 - smoothstep(0.0, 0.01, oob);
  let sampleUV = mix(mapped, refracted, blend);

  let texel = vec2<f32>(1.0) / res;
  let chroma = offset * aberration;
  var refr = vec3<f32>(0.0);
  if (frost > 0.0) {
    // Frost: 16 taps on a golden-angle spiral inside a disc that grows with the frost amount.
    let radius_px = frost * 4.0;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 16; i = i + 1) {
      let fi = f32(i);
      let angle = fi * 2.399963;
      let dist = sqrt((fi + 0.5) / 16.0) * radius_px;
      let foff = vec2<f32>(cos(angle), sin(angle)) * texel * dist;
      if (aberration > 0.0) {
        let c0 = __UNDER__(sampleUV + foff - chroma).r;
        let c1 = __UNDER__(sampleUV + foff).g;
        let c2 = __UNDER__(sampleUV + foff + chroma).b;
        sum = sum + vec3<f32>(c0, c1, c2);
      } else {
        sum = sum + __UNDER__(sampleUV + foff);
      }
    }
    refr = sum / 16.0;
  } else {
    refr = __UNDER__(sampleUV);
    refr = refr + __UNDER__(sampleUV + vec2<f32>(texel.x, 0.0));
    refr = refr + __UNDER__(sampleUV + vec2<f32>(-texel.x, 0.0));
    refr = refr + __UNDER__(sampleUV + vec2<f32>(0.0, texel.y));
    refr = refr + __UNDER__(sampleUV + vec2<f32>(0.0, -texel.y));
    refr = refr / 5.0;
    if (aberration > 0.0) {
      let r = __UNDER__(sampleUV - chroma).r;
      let b = __UNDER__(sampleUV + chroma).b;
      refr = vec3<f32>(r, refr.g, b);
    }
  }

  var col = refr;
  col = mix(col, col * l.e.rgb, l.e.a);

  if (l.a.w > 0.5) {
    let t = l.a.z;
    let lp1 = vec2<f32>(sin(t * 0.2), cos(t * 0.3)) * 0.6 + vec2<f32>(0.5);
    let lp2 = vec2<f32>(sin(t * -0.4 + 1.5), cos(t * 0.25 - 0.5)) * 0.6 + vec2<f32>(0.5);
    let q = (p_px + b_px) / size;
    var h = 0.0;
    h = h + smoothstep(0.4, 0.0, distance(q, lp1)) * 0.1;
    h = h + smoothstep(0.5, 0.0, distance(q, lp2)) * 0.08;
    col = col + vec3<f32>(h);
  }

  return mix(under_here * (1.0 - shadow), col, inShape * reveal);
}
