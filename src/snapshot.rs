//! State-sync snapshot client for Tenzro Network.
//!
//! Wraps the three snapshot RPCs a syncing node calls on a serving one.
//! All three are reads: the inbound half of state-sync (offer a manifest,
//! apply its chunks) is driven in-process by the node's own bootstrap path
//! and is deliberately not reachable over JSON-RPC, so there is nothing here
//! to wrap. See `crates/tenzro-node/src/rpc.rs`.
//!
//! - `tenzro_listSnapshots` — enumerate local snapshots (summary only,
//!   per-chunk hashes elided).
//! - `tenzro_getSnapshotManifest` — fetch the full manifest for a
//!   snapshot at `height`, including per-chunk SHA-256 hashes used by
//!   clients to verify chunks before applying.
//! - `tenzro_getSnapshotChunk` — fetch one chunk by `(height, chunk_index)`,
//!   base64-encoded on the wire.
//!
//! # Example
//!
//! ```no_run
//! # use tenzro_sdk::TenzroClient;
//! # #[tokio::main]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
//! let snap = client.snapshot();
//!
//! let summaries = snap.list_snapshots().await?;
//! for s in &summaries.snapshots {
//!     println!("snapshot h={} chunks={}", s.height, s.num_chunks);
//! }
//! # Ok(())
//! # }
//! ```

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// State-sync snapshot client.
#[derive(Clone)]
pub struct SnapshotClient {
    rpc: Arc<RpcClient>,
}

impl SnapshotClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Enumerate local snapshots. Per-chunk hashes are elided for
    /// compactness — use `get_snapshot_manifest(height)` to retrieve
    /// the full manifest.
    pub async fn list_snapshots(&self) -> SdkResult<SnapshotList> {
        self.rpc
            .call("tenzro_listSnapshots", serde_json::json!([]))
            .await
    }

    /// Fetch the full manifest for the snapshot at `height`, including
    /// per-chunk SHA-256 hashes. Returns the node's `-32004 no snapshot
    /// at height` error if no snapshot is taken at that height.
    pub async fn get_snapshot_manifest(&self, height: u64) -> SdkResult<SnapshotManifest> {
        self.rpc
            .call(
                "tenzro_getSnapshotManifest",
                serde_json::json!([{ "height": height }]),
            )
            .await
    }

    /// Fetch one chunk by `(height, chunk_index)`. The returned
    /// `data_b64` is the base64-encoded chunk bytes; verify against
    /// `manifest.chunk_hashes_hex[chunk_index]` before applying.
    pub async fn get_snapshot_chunk(
        &self,
        height: u64,
        chunk_index: u32,
    ) -> SdkResult<SnapshotChunk> {
        self.rpc
            .call(
                "tenzro_getSnapshotChunk",
                serde_json::json!([{
                    "height": height,
                    "chunk_index": chunk_index,
                }]),
            )
            .await
    }

}

/// Compact summary returned by `tenzro_listSnapshots`. Per-chunk hashes
/// are elided here — fetch the full manifest with
/// `get_snapshot_manifest(height)` to verify chunks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotSummary {
    #[serde(default)]
    pub height: u64,
    #[serde(default)]
    pub state_root_hex: String,
    #[serde(default)]
    pub num_chunks: u32,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub format: u32,
}

/// Result of `tenzro_listSnapshots`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotList {
    #[serde(default)]
    pub snapshots: Vec<SnapshotSummary>,
}

/// Full snapshot manifest with per-chunk SHA-256 hashes. Returned by
/// `tenzro_getSnapshotManifest`. The receiver verifies each fetched chunk
/// against `chunk_hashes_hex` before handing it to its own snapshot store.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotManifest {
    /// Block height at which this snapshot was taken.
    #[serde(default)]
    pub height: u64,
    /// State root committed at `height`. The caller MUST verify this
    /// against a trusted QC at the same height before applying this
    /// snapshot — the manifest attests only to its own chunks, so nothing
    /// inside it binds the snapshot to the chain.
    #[serde(default)]
    pub state_root_hex: String,
    /// Number of chunks. Chunk indices are `0..num_chunks`.
    #[serde(default)]
    pub num_chunks: u32,
    /// Per-chunk SHA-256 hash (hex), indexed by chunk number. Used by
    /// the receiver to verify chunks before disk write.
    #[serde(default)]
    pub chunk_hashes_hex: Vec<String>,
    /// Wall-clock time the snapshot was produced (ISO 8601, UTC).
    #[serde(default)]
    pub created_at: String,
    /// Manifest format version. Bumps on incompatible chunk-encoding
    /// changes.
    #[serde(default)]
    pub format: u32,
}

/// Result of `tenzro_getSnapshotChunk`. `data_b64` is the base64-encoded
/// chunk bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotChunk {
    #[serde(default)]
    pub height: u64,
    #[serde(default)]
    pub chunk_index: u32,
    #[serde(default)]
    pub data_b64: String,
}

