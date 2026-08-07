//! Inference SDK for Tenzro Network
//!
//! This module provides AI model inference functionality.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use crate::types::{CanonicalModelHash, ModelFileRecord, ModelInfo};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Inference client for AI model operations
///
/// # Example
///
/// ```no_run
/// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let config = SdkConfig::testnet();
/// # let client = TenzroClient::connect(config).await?;
/// let inference = client.inference();
///
/// // List available models
/// let models = inference.list_models().await?;
/// println!("Found {} models", models.len());
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct InferenceClient {
    rpc: Arc<RpcClient>,
}

impl InferenceClient {
    /// Creates a new inference client
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Lists all available models on the network
    pub async fn list_models(&self) -> SdkResult<Vec<ModelInfo>> {
        self.rpc
            .call("tenzro_listModels", serde_json::json!([]))
            .await
    }

    /// Reads the canonical content-hash record for a model from the
    /// transparency log. This is the trust root a fetcher verifies downloaded
    /// weights against before load. Open — no auth. The node returns JSON-RPC
    /// `-32004` when no hash is recorded — surfaces as `SdkError::RpcError`.
    pub async fn get_model_hash(&self, model_id: &str) -> SdkResult<CanonicalModelHash> {
        self.rpc
            .call(
                "tenzro_getModelHash",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Lists every recorded canonical model hash. Open — no auth.
    pub async fn list_model_hashes(&self) -> SdkResult<ModelHashList> {
        self.rpc
            .call("tenzro_listModelHashes", serde_json::json!([]))
            .await
    }

    /// Anchors a canonical model hash in the transparency log. Permissionless:
    /// first recorder wins. Re-asserting an identical hash is idempotent; a
    /// differing hash for an already-recorded model is rejected (JSON-RPC
    /// `-32005`) so tampering is visible. `files` carries one record per weight
    /// file (single GGUF, or one per ONNX bundle member), each with the file's
    /// SHA-256 + BLAKE3 (64-hex) + size.
    pub async fn record_model_hash(
        &self,
        model_id: &str,
        files: &[ModelFileRecord],
    ) -> SdkResult<CanonicalModelHash> {
        self.rpc
            .call(
                "tenzro_recordModelHash",
                serde_json::json!([{ "model_id": model_id, "files": files }]),
            )
            .await
    }

    /// Submits an inference request to a model
    pub async fn request(
        &self,
        model_id: &str,
        input: &str,
        max_tokens: Option<u32>,
    ) -> SdkResult<InferenceResult> {
        let mut params = serde_json::json!({
            "model_id": model_id,
            "input": input,
        });

        if let Some(mt) = max_tokens {
            params["max_tokens"] = serde_json::json!(mt);
        }

        self.rpc
            .call("tenzro_inferenceRequest", serde_json::json!([params]))
            .await
    }

    /// Estimates the cost of an inference request
    pub async fn estimate_cost(&self, _model_id: &str, input_tokens: u32) -> SdkResult<u64> {
        let cost_per_input_token = 10u64;
        let cost_per_output_token = 20u64;
        let estimated_output_tokens = input_tokens * 2;

        let total_cost = (input_tokens as u64 * cost_per_input_token)
            + (estimated_output_tokens as u64 * cost_per_output_token);

        Ok(total_cost)
    }

    /// Resolves an intent to the best model without naming one. Discovery
    /// only: no provider is dialed and no spend is recorded, but the per-DID
    /// budget gate and the wallet-balance ceiling are still consulted, so an
    /// unaffordable request is rejected at discovery time. Feed the returned
    /// `model_id` into [`InferenceClient::request`] or a chat surface to run
    /// it.
    pub async fn route_intent(&self, params: &IntentParams) -> SdkResult<RouteDecision> {
        self.rpc
            .call("tenzro_routeIntent", serde_json::json!([params.to_json()]))
            .await
    }

    /// Resolves an intent to a model and runs a chat completion through the
    /// same path a named-model request takes. `messages` is the rich chat
    /// shape (role/content turns). The chosen route is attached to the
    /// response under `route`. Returns the raw chat response object.
    pub async fn chat_by_intent(
        &self,
        params: &IntentParams,
        messages: serde_json::Value,
    ) -> SdkResult<serde_json::Value> {
        let mut body = params.to_json();
        body["messages"] = messages;
        self.rpc
            .call("tenzro_chatByIntent", serde_json::json!([body]))
            .await
    }

    /// Reports how a routed call turned out, so per-cluster error rates
    /// reflect what happened rather than only what the catalog declares.
    /// `cluster` is the `cluster` from the routing decision.
    ///
    /// In practice this carries [`RouteOutcome::Escalated`] — the outcome only
    /// the caller knows, because it means the caller took the answer to a
    /// stronger model. `resolved` and `failed` are already recorded by
    /// `chat_by_intent` from the dispatch itself. Reporting is advisory:
    /// `retained: false` in the response means the node has no difficulty
    /// index wired, so the feedback was accepted and discarded.
    pub async fn record_route_outcome(
        &self,
        model_id: &str,
        cluster: u32,
        outcome: RouteOutcome,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_recordRouteOutcome",
                serde_json::json!({
                    "model_id": model_id,
                    "cluster": cluster,
                    "outcome": outcome.as_str(),
                }),
            )
            .await
    }

    /// Reads the node's difficulty index: how many clusters it has discovered
    /// and how many prompts landed in each. With `model_id`, also returns that
    /// model's per-cluster outcome counters and error rate. An operator
    /// diagnostic — routing does not depend on it.
    pub async fn route_difficulty_stats(
        &self,
        model_id: Option<&str>,
    ) -> SdkResult<serde_json::Value> {
        let params = match model_id {
            Some(id) => serde_json::json!({ "model_id": id }),
            None => serde_json::json!({}),
        };
        self.rpc.call("tenzro_routeDifficultyStats", params).await
    }

    /// Satisfies a natural-language intent by planning and running an ordered
    /// set of capabilities — models, registered skills, registered tools, and
    /// agent/swarm delegation. One layer above [`InferenceClient::chat_by_intent`]:
    /// that resolves a single model; this composes models with the skill/tool
    /// registries and the swarm runtime. When `payer_address` is set, the
    /// plan's aggregate estimated cost is checked against the payer's wallet
    /// balance before any step runs; an over-budget plan is rejected.
    pub async fn orchestrate(
        &self,
        request: &OrchestrateRequest,
    ) -> SdkResult<OrchestrationOutcome> {
        self.rpc
            .call("tenzro_orchestrate", serde_json::json!([request.to_json()]))
            .await
    }

    /// Reads the inference router's live metrics snapshot: total requests
    /// routed, hedges dispatched, hedges won, and requests abandoned on the
    /// whole-request deadline. Returns the raw metrics object.
    pub async fn router_metrics(&self) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_getRouterMetrics", serde_json::json!({}))
            .await
    }

