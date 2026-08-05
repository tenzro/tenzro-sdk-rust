//! Core types for the Tenzro SDK
//!
//! Lightweight type definitions used across the SDK. These are self-contained
//! versions of the types from `tenzro-types` so the SDK can be published
//! standalone on crates.io without workspace path dependencies.

use serde::{Deserialize, Serialize};
use std::fmt;

// ---------------------------------------------------------------------------
// Address
// ---------------------------------------------------------------------------

/// A 32-byte on-chain address.
///
/// Serialises to / deserialises from a `"0x..."` hex string for JSON-RPC
/// compatibility.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Address(pub [u8; 32]);

impl Address {
    /// Creates a new Address from a 32-byte array.
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the zero address (all bytes `0x00`).
    pub fn zero() -> Self {
        Self([0u8; 32])
    }

    /// Returns the underlying bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Creates an Address from a hex string (with or without `0x` prefix).
    ///
    /// Returns `None` if the string is not valid hex or is not exactly 32 bytes.
    pub fn from_hex(hex_str: &str) -> Option<Self> {
        let stripped = hex_str.strip_prefix("0x").unwrap_or(hex_str);
        let bytes = hex::decode(stripped).ok()?;
        if bytes.len() == 32 {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            Some(Self(arr))
        } else if bytes.len() == 20 {
            // EVM-style 20-byte address — widened left-aligned (20 significant
            // bytes then a zero tail), which is the key the node's token ledger
            // is written under. Right-aligning here produced an address that
            // serialized to a perfectly valid 64-hex string the node had no
            // entry for, so balances read 0 and transfers went nowhere
            // recoverable.
            let mut arr = [0u8; 32];
            arr[..20].copy_from_slice(&bytes);
            Some(Self(arr))
        } else {
            None
        }
    }

    /// Returns the address as a `0x`-prefixed hex string.
    pub fn to_hex(&self) -> String {
        format!("0x{}", hex::encode(self.0))
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Address({})", self.to_hex())
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

impl Serialize for Address {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Address::from_hex(&s).ok_or_else(|| serde::de::Error::custom("invalid address hex"))
    }
}

impl Default for Address {
    fn default() -> Self {
        Self::zero()
    }
}

// ---------------------------------------------------------------------------
// ModelInfo
// ---------------------------------------------------------------------------

/// Information about an AI model registered on Tenzro Network.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Unique model identifier
    #[serde(default)]
    pub model_id: String,
    /// Model name
    #[serde(default)]
    pub name: String,
    /// Model version
    #[serde(default)]
    pub version: String,
    /// Model description
    #[serde(default)]
    pub description: String,
    /// Model modality (e.g., "text", "image", "audio")
    #[serde(default)]
    pub modality: serde_json::Value,
    /// Model architecture
    #[serde(default)]
    pub architecture: String,
    /// Model provider address
    #[serde(default)]
    pub provider: serde_json::Value,
    /// Model hash for verification
    #[serde(default)]
    pub model_hash: serde_json::Value,
    /// Model parameters
    #[serde(default)]
    pub parameters: serde_json::Value,
    /// Model pricing
    #[serde(default)]
    pub pricing: serde_json::Value,
    /// Model status
    #[serde(default)]
    pub status: serde_json::Value,
    /// Model metadata
    #[serde(default)]
    pub metadata: serde_json::Value,
    /// Whether the model accepts image input (vision-language). When true,
    /// `mmproj` carries the projector filename llama.cpp loads via `--mmproj`.
    #[serde(default)]
    pub multimodal: bool,
    /// Multimodal projector filename for vision-capable models. `None` for
    /// text-only models. Populated from `tenzro_modelMetadata`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mmproj: Option<MmprojSpec>,
    /// Catalog-recommended serving profile (sampler defaults, chat-template
    /// requirement, reasoning default). `None` when the source response
    /// didn't include it (e.g. a plain `tenzro_listModels` row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serving: Option<ServingProfile>,
    /// BLAKE3 content hash of the model weights (32 bytes). Set once weights
    /// are content-addressed; a fetcher verifies downloaded bytes against this
    /// before load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3_hash: Option<[u8; 32]>,
    /// Content-addressed locator for the weights, e.g.
    /// `tenzro://model/<id>@<blake3-hex>` or `tenzro://blob/<blake3-hex>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenzro_uri: Option<String>,
    /// Known peer locators for the weights, tried before falling back to the
    /// origin (e.g. HuggingFace Hub).
    #[serde(default)]
    pub peer_hints: Vec<PeerHintRecord>,
}

