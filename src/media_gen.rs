//! Tenzro Media Gen client — decentralized generative image and video
//!
//! Two clients, split the same way the training surface is split.
//!
//! [`MediaGenInspectionClient`] is read-only: the curated diffusers
//! catalog, a price quote, the job queue, one job, the worker registry,
//! and a finished job's signed receipt. Safe to hand to a dashboard or a
//! monitoring agent — none of it queues paid work or seals a commitment.
//!
//! [`MediaGenClient`] is the write surface: post a job, enroll a worker,
//! claim, report progress, publish bytes, hand a latent over, submit a
//! receipt.
//!
//! Pipelines whose denoising schedule splits across a high-noise and a
//! low-noise expert are served by two workers holding one half each. The
//! job carries a required role per half; each worker claims its own role,
//! and the high-noise worker publishes the intermediate latent through
//! [`MediaGenClient::record_handoff`] so its partner can pull it with
//! [`MediaGenInspectionClient::fetch_latent`] and finish the schedule.
//!
//! Three payload kinds come back through the read surface, all
//! content-addressed and verified on read: the rendered output via
//! [`MediaGenInspectionClient::fetch_output`], the intermediate latent via
//! [`MediaGenInspectionClient::fetch_latent`], and the requester's
//! conditioning image — whose hash is bound into the job id — via
//! [`MediaGenInspectionClient::fetch_input`].
//!
//! # Example
//!
//! ```no_run
//! # use tenzro_sdk::TenzroClient;
//! # #[tokio::main]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
//! let catalog = client.media_gen_inspection().list_catalog().await?;
//! println!("{} models", catalog.count);
//!
//! let quote = client
//!     .media_gen_inspection()
//!     .quote("text2image", serde_json::json!({
//!         "prompt": "a lighthouse in fog",
//!         "width": 1328,
//!         "height": 1328,
//!         "steps": 50
//!     }))
//!     .await?;
//! println!("{} pixel-steps costs {} attoTNZO", quote.pixel_steps, quote.quote);
//! # Ok(())
//! # }
//! ```

use crate::error::{SdkError, SdkResult};
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Result of `tenzro_mediaGen_listCatalog`. Entries are passed through as
/// `serde_json::Value` so a catalog refresh doesn't break compiled callers;
/// consumers wanting typed access deserialize `tenzro_model::MediaGenModelEntry`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaGenCatalog {
    #[serde(default)]
    pub models: Vec<serde_json::Value>,
    #[serde(default)]
    pub count: usize,
}

/// Result of `tenzro_mediaGen_quote`. The work unit is the pixel-step —
/// `width × height × steps × frames`. Every TNZO amount crosses the wire as
/// a decimal string because a u128 does not survive a JSON number.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaGenQuote {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub pixel_steps: u64,
    /// attoTNZO per pixel-step, decimal string.
    #[serde(default)]
    pub per_pixel_step: String,
    /// Flat per-job fee in attoTNZO, decimal string.
    #[serde(default)]
    pub base_fee: String,
    /// `base_fee + pixel_steps × per_pixel_step`, decimal string.
    #[serde(default)]
    pub quote: String,
}

/// Result of `tenzro_mediaGen_listJobs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaGenJobList {
    #[serde(default)]
    pub jobs: Vec<serde_json::Value>,
    #[serde(default)]
    pub count: usize,
}

/// Result of `tenzro_mediaGen_listWorkers`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaGenWorkerList {
    #[serde(default)]
    pub workers: Vec<serde_json::Value>,
    #[serde(default)]
    pub count: usize,
}

/// Result of `tenzro_mediaGen_publishOutput`. The two hashes cover the same
/// bytes in different hash spaces: `output_hash` is the canonical SHA-256 a
/// receipt or handoff commits to, `locator` is the BLAKE3 the content-addressed
/// store indexes by.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaGenPublished {
    /// SHA-256 hex.
    #[serde(default)]
    pub output_hash: String,
    /// BLAKE3 hex, absent when the store has no blob backend bound.
    #[serde(default)]
    pub locator: Option<String>,
    #[serde(default)]
    pub bytes: u64,
}

