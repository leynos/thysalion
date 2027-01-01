//! The scene document: the wire form of an authored scene (design §7.3).
//!
//! One Rust structure serves both encodings — JSON for authoring and diffing,
//! MessagePack for shipping. That is only true because of a closed rule on
//! what a document type may contain: integers, booleans, `String`, `SmolStr`,
//! `Option`, `Vec`, `BTreeMap` with string keys, plain derived enums, and other
//! document types. No manual `serde` implementation, no `Uuid`, no `chrono`, no
//! network address type, no `serde_json::Value`.
//!
//! The rule exists because `serde` lets an implementation branch on
//! [`Serializer::is_human_readable`](serde::Serializer::is_human_readable), and
//! a type that does so encodes differently in the two formats while
//! round-tripping perfectly in each. The offenders are few — the `std::net`
//! address types, `uuid::Uuid`, some `chrono` types — but the failure is
//! invisible until a shipped scene decodes differently from the authored one.
//! Type discipline avoids it; the round-trip property in
//! `tests/document_round_trip.rs` enforces it.
//!
//! Two further rules keep the encoding canonical, which design §12.3's save
//! content hashes depend on: every map is a `BTreeMap` with a string key, and
//! no field carries `#[serde(skip)]` or `#[serde(skip_serializing_if)]`, both
//! of which would make the encoded map length value-dependent.

mod sections;
mod voxel_type;
mod voxels;

use schemars::JsonSchema;
pub use sections::{
    AmbientBand,
    EntitiesDocument,
    KnowledgeDocument,
    Lighting,
    PrototypeDocument,
    SpawnDocument,
    SunPath,
};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
pub use voxel_type::{
    EmissionDocument,
    Face,
    MaterialClass,
    PassabilityDocument,
    PassabilityFaceDocument,
    SimProperties,
    SlopeDirection,
    VoxelTypeDocument,
};
pub use voxels::{
    ChunkCoordDocument,
    ChunkEntryDocument,
    ChunkPayloadDocument,
    ExtentDocument,
    VoxelPosDocument,
    VoxelRunDocument,
};

/// The document schema version this build writes and understands.
pub const SUPPORTED_VERSION: DocumentVersion = DocumentVersion { major: 1, minor: 0 };

/// The scene format's schema version.
///
/// A major/minor pair with an accepted *range*, not a single monotonic integer
/// against a whitelist. Adding a field bumps the minor and the field carries
/// `#[serde(default)]`; removing, retyping, or re-meaning a field bumps the
/// major. A whitelist would make every additive change breaking, and the
/// collision is immediate — phase 3 adds a fog volume to the lighting section,
/// and the checked-in fixtures would fail to load until regenerated.
///
/// Not a semantic version: a file format has one axis of change, and semantic
/// versioning only invites arguments about which component to bump.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DocumentVersion {
    /// Incompatible reinterpretation of an existing field.
    pub major: u16,
    /// Additive change; readers of an older minor still work.
    pub minor: u16,
}

impl DocumentVersion {
    /// Whether a reader supporting `self` can read a document declaring
    /// `document`.
    #[must_use]
    pub const fn accepts(self, document: Self) -> bool {
        self.major == document.major && document.minor <= self.minor
    }

    /// Builds a schema for the versions accepted by this reader.
    /// # Examples
    /// ```
    /// use thysalion_world::scene::document::DocumentVersion;
    /// let schema = DocumentVersion { major: 1, minor: 2 }.acceptance_schema();
    /// assert!(
    ///     schema.as_value().get("properties").is_some(),
    ///     "the version schema describes major and minor properties",
    /// );
    /// ```
    #[must_use]
    pub fn acceptance_schema(self) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "properties": {
                "major": {
                    "type": "integer",
                    "const": self.major,
                    "minimum": self.major,
                    "maximum": self.major,
                },
                "minor": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": self.minor,
                },
            },
            "required": ["major", "minor"],
            "additionalProperties": false,
        })
    }
}