    /// Look up the cached provenance manifest for generated content by its
    /// 32-byte hex `content_hash` (with or without `0x` prefix). This is the
    /// machine-readable synthetic-content marker per EU AI Act Art. 50(2).
    /// The node returns JSON-RPC `-32004` when no manifest is cached for the
    /// hash — surfaces as `SdkError::RpcError`.
    pub async fn get_provenance(&self, content_hash: &str) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_getContentProvenance",
                serde_json::json!({ "content_hash": content_hash }),
            )
            .await
    }

    /// Reads back what one finished generation consumed and cost, by the id the
    /// caller already holds — a `chatcmpl-…` from a chat completion, or the
    /// `request_id` of a routed inference.
    ///
    /// Useful when a stream was consumed and the terminal chunk went by, or
    /// when reconciling a billing period against your own request log. The node
    /// returns JSON-RPC `-32004` when the id is unknown to it, which also
    /// covers a generation still running or one that failed before it could be
    /// recorded — surfaces as `SdkError::RpcError`.
    pub async fn get_generation(&self, id: &str) -> SdkResult<GenerationStats> {
        self.rpc
            .call("tenzro_getGeneration", serde_json::json!({ "id": id }))
            .await
    }

    /// Reads usage. Which tier comes back follows the filters given: pass both
    /// a model and a provider for the matching records, one for that model's or
    /// provider's rollup, neither for the global rollup plus the per-model and
    /// per-provider breakdowns.
    ///
    /// Records are the node's bounded ring of recent generations; the rollups
    /// are lifetime totals that survive restart.
    pub async fn list_inference_usage(
        &self,
        model_id: Option<&str>,
        provider: Option<&str>,
    ) -> SdkResult<InferenceUsage> {
        let mut params = serde_json::Map::new();
        if let Some(model_id) = model_id {
            params.insert("model_id".to_string(), serde_json::json!(model_id));
        }
        if let Some(provider) = provider {
            params.insert("provider".to_string(), serde_json::json!(provider));
        }
        self.rpc
            .call(
                "tenzro_listInferenceUsage",
                serde_json::Value::Object(params),
            )
            .await
    }
}

