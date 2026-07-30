//! Skills Registry SDK for Tenzro Network
//!
//! This module provides skill registration, discovery, and execution
//! functionality for the Tenzro Skills Registry.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Skills client for Skills Registry operations
///
/// # Example
///
/// ```no_run
/// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let config = SdkConfig::testnet();
/// # let client = TenzroClient::connect(config).await?;
/// let skills = client.skill();
///
/// // Search for skills
/// let results = skills.search("blockchain analysis", None).await?;
/// println!("Found {} skills", results.len());
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct SkillClient {
    rpc: Arc<RpcClient>,
}

impl SkillClient {
    /// Creates a new skill client
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Registers a new skill in the Skills Registry
    ///
    /// # Arguments
    ///
    /// * `params` - Skill registration parameters
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # use tenzro_sdk::skill::RegisterSkillParams;
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let skill = skills.register(RegisterSkillParams {
    ///     name: "sentiment-analysis".to_string(),
    ///     version: "1.0.0".to_string(),
    ///     creator_did: "did:tenzro:human:abc123".to_string(),
    ///     description: "Analyzes text sentiment using NLP".to_string(),
    ///     input_schema: serde_json::json!({"type": "object", "properties": {"text": {"type": "string"}}}),
    ///     output_schema: serde_json::json!({"type": "object", "properties": {"sentiment": {"type": "string"}}}),
    ///     tags: vec!["nlp".to_string(), "sentiment".to_string()],
    ///     ..Default::default()
    /// }).await?;
    /// println!("Registered skill: {}", skill.skill_id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn register(&self, params: RegisterSkillParams) -> SdkResult<SkillInfo> {
        self.rpc
            .call(
                "tenzro_registerSkill",
                serde_json::json!([{
                    "name": params.name,
                    "version": params.version,
                    "creator_did": params.creator_did,
                    "description": params.description,
                    "input_schema": params.input_schema,
                    "output_schema": params.output_schema,
                    "tags": params.tags,
                    "required_capabilities": params.required_capabilities,
                    "category": params.category,
                    "endpoint": params.endpoint,
                    "price_per_call": params.price_per_call,
                    "creator_wallet": params.creator_wallet,
                    "bundle": params.bundle,
                }]),
            )
            .await
    }

    /// Lists skills from the registry with optional filtering
    ///
    /// # Arguments
    ///
    /// * `filter` - Optional filter parameters
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # use tenzro_sdk::skill::SkillFilter;
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let list = skills.list(Some(SkillFilter {
    ///     tag: Some("nlp".to_string()),
    ///     creator_did: None,
    ///     limit: Some(20),
    ///     offset: None,
    /// })).await?;
    /// println!("Found {} skills", list.len());
    /// # Ok(())
    /// # }
    /// ```
    pub async fn list(&self, filter: Option<SkillFilter>) -> SdkResult<Vec<SkillInfo>> {
        let params = filter.map(filter_to_params).unwrap_or_default();

        self.rpc
            .call(
                "tenzro_listSkills",
                serde_json::json!([serde_json::Value::Object(params)]),
            )
            .await
    }

    /// Searches skills by free-text query over name, description and tags
    ///
    /// # Arguments
    ///
    /// * `query` - Search query string
    /// * `filter` - Optional narrowing applied on top of the text match
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # use tenzro_sdk::skill::SkillFilter;
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let results = skills
    ///     .search(
    ///         "image classification",
    ///         Some(SkillFilter {
    ///             bundled_only: Some(true),
    ///             ..Default::default()
    ///         }),
    ///     )
    ///     .await?;
    /// for skill in &results {
    ///     println!("{}: {}", skill.name, skill.description);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn search(
        &self,
        query: &str,
        filter: Option<SkillFilter>,
    ) -> SdkResult<Vec<SkillInfo>> {
        let mut params = filter.map(filter_to_params).unwrap_or_default();
        params.insert("query".to_string(), serde_json::json!(query));

        self.rpc
            .call(
                "tenzro_searchSkills",
                serde_json::json!([serde_json::Value::Object(params)]),
            )
            .await
    }

    /// Executes a skill with the given input
    ///
    /// # Arguments
    ///
    /// * `skill_id` - The skill to execute
    /// * `input` - Input data for the skill (must conform to the skill's input schema)
    /// * `pin` - Optional version/artifact pin. The registry is permissionless,
    ///   so pinning is how a caller fixes exactly which bytes it pays to run:
    ///   a mismatch is refused before settlement. Passing `None` accepts
    ///   whatever the publisher currently serves.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # use tenzro_sdk::skill::SkillPin;
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let result = skills.use_skill(
    ///     "skill-abc123",
    ///     serde_json::json!({"text": "This product is excellent!"}),
    ///     Some(SkillPin {
    ///         expected_version: Some("1.0.0".to_string()),
    ///         expected_sha256: None,
    ///     }),
    /// ).await?;
    /// println!("Result: {}", result.output);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn use_skill(
        &self,
        skill_id: &str,
        input: serde_json::Value,
        pin: Option<SkillPin>,
    ) -> SdkResult<SkillExecutionResult> {
        let pin = pin.unwrap_or_default();
        self.rpc
            .call(
                "tenzro_useSkill",
                serde_json::json!([{
                    "skill_id": skill_id,
                    "input": input,
                    "expected_version": pin.expected_version,
                    "expected_sha256": pin.expected_sha256,
                }]),
            )
            .await
    }

    /// Gets a skill by its ID
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let skill = skills.get("skill-abc123").await?;
    /// println!("Skill: {} v{}", skill.name, skill.version);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get(&self, skill_id: &str) -> SdkResult<SkillInfo> {
        self.rpc
            .call(
                "tenzro_getSkill",
                serde_json::json!([{ "skill_id": skill_id }]),
            )
            .await
    }

    /// Gets usage statistics for a skill
    ///
    /// # Arguments
    ///
    /// * `skill_id` - The skill to get usage stats for
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let skills = client.skill();
    /// let usage = skills.get_skill_usage("skill-abc123").await?;
    /// println!("Total invocations: {}", usage.total_invocations);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_skill_usage(&self, skill_id: &str) -> SdkResult<SkillUsage> {
        self.rpc
            .call(
                "tenzro_getSkillUsage",
                serde_json::json!([{ "skill_id": skill_id }]),
            )
            .await
    }

    /// Updates an existing skill in the registry
    ///
    /// Only the skill creator can update a skill. All fields in `params`
    /// are optional; only provided fields are updated.
    ///
    /// # Arguments
    ///
    /// * `skill_id` - The skill to update
    /// * `params` - Update parameters (all fields optional)
    pub async fn update(&self, skill_id: &str, params: UpdateSkillParams) -> SdkResult<SkillInfo> {
        let mut body = serde_json::json!({
            "skill_id": skill_id,
            "name": params.name,
            "version": params.version,
            "description": params.description,
            "input_schema": params.input_schema,
            "output_schema": params.output_schema,
            "tags": params.tags,
            "category": params.category,
            "endpoint": params.endpoint,
            "status": params.status,
            "price_per_call": params.price_per_call,
        });
        // `bundle: null` means "withdraw the artifact", so the key is only
        // sent when the caller actually said something about it.
        if let Some(bundle) = params.bundle {
            body["bundle"] = match bundle {
                BundleUpdate::Withdraw => serde_json::Value::Null,
                BundleUpdate::Republish(b) => serde_json::json!(b),
            };
        }

        self.rpc
            .call("tenzro_updateSkill", serde_json::json!([body]))
            .await
    }
}

/// Content-addressed artifact a skill runs.
///
/// `uri` is a `tenzro://blob/<blake3-hex>` locator, so the transport verifies
/// BLAKE3 on fetch. `sha256` is the canonical Tenzro hash of the same bytes,
/// which is what a caller pins.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillBundle {
    /// `tenzro://blob/<blake3-hex>` locator for the artifact bytes
    pub uri: String,
    /// Hex-encoded SHA-256 of the artifact bytes (64 lowercase chars)
    pub sha256: String,
    /// Size of the artifact in bytes
    pub size_bytes: u64,
}