/// Bytes pulled back out of the content-addressed store, already checked
/// against the hash and length the receipt or handoff committed to.
#[derive(Debug, Clone)]
pub struct MediaGenPayload {
    pub job_id: String,
    /// Present on a rendered output, absent on an intermediate latent.
    pub output_hash: Option<String>,
    /// Present on a rendered output, absent on an intermediate latent.
    pub output_mime: Option<String>,
    pub bytes: Vec<u8>,
}

fn decode_payload(value: serde_json::Value) -> SdkResult<MediaGenPayload> {
    use base64::Engine as _;
    let data = value
        .get("data")
        .and_then(|v| v.as_str())
        .ok_or_else(|| SdkError::RpcError("response carried no 'data' field".to_string()))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| SdkError::RpcError(format!("media-gen payload decode: {e}")))?;
    Ok(MediaGenPayload {
        job_id: value
            .get("job_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        output_hash: value
            .get("output_hash")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        output_mime: value
            .get("output_mime")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        bytes,
    })
}

/// Read-only Tenzro Media Gen client.
#[derive(Clone)]
pub struct MediaGenInspectionClient {
    rpc: Arc<RpcClient>,
}

impl MediaGenInspectionClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// The curated generative-media catalog: ungated, diffusers-loadable
    /// models, each carrying its default resolution, step count, frame count,
    /// VRAM floor, license tier, and — where the schedule splits — the
    /// expert pair and the timestep boundary between them.
    pub async fn list_catalog(&self) -> SdkResult<MediaGenCatalog> {
        self.rpc
            .call("tenzro_mediaGen_listCatalog", serde_json::json!({}))
            .await
    }

    /// Price a job before posting it. `kind` is one of `text2image`,
    /// `image2image`, `text2video`, `image2video`; `params` is the
    /// `MediaGenParams` object. Nothing is queued.
    pub async fn quote(&self, kind: &str, params: serde_json::Value) -> SdkResult<MediaGenQuote> {
        self.rpc
            .call(
                "tenzro_mediaGen_quote",
                serde_json::json!({ "kind": kind, "params": params }),
            )
            .await
    }

    /// Every job this node holds, optionally filtered by status —
    /// `pending`, `claimed`, `running`, `completed`, `failed`, `cancelled`.
    /// Includes jobs mirrored from the gossip topic, not only jobs this
    /// node's own workers act on.
    pub async fn list_jobs(&self, status: Option<&str>) -> SdkResult<MediaGenJobList> {
        let params = match status {
            Some(s) => serde_json::json!({ "status": s }),
            None => serde_json::json!({}),
        };
        self.rpc.call("tenzro_mediaGen_listJobs", params).await
    }

    /// One job by id. `None` when the node has never seen it.
    pub async fn get_job(&self, job_id: &str) -> SdkResult<Option<serde_json::Value>> {
        self.rpc
            .call(
                "tenzro_mediaGen_getJob",
                serde_json::json!({ "job_id": job_id }),
            )
            .await
    }

    /// Workers enrolled with this node, with the models and expert halves
    /// each one holds.
    pub async fn list_workers(&self) -> SdkResult<MediaGenWorkerList> {
        self.rpc
            .call("tenzro_mediaGen_listWorkers", serde_json::json!({}))
            .await
    }

    /// The signed receipt for a finished job. `None` while the job is still
    /// in flight.
    pub async fn get_receipt(&self, job_id: &str) -> SdkResult<Option<serde_json::Value>> {
        self.rpc
            .call(
                "tenzro_mediaGen_getReceipt",
                serde_json::json!({ "job_id": job_id }),
            )
            .await
    }

    /// Pull a finished job's rendered bytes. The node checks them against
    /// the hash and length the receipt committed to before returning.
    pub async fn fetch_output(&self, job_id: &str) -> SdkResult<MediaGenPayload> {
        let value: serde_json::Value = self
            .rpc
            .call(
                "tenzro_mediaGen_fetchOutput",
                serde_json::json!({ "job_id": job_id }),
            )
            .await?;
        decode_payload(value)
    }

    /// Pull the intermediate latent of a split job, checked against the hash
    /// and length the handoff committed to. This is how the low-noise expert
    /// picks up where the high-noise expert stopped.
    pub async fn fetch_latent(&self, job_id: &str) -> SdkResult<MediaGenPayload> {
        let value: serde_json::Value = self
            .rpc
            .call(
                "tenzro_mediaGen_fetchLatent",
                serde_json::json!({ "job_id": job_id }),
            )
            .await?;
        decode_payload(value)
    }

    /// Pull the conditioning image an editing or image-conditioned job names,
    /// checked against the hash its spec committed to. A worker elsewhere on
    /// the network cannot read the requester's disk, so this is how it obtains
    /// the frame it conditions on.
    pub async fn fetch_input(&self, job_id: &str) -> SdkResult<MediaGenPayload> {
        let value: serde_json::Value = self
            .rpc
            .call(
                "tenzro_mediaGen_fetchInput",
                serde_json::json!({ "job_id": job_id }),
            )
            .await?;
        decode_payload(value)
    }
}