/// The shared intent fields consumed by `route_intent` and `chat_by_intent`.
///
/// Build with [`IntentParams::new`] and refine with the `with_*` setters.
/// `budget` is a decimal string in the smallest TNZO unit (a u128 exceeds
/// JSON's safe integer range).
#[derive(Debug, Clone, Default)]
pub struct IntentParams {
    /// Use case: `chat`, `code`, `reasoning`, `research`, `summarize`,
    /// `extract`, or `embed`.
    pub use_case: String,
    /// Per-request cost cap, smallest TNZO unit, decimal string.
    pub budget: Option<String>,
    /// Cost-quality knob in `[0.0, 1.0]`.
    pub optimize: Option<f64>,
    /// Reject any model below this tier (`cheap` | `strong`).
    pub quality_floor: Option<String>,
    /// Estimated input tokens for cost estimation.
    pub est_input_tokens: Option<u64>,
    /// Estimated output tokens for cost estimation.
    pub est_output_tokens: Option<u64>,
    /// Payer DID — enables the per-DID budget gate.
    pub payer_did: Option<String>,
    /// Payer wallet address (hex) — enables the wallet-balance ceiling.
    pub payer_address: Option<String>,
    /// Text the model will answer, used only to place the request in a
    /// difficulty cluster. It is not sent to any provider by `route_intent`.
    /// On `chat_by_intent` the node derives it from the chat turns, so it only
    /// needs setting when routing without dispatching.
    pub prompt: Option<String>,
}

impl IntentParams {
    /// Builds intent params for a use case with no other constraints.
    pub fn new(use_case: impl Into<String>) -> Self {
        Self {
            use_case: use_case.into(),
            ..Default::default()
        }
    }

    /// Sets the per-request budget cap (decimal string, smallest TNZO unit).
    #[must_use]
    pub fn with_budget(mut self, budget: impl Into<String>) -> Self {
        self.budget = Some(budget.into());
        self
    }

    /// Sets the cost-quality knob in `[0.0, 1.0]`.
    #[must_use]
    pub fn with_optimize(mut self, optimize: f64) -> Self {
        self.optimize = Some(optimize);
        self
    }

    /// Sets the minimum quality tier (`cheap` | `strong`).
    #[must_use]
    pub fn with_quality_floor(mut self, floor: impl Into<String>) -> Self {
        self.quality_floor = Some(floor.into());
        self
    }

    /// Sets the token estimates used for cost estimation.
    #[must_use]
    pub fn with_tokens(mut self, input: u64, output: u64) -> Self {
        self.est_input_tokens = Some(input);
        self.est_output_tokens = Some(output);
        self
    }