/// What an update should do to a skill's published artifact
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BundleUpdate {
    /// Publish new bytes; pins on the old digest now fail closed
    Republish(SkillBundle),
    /// Withdraw the artifact, leaving an endpoint-only skill
    Withdraw,
}

/// Version and/or artifact pin supplied at invocation time
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillPin {
    /// Refuse unless the registry holds exactly this version
    pub expected_version: Option<String>,
    /// Refuse unless the registry holds exactly this artifact digest
    pub expected_sha256: Option<String>,
}

/// Parameters for registering a new skill
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegisterSkillParams {
    /// Skill name
    pub name: String,
    /// Semantic version (e.g., "1.0.0")
    pub version: String,
    /// DID of the skill creator
    pub creator_did: String,
    /// Human-readable description
    pub description: String,
    /// JSON Schema for the skill's input
    pub input_schema: serde_json::Value,
    /// JSON Schema for the skill's output
    pub output_schema: serde_json::Value,
    /// Discovery tags
    pub tags: Vec<String>,
    /// Capabilities an invoking agent must hold
    pub required_capabilities: Vec<String>,
    /// Category (e.g. "ai", "defi", "data")
    pub category: Option<String>,
    /// Endpoint serving the skill, when it is not bundled as bytes
    pub endpoint: Option<String>,
    /// Price per call in TNZO base units, as a decimal string. Non-zero
    /// requires `creator_wallet`.
    pub price_per_call: Option<String>,
    /// Wallet receiving the creator share of a paid invocation
    pub creator_wallet: Option<String>,
    /// Content-addressed artifact callers can pin
    pub bundle: Option<SkillBundle>,
}