/// Write-side Tenzro Media Gen client.
#[derive(Clone)]
pub struct MediaGenClient {
    rpc: Arc<RpcClient>,
}

impl MediaGenClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Queue a job. Whether the job splits across two experts is read from
    /// the catalog by the node, never from the spec, so every node mirroring
    /// the announcement derives the same required roles.
    pub async fn post_job(&self, task_spec: serde_json::Value) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_postJob",
                serde_json::json!({ "task_spec": task_spec }),
            )
            .await
    }

    /// Cancel a pending job. Only the DID that posted it may cancel it.
    pub async fn cancel_job(
        &self,
        job_id: &str,
        requester_did: &str,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_cancelJob",
                serde_json::json!({ "job_id": job_id, "requester_did": requester_did }),
            )
            .await
    }

    /// Enroll a worker with this node. `capability` is the
    /// `MediaGenWorkerCapability` object — the models it serves, the expert
    /// halves it holds, its resolution and frame ceilings, and its GPU VRAM.
    pub async fn enroll_worker(
        &self,
        capability: serde_json::Value,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_enrollWorker",
                serde_json::json!({ "capability": capability }),
            )
            .await
    }

    /// Claim a job. Pass `role` — `high_noise` or `low_noise` — on a split
    /// job to claim one half; a worker holding the whole model claims each
    /// half separately.
    pub async fn claim_job(
        &self,
        job_id: &str,
        worker_did: &str,
        role: Option<&str>,
    ) -> SdkResult<serde_json::Value> {
        let mut params = serde_json::Map::new();
        params.insert(
            "job_id".into(),
            serde_json::Value::String(job_id.to_string()),
        );
        params.insert(
            "worker_did".into(),
            serde_json::Value::String(worker_did.to_string()),
        );
        if let Some(r) = role {
            params.insert("role".into(), serde_json::Value::String(r.to_string()));
        }
        self.rpc
            .call(
                "tenzro_mediaGen_claimJob",
                serde_json::Value::Object(params),
            )
            .await
    }

    /// Report that the pipeline started. Local to the node — no gossip
    /// envelope carries this transition.
    pub async fn mark_running(
        &self,
        job_id: &str,
        worker_did: &str,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_markRunning",
                serde_json::json!({ "job_id": job_id, "worker_did": worker_did }),
            )
            .await
    }

    /// Report that the pipeline failed, releasing the job. Local to the node.
    pub async fn fail_job(
        &self,
        job_id: &str,
        worker_did: &str,
        error: &str,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_failJob",
                serde_json::json!({
                    "job_id": job_id,
                    "worker_did": worker_did,
                    "error": error
                }),
            )
            .await
    }

    /// Put rendered bytes — or an intermediate latent — into the
    /// content-addressed store. A worker calls this before building its
    /// commitment, because the commitment names the returned SHA-256.
    pub async fn publish_output(&self, bytes: &[u8]) -> SdkResult<MediaGenPublished> {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        self.rpc
            .call(
                "tenzro_mediaGen_publishOutput",
                serde_json::json!({ "bytes": b64 }),
            )
            .await
    }

    /// Announce the intermediate latent the high-noise expert hands to the
    /// low-noise expert. `handoff` is the signed `MediaGenHandoff`.
    pub async fn record_handoff(&self, handoff: serde_json::Value) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_recordHandoff",
                serde_json::json!({ "handoff": handoff }),
            )
            .await
    }

    /// Seal a finished job. `receipt` is the signed `MediaGenReceipt`, whose
    /// commitment names the SHA-256 of the published bytes.
    pub async fn submit_receipt(&self, receipt: serde_json::Value) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_mediaGen_submitReceipt",
                serde_json::json!({ "receipt": receipt }),
            )
            .await
    }
}