    /// Sets the payer DID (enables the per-DID budget gate).
    #[must_use]
    pub fn with_payer_did(mut self, did: impl Into<String>) -> Self {
        self.payer_did = Some(did.into());
        self
    }

    /// Sets the payer wallet address (enables the wallet-balance ceiling).
    #[must_use]
    pub fn with_payer_address(mut self, addr: impl Into<String>) -> Self {
        self.payer_address = Some(addr.into());
        self
    }

    /// Sets the prompt used to place the request in a difficulty cluster.
    #[must_use]
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// Serializes into the node's snake_case RPC param object.
    fn to_json(&self) -> serde_json::Value {
        let mut obj = serde_json::json!({ "use_case": self.use_case });
        if let Some(ref b) = self.budget {
            obj["budget"] = serde_json::json!(b);
        }
        if let Some(o) = self.optimize {
            obj["optimize"] = serde_json::json!(o);
        }
        if let Some(ref f) = self.quality_floor {
            obj["quality_floor"] = serde_json::json!(f);
        }
        if let Some(i) = self.est_input_tokens {
            obj["est_input_tokens"] = serde_json::json!(i);
        }
        if let Some(o) = self.est_output_tokens {
            obj["est_output_tokens"] = serde_json::json!(o);
        }
        if let Some(ref d) = self.payer_did {
            obj["payer_did"] = serde_json::json!(d);
        }
        if let Some(ref a) = self.payer_address {
            obj["payer_address"] = serde_json::json!(a);
        }
        if let Some(ref p) = self.prompt {
            obj["prompt"] = serde_json::json!(p);
        }
        obj
    }
}

/// The model-selection decision returned by `route_intent`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteDecision {
    /// Chosen model id.
    #[serde(default)]
    pub model_id: String,
    /// Selected tier label.
    #[serde(default)]
    pub tier: String,
    /// Estimated cost, smallest TNZO unit, decimal string.
    #[serde(default)]
    pub estimated_cost: String,
    /// Ordered fallback model ids.
    #[serde(default)]
    pub fallback_chain: Vec<String>,
    /// Difficulty cluster the prompt landed in. `None` when no prompt was
    /// supplied or the node has no embedding model loaded. Echo it back to
    /// [`InferenceClient::record_route_outcome`] so the observation lands on
    /// the right cluster.
    #[serde(default)]
    pub cluster: Option<u32>,
    /// The chosen model's observed adverse-outcome rate in that cluster.
    /// `None` when the cluster has no observations, meaning the decision was
    /// made on declared metadata alone.
    #[serde(default)]
    pub expected_error: Option<f64>,
    /// Wallet address (hex) of the provider whose announced offer won. Absent
    /// when the winner came from this node's own catalog, where the serving
    /// operator is resolved at dispatch time.
    #[serde(default)]
    pub provider: Option<String>,
    /// The winning offer's endpoint, present alongside `provider`.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Human-readable selection reason.
    #[serde(default)]
    pub reason: String,
}

/// How a routed call turned out, reported through
/// [`InferenceClient::record_route_outcome`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteOutcome {
    /// The selected model answered acceptably.
    Resolved,
    /// The caller took the answer to a stronger model.
    Escalated,
    /// The call did not produce a usable answer.
    Failed,
}

impl RouteOutcome {
    /// The wire label the node expects.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolved => "resolved",
            Self::Escalated => "escalated",
            Self::Failed => "failed",
        }
    }
}

/// The intent→capabilities request for `orchestrate`.
///
/// `intent` is the natural-language goal; the remaining fields narrow model
/// selection and the budget ceiling. Build with [`OrchestrateRequest::new`].
#[derive(Debug, Clone, Default)]
pub struct OrchestrateRequest {
    /// Natural-language goal to satisfy.
    pub intent: String,
    /// Primary use-case hint. Defaults to `chat` on the node when absent.
    pub use_case: Option<String>,
    /// Per-request cost cap, smallest TNZO unit, decimal string.
    pub budget: Option<String>,
    /// Payer DID — enables the per-DID budget gate on model steps.
    pub payer_did: Option<String>,
    /// Payer wallet address (hex) — enables the plan-level wallet ceiling.
    pub payer_address: Option<String>,
    /// Max re-plan iterations, clamped to `[1, 6]` on the node.
    pub max_iterations: Option<u32>,
}