/// Uses the build's declared version for the scene document's schema.
fn supported_version_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    SUPPORTED_VERSION.acceptance_schema()
}

impl core::fmt::Display for DocumentVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// One authored scene, as it appears on the wire.
///
/// Field order is the declaration order below, and `serde` preserves it, which
/// is half of what makes the encoding byte-stable; the other half is that every
/// map is sorted. Both are load-bearing for design §12.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    /// Schema version. Read by a permissive probe before this structure is
    /// deserialized, so an unsupported version reports itself as one rather
    /// than as an unknown field.
    #[schemars(schema_with = "supported_version_schema")]
    pub version: DocumentVersion,
    /// The scene's stable machine name.
    pub name: SmolStr,
    /// Grid bounds, in voxels. A multiple of `chunk_size` on every axis.
    pub dimensions: ExtentDocument,
    /// Chunk edge length, in voxels. Design §7.1 fixes this at 32.
    #[schemars(range(equal = crate::grid::DESIGN_CHUNK_SIZE))]
    pub chunk_size: u32,
    /// The ordered palette. Index zero is always air.
    #[schemars(length(min = 1, max = super::palette::MAX_PALETTE_ENTRIES))]
    pub palette: Vec<VoxelTypeDocument>,
    /// Populated chunks, sorted by coordinate. An absent chunk is all air.
    pub voxels: Vec<ChunkEntryDocument>,
    /// Prototypes and spawns.
    pub entities: EntitiesDocument,
    /// Sun path, ambient bands, and probe spacing.
    pub lighting: Lighting,
    /// The scene's named graph and its TriG sources.
    pub knowledge: KnowledgeDocument,
}

/// A deliberately permissive view of a document's version field.
///
/// Decoding probes this *before* attempting [`SceneDocument`], so a document
/// from a future build is reported as an unsupported version rather than as a
/// confusing complaint about an unknown field. It therefore must **not** carry
/// `deny_unknown_fields`: its whole job is to ignore everything it does not
/// recognize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct VersionProbe {
    /// The declared schema version.
    pub version: DocumentVersion,
}

#[cfg(test)]
mod tests {
    //! Checks that the generated version schema matches the loader's policy.
    use proptest::prelude::*;

    use super::DocumentVersion;
    proptest! {
        #[test]
        fn acceptance_schema_agrees_with_accepts(
            major in any::<u16>(), minor in any::<u16>(),
            candidate_parts in (any::<bool>(), any::<u16>(), any::<u16>(), -2_i32..=2),
        ) {
            let supported = DocumentVersion { major, minor };
            let nearby_minor = u16::try_from(
                (i32::from(minor) + candidate_parts.3).clamp(0, i32::from(u16::MAX)),
            )
            .expect("the clamped minor version fits in u16");
            let candidate = DocumentVersion {
                major: if candidate_parts.0 { major } else { candidate_parts.1 },
                minor: if candidate_parts.0 {
                    nearby_minor
                } else { candidate_parts.2 },
            };
            let validator = jsonschema::validator_for(supported.acceptance_schema().as_value())
            .expect("the version acceptance schema must compile");
            let accepts = |version: DocumentVersion| validator.is_valid(&serde_json::json!({
                "major": version.major,
                "minor": version.minor,
            }));
            prop_assert_eq!(
                accepts(candidate),
                supported.accepts(candidate),
                "schema acceptance must match loader policy",
            );
            let other_major = u16::from(major == 0);
            prop_assert!(accepts(supported), "the schema accepts the supported version");
            prop_assert!(
                !accepts(DocumentVersion { major: other_major, minor: supported.minor }),
                "the schema rejects a different major",
            );
            let invalid_shapes = [
                serde_json::json!({"major": "one", "minor": minor}),
                serde_json::json!({"major": major, "minor": minor, "extra": true}),
            ];
            prop_assert!(invalid_shapes.iter().all(|value| !validator.is_valid(value)),
                "wrong types and extra properties must be rejected");
        }
    }
}