/// Filter parameters for listing skills
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillFilter {
    /// Filter by tag
    pub tag: Option<String>,
    /// Filter by creator DID
    pub creator_did: Option<String>,
    /// Filter by category
    pub category: Option<String>,
    /// Filter by required capability
    pub capability: Option<String>,
    /// Only return skills that publish a pinnable artifact
    pub bundled_only: Option<bool>,
    /// Include inactive and deprecated rows (default hides them)
    pub include_inactive: Option<bool>,
    /// Limit number of results
    pub limit: Option<u32>,
    /// Offset for pagination
    pub offset: Option<u32>,
}

/// Projects a filter onto the wire shape shared by `tenzro_listSkills` and
/// `tenzro_searchSkills`. Absent keys mean "no constraint", so only the fields
/// the caller set are emitted.
fn filter_to_params(f: SkillFilter) -> serde_json::Map<String, serde_json::Value> {
    let mut params = serde_json::Map::new();
    if let Some(tag) = f.tag {
        params.insert("tag".to_string(), serde_json::json!(tag));
    }
    if let Some(creator) = f.creator_did {
        params.insert("creator_did".to_string(), serde_json::json!(creator));
    }
    if let Some(category) = f.category {
        params.insert("category".to_string(), serde_json::json!(category));
    }
    if let Some(capability) = f.capability {
        params.insert("capability".to_string(), serde_json::json!(capability));
    }
    if let Some(bundled_only) = f.bundled_only {
        params.insert("bundled_only".to_string(), serde_json::json!(bundled_only));
    }
    if let Some(true) = f.include_inactive {
        params.insert("active_only".to_string(), serde_json::json!(false));
    }
    if let Some(lim) = f.limit {
        params.insert("limit".to_string(), serde_json::json!(lim));
    }
    if let Some(off) = f.offset {
        params.insert("offset".to_string(), serde_json::json!(off));
    }
    params
}

/// Parameters for updating a skill
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateSkillParams {
    /// New name (optional)
    pub name: Option<String>,
    /// New version (optional)
    pub version: Option<String>,
    /// New description (optional)
    pub description: Option<String>,
    /// New input schema (optional)
    pub input_schema: Option<serde_json::Value>,
    /// New output schema (optional)
    pub output_schema: Option<serde_json::Value>,
    /// New tags (optional)
    pub tags: Option<Vec<String>>,
    /// New category (optional)
    pub category: Option<String>,
    /// New endpoint (optional)
    pub endpoint: Option<String>,
    /// New status: "active", "inactive" or "deprecated"
    pub status: Option<String>,
    /// New price per call in TNZO base units, as a decimal string
    pub price_per_call: Option<String>,
    /// Republish or withdraw the published artifact
    pub bundle: Option<BundleUpdate>,
}

/// Skill information from the registry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillInfo {
    /// Unique skill ID
    #[serde(default)]
    pub skill_id: String,
    /// Skill name
    #[serde(default)]
    pub name: String,
    /// Semantic version
    #[serde(default)]
    pub version: String,
    /// Creator DID
    #[serde(default)]
    pub creator_did: String,
    /// Human-readable description
    #[serde(default)]
    pub description: String,
    /// Input JSON Schema
    #[serde(default)]
    pub input_schema: serde_json::Value,
    /// Output JSON Schema
    #[serde(default)]
    pub output_schema: serde_json::Value,
    /// Discovery tags
    #[serde(default)]
    pub tags: Vec<String>,
    /// Pricing model
    #[serde(default)]
    pub pricing: Option<serde_json::Value>,
    /// Number of times this skill has been used
    #[serde(default)]
    pub usage_count: u64,
    /// Registration timestamp
    #[serde(default)]
    pub created_at: u64,
}

/// Usage statistics for a skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillUsage {
    /// Skill ID
    #[serde(default)]
    pub skill_id: String,
    /// Total number of invocations
    #[serde(default)]
    pub total_invocations: u64,
    /// Timestamp of the last usage (ISO 8601), if ever used
    #[serde(default)]
    pub last_used: Option<String>,
}

/// Result from executing a skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillExecutionResult {
    /// Execution ID
    #[serde(default)]
    pub execution_id: String,
    /// Skill ID that was executed
    #[serde(default)]
    pub skill_id: String,
    /// Output data from the skill
    #[serde(default)]
    pub output: serde_json::Value,
    /// Execution status
    #[serde(default)]
    pub status: String,
    /// Execution duration in milliseconds
    #[serde(default)]
    pub duration_ms: u64,
    /// Cost charged (in TNZO wei, as decimal string)
    #[serde(default)]
    pub cost: Option<String>,
}