impl OrchestrateRequest {
    /// Builds an orchestration request for `intent` with no other constraints.
    pub fn new(intent: impl Into<String>) -> Self {
        Self {
            intent: intent.into(),
            ..Default::default()
        }
    }

    /// Sets the primary use-case hint.
    #[must_use]
    pub fn with_use_case(mut self, use_case: impl Into<String>) -> Self {
        self.use_case = Some(use_case.into());
        self
    }

    /// Sets the per-request budget cap (decimal string, smallest TNZO unit).
    #[must_use]
    pub fn with_budget(mut self, budget: impl Into<String>) -> Self {
        self.budget = Some(budget.into());
        self
    }

    /// Sets the payer DID.
    #[must_use]
    pub fn with_payer_did(mut self, did: impl Into<String>) -> Self {
        self.payer_did = Some(did.into());
        self
    }

    /// Sets the payer wallet address (enables the plan-level wallet ceiling).
    #[must_use]
    pub fn with_payer_address(mut self, addr: impl Into<String>) -> Self {
        self.payer_address = Some(addr.into());
        self
    }

    /// Sets the re-plan iteration bound.
    #[must_use]
    pub fn with_max_iterations(mut self, n: u32) -> Self {
        self.max_iterations = Some(n);
        self
    }

    /// Serializes into the node's snake_case RPC param object.
    fn to_json(&self) -> serde_json::Value {
        let mut obj = serde_json::json!({ "intent": self.intent });
        if let Some(ref u) = self.use_case {
            obj["use_case"] = serde_json::json!(u);
        }
        if let Some(ref b) = self.budget {
            obj["budget"] = serde_json::json!(b);
        }
        if let Some(ref d) = self.payer_did {
            obj["payer_did"] = serde_json::json!(d);
        }
        if let Some(ref a) = self.payer_address {
            obj["payer_address"] = serde_json::json!(a);
        }
        if let Some(n) = self.max_iterations {
            obj["max_iterations"] = serde_json::json!(n);
        }
        obj
    }
}

/// One executed capability step in an orchestration outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationStep {
    /// Capability kind (`model` | `skill` | `tool` | `agent` | `swarm`).
    #[serde(default)]
    pub kind: String,
    /// Free-form output text for the step.
    #[serde(default)]
    pub output: String,
    /// Structured detail (model id chosen, member replies, etc.).
    #[serde(default)]
    pub detail: serde_json::Value,
}

/// The outcome of an orchestration: the final plan, per-step results, and
/// aggregate accounting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationOutcome {
    /// The plan that ran (post any re-planning).
    #[serde(default)]
    pub plan: serde_json::Value,
    /// One result per executed step, in order.
    #[serde(default)]
    pub steps: Vec<OrchestrationStep>,
    /// Aggregate estimated cost, smallest TNZO unit, decimal string.
    #[serde(default)]
    pub estimated_cost: String,
    /// Number of re-plan iterations consumed (1 = single-shot).
    #[serde(default)]
    pub iterations: u32,
}

/// The result of `list_model_hashes`: a count plus the full set of recorded
/// canonical model hashes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelHashList {
    /// Number of recorded hashes.
    #[serde(default)]
    pub count: usize,
    /// One canonical record per model that has a recorded hash.
    #[serde(default)]
    pub model_hashes: Vec<CanonicalModelHash>,
}

/// Inference result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResult {
    /// Model output text
    #[serde(default)]
    pub output: String,
    /// Request ID
    #[serde(default)]
    pub request_id: String,
    /// Model ID that processed the request
    #[serde(default)]
    pub model_id: String,
    /// Tokens used
    #[serde(default)]
    pub tokens_used: u64,
}

