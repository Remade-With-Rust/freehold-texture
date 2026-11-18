//! # texturecraft-core
//!
//! The TextureCraft document model: a [`Project`] holds texture sets (one per mesh material),
//! each with a stack of [`Layer`]s (paint, fill, group) whose channels blend with one of
//! the [`BlendMode`]s. Pure data with serde; pixels live in `texturecraft-texel` images
//! owned by the engine. [`blend`] is the CPU reference for every blend mode.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod bake;
pub mod blend;
mod block_scales;
pub mod channel;
pub mod layer;
pub mod project;

pub use bake::{
    AmbientOcclusionAttenuation, AmbientOcclusionSettings, BackfaceMode, BakeAntialiasing, BakePaintTarget, BakeResolution, BakeSettings, BakedMap,
    BentNormalSettings, CageSettings, CageType, CommonBakeSettings, CurvatureMethod, CurvatureSettings, GroundPlaneSettings, HeightNormalization,
    HeightSettings, HighPolySettings, IdColorGenerator, IdColorSource, IdSettings, MapSettings, MeshCurvatureSettings, MeshMapSettings, MeshMatchMode,
    NormalMapCurvatureSettings, PositionAxis, PositionMode, PositionNormalizationScale, PositionSettings, RayDistribution, RaySettings, SelfOcclusion,
    SkewCorrectionMethod, SkewSettings, ThicknessNormalization, ThicknessSettings,
};
pub use blend::{BlendMode, blend1, blend3, lum, mix3};
pub use channel::{Channel, ChannelFormat, ChannelKind};
pub use layer::{
    ChannelBlend, CompareOp, CurvatureDetail, CurvatureMode, Decal, Effect, EffectKind, Fill, Filter, Generator, GeneratorKind, HeightMask, Layer, LayerId,
    LayerKind, Levels, LinkParam, LinkPreset, Mask, MaskBackground, MaterialLink, PathShape, Procedural, ProceduralKind, Projection, Source, gradient,
    hsl_adjust, per_unit,
};
pub use project::{
    AoMixing, BlockScales, Camera, DepthOfField, DisplaySettings, FORMAT_VERSION, MAX_RESOLUTION, MIN_RESOLUTION, NormalFormat, NormalMixing, Project,
    TextureSet, TileGrid, ToneMapping, UDIM_RANGE, udim_at,
};

#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum CoreError {
    #[error("no layer with id {}", .0.0)]
    NoLayer(LayerId),
    #[error("no texture set {0}")]
    NoTextureSet(usize),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Product name for user-facing text.
pub const APP_NAME: &str = "Freehold Texture";
/// Native project file extension.
pub const PROJECT_EXT: &str = "free-texture";
/// The extension the old app saved projects under. Still opened; written only when a person names a file
/// that way.
pub const OLD_PROJECT_EXT: &str = "tcraft";

/// Whether `ext` (no dot, any case) is a project's: Freehold's extension or the old app's.
pub fn is_project_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(PROJECT_EXT) || (ext.eq_ignore_ascii_case(OLD_PROJECT_EXT) && reads_old("extension:tcraft"))
}

/// Whether this build still reads the old app's `name` (an extension such as `extension:tcraft`).
/// Always true in a release build. In a debug build `FH_PROOF_OFF=<name>` turns that one read off, so
/// the tests that cover it can be shown to fail without it (the read-old proofs).
pub fn reads_old(name: &str) -> bool {
    if cfg!(debug_assertions) { std::env::var("FH_PROOF_OFF").map_or(true, |off| off != name) } else { true }
}

/// Where Save writes a project opened from `path` (Freehold): the same name under the new extension when
/// `path` has the old app's and that name is free, else `path` itself. The old file is left as it was.
pub fn save_path_for(path: &str) -> String {
    let p = std::path::Path::new(path);
    match p.extension().and_then(std::ffi::OsStr::to_str) {
        Some(ext) if ext.eq_ignore_ascii_case(OLD_PROJECT_EXT) && reads_old("extension:tcraft") => {
            let new = p.with_extension(PROJECT_EXT);
            if new.exists() { path.to_string() } else { new.to_string_lossy().into_owned() }
        }
        _ => path.to_string(),
    }
}
