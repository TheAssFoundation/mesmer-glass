// One layer: the lens draws over the backdrop. Nothing is stacked, so each pixel is sampled once.
@fragment
fn fs(in: VSOut) -> @location(0) vec4<f32> {
  return vec4<f32>(lens_base(ua, in.uv), 1.0);
}