/// Reads a `u128` the node wrote as a JSON number below `u64::MAX` and as a
/// decimal string above it, and writes it back the same way.
mod u128_wire {
    use serde::de::{self, Visitor};
    use serde::{Deserializer, Serializer};
    use std::fmt;

    pub fn serialize<S: Serializer>(value: &u128, serializer: S) -> Result<S::Ok, S::Error> {
        if *value <= u64::MAX as u128 {
            serializer.serialize_u64(*value as u64)
        } else {
            serializer.serialize_str(&value.to_string())
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u128, D::Error> {
        struct U128Visitor;

        impl<'de> Visitor<'de> for U128Visitor {
            type Value = u128;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a non-negative integer or decimal string fitting in u128")
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<u128, E> {
                Ok(v as u128)
            }

            fn visit_u128<E: de::Error>(self, v: u128) -> Result<u128, E> {
                Ok(v)
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<u128, E> {
                u128::try_from(v).map_err(|_| E::custom(format!("negative integer {v}")))
            }

            fn visit_str<E: de::Error>(self, s: &str) -> Result<u128, E> {
                s.parse::<u128>()
                    .map_err(|e| E::custom(format!("invalid u128 string {s:?}: {e}")))
            }

            fn visit_string<E: de::Error>(self, s: String) -> Result<u128, E> {
                self.visit_str(&s)
            }
        }

        deserializer.deserialize_any(U128Visitor)
    }
}

/// What one finished generation consumed and cost, as recorded by the node.
///
/// The dimensions past prompt and completion are written only when the call
/// actually consumed them, so a chat completion carries none of the media
/// fields and they arrive here as zero. Read one back with
/// [`InferenceClient::get_generation`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GenerationStats {
    /// The id the read was keyed on — a `chatcmpl-…` or a `request_id`.
    #[serde(default)]
    pub id: String,
    /// Model that produced it.
    #[serde(default)]
    pub model: String,
    /// Payee address of the node that served it, hex.
    #[serde(default)]
    pub provider: String,
    /// The whole prompt, including anything served from cache.
    #[serde(default)]
    pub input_tokens: u64,
    /// Tokens generated.
    #[serde(default)]
    pub output_tokens: u64,
    /// Every token-denominated dimension summed, image tokens included.
    #[serde(default)]
    pub total_tokens: u64,
    /// Bytes received from the consumer.
    #[serde(default)]
    pub bytes_in: u64,
    /// Bytes sent back to the consumer.
    #[serde(default)]
    pub bytes_out: u64,
    /// Cost in the smallest TNZO unit, as a decimal string.
    #[serde(default)]
    pub cost_wei: String,
    /// Wall time the generation took.
    #[serde(default)]
    pub latency_ms: u64,
    /// Absent when the recorded latency is zero.
    #[serde(default)]
    pub tokens_per_second: Option<f64>,
    /// Unix milliseconds at which it was recorded.
    #[serde(default)]
    pub created: i64,
    /// Prompt tokens served from a warm prefix cache.
    #[serde(default)]
    pub cached_read_tokens: u64,
    /// Prompt tokens written into the prefix cache for a later call to reuse.
    #[serde(default)]
    pub cached_write_tokens: u64,
    /// Recurrent reasoning loops a Cortex call executed.
    #[serde(default)]
    pub reasoning_loops: u64,
    /// Tokens attributed to image inputs, derived from geometry by the model's
    /// tokenization descriptor rather than counted by a tokenizer.
    #[serde(default)]
    pub image_tokens: u64,
    /// Audio consumed, whole seconds.
    #[serde(default)]
    pub audio_seconds: u64,
    /// Video consumed, whole seconds.
    #[serde(default)]
    pub video_seconds: u64,
    /// Frames a video generation produced or a video encoder consumed.
    #[serde(default)]
    pub frames: u64,
    /// Denoising work — `width × height × steps × frames` — written as a
    /// decimal string.
    #[serde(default)]
    pub pixel_steps: String,
}

/// What one call consumed, every dimension present and zero where unused.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillableUnits {
    /// Prompt tokens processed, excluding any served from cache.
    #[serde(default)]
    pub input_tokens: u32,
    /// Tokens generated.
    #[serde(default)]
    pub output_tokens: u32,
    /// Prompt tokens served from a warm prefix cache.
    #[serde(default)]
    pub cached_read_tokens: u32,
    /// Prompt tokens written into the cache for later reuse.
    #[serde(default)]
    pub cached_write_tokens: u32,
    /// Recurrent reasoning loops executed.
    #[serde(default)]
    pub reasoning_loops: u32,
    /// Tokens derived from image geometry.
    #[serde(default)]
    pub image_tokens: u32,
    /// Audio consumed, milliseconds.
    #[serde(default)]
    pub audio_ms: u64,
    /// Video consumed, milliseconds.
    #[serde(default)]
    pub video_ms: u64,
    /// Denoising work: `width × height × steps × frames`.
    #[serde(default, with = "u128_wire")]
    pub pixel_steps: u128,
    /// Frames produced or consumed.
    #[serde(default)]
    pub frames: u32,
}

/// One recorded generation, as it sits in the node's ring of recent records.
///
/// This is the raw record rather than the reshaped [`GenerationStats`]:
/// `provider_id` is the raw 32-byte address, durations stay in milliseconds,
/// and every dimension is present rather than conditional.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageRecord {
    /// Lookup key — the client-visible generation id when the producer minted
    /// one, a timestamp-plus-UUID otherwise.
    #[serde(default)]
    pub record_id: String,
    /// Model that produced it.
    #[serde(default)]
    pub model_id: String,
    /// The serving provider's address, as 32 bytes.
    #[serde(default)]
    pub provider_id: Vec<u8>,
    /// Billable work the call consumed, across every modality.
    #[serde(default)]
    pub units: BillableUnits,
    /// Bytes received from the consumer.
    #[serde(default)]
    pub bytes_in: u64,
    /// Bytes sent back to the consumer.
    #[serde(default)]
    pub bytes_out: u64,
    /// Cost in the smallest TNZO unit.
    #[serde(default)]
    pub cost: u64,
    /// Wall time the generation took.
    #[serde(default)]
    pub latency_ms: u64,
    /// Unix milliseconds.
    #[serde(default)]
    pub timestamp: i64,
}