/// A peer locator for content-addressed model weights.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerHintRecord {
    /// Content-addressed locator (`tenzro://blob/<hash>` or
    /// `tenzro://model/<id>@<hash>`).
    #[serde(default)]
    pub tenzro_uri: String,
    /// Optional SHA-256 of the referenced bytes (64-hex), used as a
    /// belt-and-braces check on top of the transport's BLAKE3 verification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256_hex: Option<String>,
}

/// One weight-file record in a canonical model-hash manifest. Each file
/// carries both its SHA-256 and BLAKE3 (64-hex each) plus its size in bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFileRecord {
    /// Weight filename (single GGUF, or one member of an ONNX bundle).
    #[serde(default)]
    pub filename: String,
    /// SHA-256 of the file contents (64-hex).
    #[serde(default)]
    pub sha256: String,
    /// BLAKE3 of the file contents (64-hex).
    #[serde(default)]
    pub blake3: String,
    /// File size in bytes.
    #[serde(default)]
    pub size: u64,
}

/// The canonical content-hash record for a model in the transparency log.
/// This is the trust root a fetcher verifies downloaded weights against
/// before load.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalModelHash {
    /// Model identifier.
    #[serde(default)]
    pub model_id: String,
    /// BLAKE3 over the canonical weight bytes (64-hex).
    #[serde(default)]
    pub blake3: String,
    /// SHA-256 over the canonical weight bytes (64-hex).
    #[serde(default)]
    pub sha256: String,
    /// Hash binding the per-file manifest (64-hex).
    #[serde(default)]
    pub manifest_hash: String,
    /// DID of the recorder that first anchored this hash.
    #[serde(default)]
    pub recorder_did: String,
    /// Epoch at which the hash was recorded.
    #[serde(default)]
    pub recorded_at_epoch: u64,
    /// Whether the record was set by a governance override rather than the
    /// permissionless first-recorder path.
    #[serde(default)]
    pub governance_overridden: bool,
}

/// Multimodal projector descriptor for a vision-capable model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MmprojSpec {
    /// Projector filename within the model's HF repo (e.g. `mmproj-F16.gguf`).
    #[serde(default)]
    pub filename: String,
}

/// Catalog-recommended serving configuration for a model. Mirrors the
/// `serving` object returned by `tenzro_modelMetadata`. These are the
/// model author's recommended defaults; per-request parameters override them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServingProfile {
    /// Sampling temperature.
    #[serde(default)]
    pub temperature: f32,
    /// Nucleus (top-p) sampling cutoff.
    #[serde(default)]
    pub top_p: f32,
    /// Top-k cutoff (0 = disabled).
    #[serde(default)]
    pub top_k: u32,
    /// Min-p cutoff (0.0 = disabled).
    #[serde(default)]
    pub min_p: f32,
    /// Presence penalty (0.0 = disabled).
    #[serde(default)]
    pub presence_penalty: f32,
    /// Whether the chat template (`--jinja`) is required for correct output.
    #[serde(default)]
    pub jinja_required: bool,
    /// Whether reasoning/thinking mode is on by default for this model.
    #[serde(default)]
    pub reasoning_default: bool,
}

// ---------------------------------------------------------------------------
// AgentIdentity
// ---------------------------------------------------------------------------

/// Identity of an AI agent on Tenzro Network.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentIdentity {
    /// Unique agent identifier
    #[serde(default)]
    pub agent_id: String,
    /// Agent on-chain address
    #[serde(default)]
    pub address: serde_json::Value,
    /// Agent name
    #[serde(default)]
    pub name: String,
    /// Agent version
    #[serde(default)]
    pub version: String,
    /// Agent creator/owner address
    #[serde(default)]
    pub creator: serde_json::Value,
}

// ---------------------------------------------------------------------------
// AgentTemplate
// ---------------------------------------------------------------------------

