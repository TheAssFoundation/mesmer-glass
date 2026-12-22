// SPDX-License-Identifier: GPL-3.0-only
// One WGSL source of truth for the liquidGL lens, translated to GLSL ES 3.00 for the compositor's GLES
// renderer. Joins the same three files the applet uses (src/glass.rs build_wgsl), validates with naga,
// writes one GLSL file per stage. Usage: wgsl2glsl SHADER_DIR OUT_DIR
use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::fs;
use std::path::Path;

fn build(dir: &Path) -> String {
    let header = fs::read_to_string(dir.join("header.wgsl")).expect("header.wgsl");
    let layer = fs::read_to_string(dir.join("lens_layer.wgsl")).expect("lens_layer.wgsl");
    let fragment = fs::read_to_string(dir.join("fragment.wgsl")).expect("fragment.wgsl");
    // one layer, same join as src/glass.rs build_wgsl()
    let lens = layer.replace("__NAME__", "lens_base").replace("__UNDER__", "backdrop");
    format!("{header}\n{lens}\n{fragment}")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: wgsl2glsl SHADER_DIR OUT_DIR");
        std::process::exit(2);
    }
    let src = build(Path::new(&args[1]));
    let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| {
        eprintln!("{}", e.emit_to_string(&src));
        std::process::exit(1);
    });
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| {
            eprintln!("validation: {e:?}");
            std::process::exit(1);
        });
    let out_dir = Path::new(&args[2]);
    fs::create_dir_all(out_dir).expect("out dir");
    let options = glsl::Options {
        version: glsl::Version::Embedded { version: 300, is_webgl: false },
        ..Default::default()
    };
    for (stage, entry, file) in [
        (naga::ShaderStage::Vertex, "vs", "lens.vert"),
        (naga::ShaderStage::Fragment, "fs", "lens.frag"),
    ] {
        let pipeline = glsl::PipelineOptions { shader_stage: stage, entry_point: entry.to_string(), multiview: None };
        let mut text = String::new();
        let mut writer = glsl::Writer::new(
            &mut text,
            &module,
            &info,
            &options,
            &pipeline,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .unwrap_or_else(|e| {
            eprintln!("writer {entry}: {e:?}");
            std::process::exit(1);
        });
        writer.write().unwrap_or_else(|e| {
            eprintln!("write {entry}: {e:?}");
            std::process::exit(1);
        });
        fs::write(out_dir.join(file), text).expect("write glsl");
        println!("wrote {}", out_dir.join(file).display());
    }
}