/// Lifetime totals of every billable dimension, on the aggregate reads.
///
/// The per-call counters on [`BillableUnits`] are sized for one request; summed
/// over a provider's lifetime they would wrap, so these are widened.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillableTotals {
    /// Prompt tokens read.
    #[serde(default)]
    pub input_tokens: u64,
    /// Completion tokens generated.
    #[serde(default)]
    pub output_tokens: u64,
    /// Prompt tokens served from a warm prefix cache.
    #[serde(default)]
    pub cached_read_tokens: u64,
    /// Prompt tokens written into a prefix cache.
    #[serde(default)]
    pub cached_write_tokens: u64,
    /// Reasoning loops executed.
    #[serde(default)]
    pub reasoning_loops: u64,
    /// Tokens derived from image geometry.
    #[serde(default)]
    pub image_tokens: u64,
    /// Audio processed, milliseconds.
    #[serde(default)]
    pub audio_ms: u64,
    /// Video processed, milliseconds.
    #[serde(default)]
    pub video_ms: u64,
    /// Accumulated denoising work.
    #[serde(default)]
    pub pixel_steps: u128,
    /// Frames produced or consumed.
    #[serde(default)]
    pub frames: u64,
}

/// Usage rolled up for one model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelUsageStats {
    /// Model the rollup covers.
    #[serde(default)]
    pub model_id: String,
    /// Requests counted.
    #[serde(default)]
    pub inference_count: u64,
    /// Lifetime totals of every billable dimension.
    #[serde(default)]
    pub total_units: BillableTotals,
    /// Cost in the smallest TNZO unit.
    #[serde(default)]
    pub total_cost: u64,
    /// Summed latency, for deriving an average.
    #[serde(default)]
    pub total_latency_ms: u64,
    /// Bytes received from consumers.
    #[serde(default)]
    pub total_bytes_in: u64,
    /// Bytes sent back to consumers.
    #[serde(default)]
    pub total_bytes_out: u64,
    /// Unix milliseconds of the first counted request.
    #[serde(default)]
    pub first_inference: Option<i64>,
    /// Unix milliseconds of the most recent counted request.
    #[serde(default)]
    pub last_inference: Option<i64>,
}

