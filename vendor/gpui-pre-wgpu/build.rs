//! ksic patch: compile the Vulkan shader variant to SPIR-V at build time, so start does
//! not parse, validate and write 58 KB of WGSL (about 15 ms). The WGSL stays the
//! source of truth and the fallback (GL, adapters without passthrough).

use naga::back::spv;
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{env, fs, path::PathBuf};

fn main() {
    let files = ["src/shaders.wgsl", "src/shaders_storage.wgsl", "src/shaders_subpixel.wgsl"];
    let mut source = String::from("enable dual_source_blending;\n");
    for file in files {
        println!("cargo:rerun-if-changed={file}");
        source.push_str(&fs::read_to_string(file).expect("shader source"));
    }
    let module = naga::front::wgsl::parse_str(&source).expect("shader parses");
    let info = Validator::new(ValidationFlags::all(), Capabilities::DUAL_SOURCE_BLENDING)
        .validate(&module)
        .expect("shader validates");
    // Mirrors wgpu-hal's Vulkan writer options (device-independent subset): SPIR-V 1.0 runs
    // everywhere, indexing and buffer/image access are clamped, loops are bounded.
    let options = spv::Options {
        lang_version: (1, 0),
        flags: spv::WriterFlags::LABEL_VARYINGS | spv::WriterFlags::FORCE_POINT_SIZE,
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            buffer: BoundsCheckPolicy::Restrict,
            image_load: BoundsCheckPolicy::Restrict,
            binding_array: BoundsCheckPolicy::Unchecked,
        },
        force_loop_bounding: true,
        ..spv::Options::default()
    };
    let words = spv::write_vec(&module, &info, &options, None).expect("shader writes SPIR-V");
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out.join("subpixel_storage.spv"), bytes).expect("write spv");
    let names: Vec<&str> = module.entry_points.iter().map(|e| e.name.as_str()).collect();
    fs::write(out.join("entry_points.txt"), names.join("\n")).expect("write names");
}