/// An agent template published to the Tenzro Network marketplace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTemplate {
    /// Unique template identifier
    #[serde(default)]
    pub template_id: String,
    /// Template name
    #[serde(default)]
    pub name: String,
    /// Detailed description
    #[serde(default)]
    pub description: String,
    /// Template type (e.g., "autonomous", "specialist")
    #[serde(default)]
    pub template_type: serde_json::Value,
    /// Creator address
    #[serde(default)]
    pub creator: serde_json::Value,
    /// Version string
    #[serde(default)]
    pub version: String,
    /// Current status
    #[serde(default)]
    pub status: serde_json::Value,
    /// Creation timestamp
    #[serde(default)]
    pub created_at: serde_json::Value,
    /// Last update timestamp
    #[serde(default)]
    pub updated_at: serde_json::Value,
    /// Agent capabilities
    #[serde(default)]
    pub capabilities: Vec<serde_json::Value>,
    /// Runtime requirements
    #[serde(default)]
    pub runtime_requirements: serde_json::Value,
    /// Pricing model
    #[serde(default)]
    pub pricing: serde_json::Value,
    /// System prompt
    #[serde(default)]
    pub system_prompt: String,
    /// Example interactions
    #[serde(default)]
    pub examples: Vec<serde_json::Value>,
    /// Discovery tags
    #[serde(default)]
    pub tags: Vec<String>,
    /// Download count
    #[serde(default)]
    pub download_count: u64,
    /// Average rating (0-100)
    #[serde(default)]
    pub rating: u8,
    /// Content hash
    #[serde(default)]
    pub content_hash: Option<String>,
    /// Documentation URL
    #[serde(default)]
    pub docs_url: Option<String>,
    /// Optional creator DID (did:tenzro:...) bound at registration time
    #[serde(default)]
    pub creator_did: Option<String>,
    /// Creator payout wallet — mandatory for any non-free pricing, receives the
    /// per-invocation fee minus the `AGENT_MARKETPLACE_COMMISSION_BPS` network commission
    #[serde(default)]
    pub creator_wallet: Option<String>,
    /// Total successful invocations through `tenzro_runAgentTemplate`
    #[serde(default)]
    pub invocation_count: u64,
    /// Total TNZO revenue collected across all invocations (pre-split)
    #[serde(default)]
    pub total_revenue: u128,
}

// ---------------------------------------------------------------------------
// TaskInfo
// ---------------------------------------------------------------------------

/// A task posted to the Tenzro Network task marketplace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskInfo {
    /// Unique task identifier
    #[serde(default)]
    pub task_id: String,
    /// Task title
    #[serde(default)]
    pub title: String,
    /// Task description
    #[serde(default)]
    pub description: String,
    /// Task type
    #[serde(default)]
    pub task_type: serde_json::Value,
    /// Poster address
    #[serde(default)]
    pub poster: serde_json::Value,
    /// Task status
    #[serde(default)]
    pub status: serde_json::Value,
    /// Maximum price in TNZO wei
    #[serde(default)]
    pub max_price: serde_json::Value,
    /// Task input data
    #[serde(default)]
    pub input: String,
    /// Task output/result
    #[serde(default)]
    pub output: Option<String>,
    /// Assigned agent
    #[serde(default)]
    pub assigned_agent: Option<String>,
    /// Creation timestamp
    #[serde(default)]
    pub created_at: serde_json::Value,
}

// ---------------------------------------------------------------------------
// TaskQuote
// ---------------------------------------------------------------------------

/// A quote submitted by a provider for a marketplace task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskQuote {
    /// The task being quoted
    #[serde(default)]
    pub task_id: String,
    /// Provider address
    #[serde(default)]
    pub provider: serde_json::Value,
    /// Quoted price in TNZO wei
    #[serde(default)]
    pub price: serde_json::Value,
    /// Estimated duration in seconds
    #[serde(default)]
    pub estimated_duration_secs: u64,
    /// Model the provider will use
    #[serde(default)]
    pub model_id: String,
    /// Provider confidence (0-100)
    #[serde(default)]
    pub confidence: u8,
    /// Additional notes
    #[serde(default)]
    pub notes: Option<String>,
}