/// Usage rolled up for one provider — the same shape, counted as earnings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderUsageStats {
    /// The provider's address, as 32 bytes.
    #[serde(default)]
    pub provider_id: Vec<u8>,
    /// Requests served.
    #[serde(default)]
    pub inference_count: u64,
    /// Lifetime totals of every billable dimension served.
    #[serde(default)]
    pub total_units: BillableTotals,
    /// Revenue earned in the smallest TNZO unit.
    #[serde(default)]
    pub total_revenue: u64,
    /// Summed latency.
    #[serde(default)]
    pub total_latency_ms: u64,
    /// Bytes received from consumers.
    #[serde(default)]
    pub total_bytes_in: u64,
    /// Bytes sent back to consumers.
    #[serde(default)]
    pub total_bytes_out: u64,
    /// Unix milliseconds of the first request served.
    #[serde(default)]
    pub first_inference: Option<i64>,
    /// Unix milliseconds of the most recent request served.
    #[serde(default)]
    pub last_inference: Option<i64>,
}

/// Usage rolled up across everything this node has served or routed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalUsageStats {
    /// Requests counted across all models.
    #[serde(default)]
    pub total_inference_count: u64,
    /// Lifetime totals of every billable dimension.
    #[serde(default)]
    pub total_units: BillableTotals,
    /// Cost in the smallest TNZO unit.
    #[serde(default)]
    pub total_cost: u64,
    /// Summed latency.
    #[serde(default)]
    pub total_latency_ms: u64,
    /// Bytes received from consumers.
    #[serde(default)]
    pub total_bytes_in: u64,
    /// Bytes sent back to consumers.
    #[serde(default)]
    pub total_bytes_out: u64,
    /// Distinct models that have been used.
    #[serde(default)]
    pub unique_models: u64,
    /// Distinct providers that have served requests.
    #[serde(default)]
    pub unique_providers: u64,
    /// Unix milliseconds of the first counted request.
    #[serde(default)]
    pub first_inference: Option<i64>,
    /// Unix milliseconds of the most recent counted request.
    #[serde(default)]
    pub last_inference: Option<i64>,
}

/// What [`InferenceClient::list_inference_usage`] returns. Which field is
/// populated follows the filters given: both filters returns the matching
/// `records`, one returns that model's or provider's rollup, neither returns
/// all three tiers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InferenceUsage {
    /// Matching recent records, when both filters were given.
    #[serde(default)]
    pub records: Option<Vec<UsageRecord>>,
    /// One model's rollup, when only `model_id` was given.
    #[serde(default)]
    pub model_stats: Option<ModelUsageStats>,
    /// One provider's rollup, when only `provider` was given.
    #[serde(default)]
    pub provider_stats: Option<ProviderUsageStats>,
    /// Network-wide rollup, when neither filter was given.
    #[serde(default)]
    pub global: Option<GlobalUsageStats>,
    /// Per-model breakdown, alongside `global`.
    #[serde(default)]
    pub models: Option<Vec<ModelUsageStats>>,
    /// Per-provider breakdown, alongside `global`.
    #[serde(default)]
    pub providers: Option<Vec<ProviderUsageStats>>,
}
