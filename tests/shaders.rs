//! Compose real Bevy shader modules without requiring a graphics adapter.
use naga_oil::compose::{
    ComposableModuleDescriptor, Composer, NagaModuleDescriptor, ShaderDefValue,
    get_preprocessor_data,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
type Sources = HashMap<String, (String, String)>;
fn collect(path: &Path, sources: &mut Sources) {
    for entry in std::fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, sources);
        } else if path.extension().is_some_and(|e| e == "wgsl") {
            let source = std::fs::read_to_string(&path).unwrap();
            if let Some(name) = get_preprocessor_data(&source).0 {
                sources.insert(name, (source, path.display().to_string()));
            }
        }
    }
}
fn sources() -> Sources {
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .expect("CARGO_HOME or home directory required"),
            )
            .join(".cargo")
        });
    let mut sources = HashMap::new();
    for registry in std::fs::read_dir(home.join("registry/src")).unwrap() {
        for entry in std::fs::read_dir(registry.unwrap().path()).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy();
            if name.starts_with("bevy_") && name.ends_with("-0.19.1") {
                collect(&path.join("src"), &mut sources);
            }
        }
    }
    collect(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/shaders"),
        &mut sources,
    );
    sources
}
fn add(
    name: &str,
    sources: &Sources,
    composer: &mut Composer,
    defs: &HashMap<String, ShaderDefValue>,
) {
    if composer.contains_module(name) {
        return;
    }
    let (source, path) = sources
        .get(name)
        .unwrap_or_else(|| panic!("missing Bevy shader module: {name}"));
    for import in get_preprocessor_data(source).1 {
        add(&import.import, sources, composer, defs);
    }
    if let Err(error) = composer.add_composable_module(ComposableModuleDescriptor {
        source,
        file_path: path,
        shader_defs: defs.clone(),
        ..Default::default()
    }) {
        panic!("{}", error.emit_to_string(composer));
    }
}
fn compile(path: &str, flags: &[&str]) {
    let sources = sources();
    let mut composer = Composer::default();
    let mut defs: HashMap<_, _> = [
        (
            "MATERIAL_BIND_GROUP",
            if path.ends_with("haze.wgsl") { 1 } else { 3 },
        ),
        (
            "HAZE_WIDTH",
            if flags.contains(&"BALANCED") { 96 } else { 128 },
        ),
        (
            "HAZE_HEIGHT",
            if flags.contains(&"BALANCED") { 48 } else { 64 },
        ),
        ("HAZE_DEPTH", 64),
        ("MAX_CASCADES_PER_LIGHT", 4),
        ("MAX_DIRECTIONAL_LIGHTS", 10),
        ("MAX_RECT_LIGHTS", 10),
        ("AVAILABLE_STORAGE_BUFFER_BINDINGS", 8),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), ShaderDefValue::UInt(v)))
    .collect();
    for flag in flags {
        defs.insert(flag.to_string(), ShaderDefValue::Bool(true));
    }
    let source =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    for import in get_preprocessor_data(&source).1 {
        add(&import.import, &sources, &mut composer, &defs);
    }
    if let Err(error) = composer.make_naga_module(NagaModuleDescriptor {
        source: &source,
        file_path: path,
        shader_defs: defs,
        ..Default::default()
    }) {
        panic!("{}", error.emit_to_string(&composer));
    }
}
#[test]
fn leaf_compute_compiles() {
    compile("assets/shaders/leaves.wgsl", &[]);
}
#[test]
fn foliage_forward_compiles() {
    compile(
        "assets/shaders/vegetation.wgsl",
        &[
            "VERTEX_POSITIONS",
            "VERTEX_NORMALS",
            "VERTEX_UVS_A",
            "VERTEX_UVS_B",
            "VERTEX_COLORS",
            "VERTEX_OUTPUT_INSTANCE_INDEX",
            "VISIBILITY_RANGE_DITHER",
        ],
    );
}
#[test]
fn foliage_shadow_compiles() {
    compile(
        "assets/shaders/vegetation.wgsl",
        &[
            "PREPASS_PIPELINE",
            "VERTEX_POSITIONS",
            "VERTEX_UVS_A",
            "VERTEX_UVS_B",
            "VERTEX_COLORS",
            "VERTEX_OUTPUT_INSTANCE_INDEX",
            "VISIBILITY_RANGE_DITHER",
            "UNCLIPPED_DEPTH_ORTHO_EMULATION",
            "FOLIAGE_SHADOW_PASS",
        ],
    );
}
#[test]
fn foliage_depth_normal_compiles() {
    compile(
        "assets/shaders/vegetation.wgsl",
        &[
            "PREPASS_PIPELINE",
            "NORMAL_PREPASS_OR_DEFERRED_PREPASS",
            "VERTEX_POSITIONS",
            "VERTEX_NORMALS",
            "VERTEX_UVS_A",
            "VERTEX_UVS_B",
            "VERTEX_COLORS",
            "VERTEX_OUTPUT_INSTANCE_INDEX",
        ],
    );
}

#[test]
fn weather_shaders_compile() {
    compile("assets/shaders/weather_compute.wgsl", &[]);
    compile(
        "assets/shaders/weather_composite.wgsl",
        &["VERTEX_POSITIONS"],
    );
    compile(
        "assets/shaders/weather_surface.wgsl",
        &[
            "VERTEX_POSITIONS",
            "VERTEX_NORMALS",
            "VERTEX_UVS_A",
            "VERTEX_UVS_B",
            "VERTEX_COLORS",
            "VERTEX_OUTPUT_INSTANCE_INDEX",
            "VISIBILITY_RANGE_DITHER",
            "ENVIRONMENT_MAP",
            "STANDARD_MATERIAL_DIFFUSE_TRANSMISSION",
        ],
    );
    compile(
        "assets/shaders/rain.wgsl",
        &[
            "VERTEX_POSITIONS",
            "VERTEX_NORMALS",
            "VERTEX_UVS_A",
            "VERTEX_UVS_B",
            "VERTEX_COLORS",
        ],
    );
}

#[test]
fn haze_compiles() {
    compile("assets/shaders/haze.wgsl", &["MULTISAMPLED"]);
    compile("assets/shaders/haze.wgsl", &[]);
    compile("assets/shaders/haze.wgsl", &["MULTISAMPLED", "BALANCED"]);
    compile("assets/shaders/haze_integrate.wgsl", &[]);
    compile("assets/shaders/haze_integrate.wgsl", &["BALANCED"]);
}

#[test]
fn sky_relighting_compiles() {
    compile("assets/shaders/sky_relight.wgsl", &[]);
}

#[test]
fn ethereal_display_pipeline_compiles() {
    compile("assets/shaders/look.wgsl", &[]);
}
