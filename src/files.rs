//! Tenant object storage for Tenzro Network.
//!
//! Files are erasure-coded across independent providers and paid for by a
//! streaming storage deal. The shape mirrors OpenAI's files API, so code that
//! already calls `client.files.create(...)` against a vendor endpoint reads the
//! same here.
//!
//! # Two things worth knowing before you store anything
//!
//! **The API key's subject owns the file.** Not the node, not the caller's
//! wallet — the DID recorded as the key's `subject` at issuance. Two keys with
//! different subjects are two different tenants: a file uploaded with one is
//! invisible to the other, and there is no cross-tenant read. Use a key issued
//! with the `storage` scope; anything else is refused before the upload starts.
//!
//! **Deletion is not erasure.** Objects are content-addressed and erasure-coded
//! across providers this node does not control, so [`delete`](FilesClient::delete)
//! unlinks your reference and stops the deal paying for the shards — it cannot
//! reach into every provider holding one and wipe it. Shards expire when the
//! deal stops funding them. Do not treat deletion as redaction, and do not
//! store material where that distinction matters.

use crate::error::{SdkError, SdkResult};
use crate::rpc::RpcClient;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

/// What a file is for, mirroring OpenAI's `purpose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilePurpose {
    /// Retrieval / RAG corpora.
    Assistants,
    /// Batch job input.
    Batch,
    /// Fine-tuning data.
    FineTune,
    /// Vision inputs.
    Vision,
    /// Anything else. The default — saying nothing about what a file is for is
    /// not the same as saying it is training data.
    #[default]
    UserData,
}

/// A stored file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileObject {
    /// Opaque id, `file-<uuid>`.
    pub id: String,
    /// Always `"file"`.
    pub object: String,
    /// Size in bytes.
    pub bytes: u64,
    /// Unix seconds.
    pub created_at: u64,
    /// Original filename.
    pub filename: String,
    /// What it is for.
    pub purpose: FilePurpose,
    /// The owning tenant's DID.
    pub owner: String,
    /// The storage deal funding its shards.
    ///
    /// `None` means the bytes are stored but nothing is paying to keep them —
    /// the operator is carrying it, and it should not be relied on to persist.
    pub deal_id: Option<String>,
}

/// A page of a tenant's files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileList {
    /// Always `"list"`.
    pub object: String,
    /// The files, newest first.
    pub data: Vec<FileObject>,
    /// Everything this tenant is storing on the node, not only this page.
    pub total_bytes: u64,
}

/// The outcome of a delete.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDeletion {
    /// The id that was unlinked.
    pub id: String,
    /// Always `"file"`.
    pub object: String,
    /// Whether the reference was removed.
    pub deleted: bool,
    /// What deletion actually did. Returned on every call, because "deleted:
    /// true" alone invites exactly the wrong conclusion.
    pub note: String,
}

/// What a tenant is storing, and what it bills against.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageUsage {
    /// The tenant this is for.
    pub owner: String,
    /// How many files.
    pub file_count: usize,
    /// Total bytes.
    pub total_bytes: u64,
    /// Files with a deal funding their shards.
    pub files_with_open_deal: usize,
    /// Files stored but unbilled. Non-zero means some of your data is not
    /// funded and may not survive.
    pub files_without_open_deal: usize,
    /// The derived address deals settle against.
    pub renter_address: String,
}

/// Object-storage client.
pub struct FilesClient {
    rpc: Arc<RpcClient>,
}

impl FilesClient {
    /// Creates a new files client.
    pub fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Stores `data` as a file owned by the API key's subject.
    ///
    /// The bytes are erasure-coded (4 data + 2 parity shards, surviving two
    /// simultaneous provider losses) and a storage deal is opened to pay for
    /// them. Check [`FileObject::deal_id`] on the result: a `None` there means
    /// the upload succeeded but nothing is funding it.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig, files::FilePurpose};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let bytes = std::fs::read("corpus.jsonl")?;
    /// let file = client
    ///     .files()
    ///     .upload("corpus.jsonl", &bytes, FilePurpose::Assistants)
    ///     .await?;
    /// println!("stored {} ({} bytes)", file.id, file.bytes);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn upload(
        &self,
        filename: &str,
        data: &[u8],
        purpose: FilePurpose,
    ) -> SdkResult<FileObject> {
        let params = json!([{
            "filename": filename,
            "data": base64::engine::general_purpose::STANDARD.encode(data),
            "purpose": purpose,
        }]);
        let result = self.rpc.call("tenzro_uploadFile", params).await?;
        parse(result, "file record")
    }

    /// Lists the caller's own files, newest first.
    ///
    /// Never returns another tenant's files — the listing is scoped to the
    /// subject on the presented key, server-side.
    pub async fn list(
        &self,
        purpose: Option<FilePurpose>,
        limit: Option<usize>,
    ) -> SdkResult<FileList> {
        let mut body = serde_json::Map::new();
        if let Some(p) = purpose {
            body.insert("purpose".into(), json!(p));
        }
        if let Some(l) = limit {
            body.insert("limit".into(), json!(l));
        }
        let result = self
            .rpc
            .call("tenzro_listFiles", json!([Value::Object(body)]))
            .await?;
        parse(result, "file list")
    }

    /// Fetches one file's record.
    ///
    /// A file owned by another tenant reports the same "no such file" as one
    /// that never existed, so ownership cannot be probed by guessing ids.
    pub async fn get(&self, file_id: &str) -> SdkResult<FileObject> {
        let result = self
            .rpc
            .call("tenzro_getFile", json!([{ "file_id": file_id }]))
            .await?;
        parse(result, "file record")
    }

    /// Retrieves a file's contents, rebuilt from its shards.
    pub async fn download(&self, file_id: &str) -> SdkResult<Vec<u8>> {
        let result: Value = self
            .rpc
            .call("tenzro_downloadFile", json!([{ "file_id": file_id }]))
            .await?;
        let b64 = result
            .get("data")
            .and_then(|d| d.as_str())
            .ok_or_else(|| SdkError::RpcError("Response carried no 'data'".to_string()))?;
        base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| SdkError::RpcError(format!("Failed to decode file contents: {e}")))
    }

    /// Unlinks a file and stops its storage deal.
    ///
    /// This is **not** erasure — read [`FileDeletion::note`] on the result, and
    /// the module documentation, before relying on it for anything.
    pub async fn delete(&self, file_id: &str) -> SdkResult<FileDeletion> {
        let result = self
            .rpc
            .call("tenzro_deleteFile", json!([{ "file_id": file_id }]))
            .await?;
        parse(result, "deletion result")
    }

    /// What the caller is storing on this node, and what it bills against.
    pub async fn usage(&self) -> SdkResult<StorageUsage> {
        let result = self.rpc.call("tenzro_fileStorageUsage", json!([])).await?;
        parse(result, "storage usage")
    }
}

fn parse<T: serde::de::DeserializeOwned>(v: Value, what: &str) -> SdkResult<T> {
    serde_json::from_value(v)
        .map_err(|e| SdkError::RpcError(format!("Failed to parse {what}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purposes_use_the_wire_form_the_node_expects() {
        // The node parses these as snake_case; a mismatch here is refused at
        // upload time with an unhelpful "unknown purpose".
        assert_eq!(json!(FilePurpose::FineTune), json!("fine_tune"));
        assert_eq!(json!(FilePurpose::UserData), json!("user_data"));
        assert_eq!(json!(FilePurpose::Assistants), json!("assistants"));
    }

    #[test]
    fn the_default_purpose_is_the_neutral_one() {
        assert_eq!(FilePurpose::default(), FilePurpose::UserData);
    }

    #[test]
    fn a_file_record_round_trips_through_the_wire_shape() {
        let wire = json!({
            "id": "file-abc",
            "object": "file",
            "bytes": 1024,
            "created_at": 1_700_000_000u64,
            "filename": "notes.txt",
            "purpose": "user_data",
            "owner": "did:tenzro:human:alice",
            "deal_id": null,
        });
        let f: FileObject = serde_json::from_value(wire).expect("parses");
        assert_eq!(f.id, "file-abc");
        assert_eq!(f.purpose, FilePurpose::UserData);
        assert!(f.deal_id.is_none(), "an unfunded file must parse, not fail");
    }

    #[test]
    fn usage_reports_unfunded_files_separately() {
        let wire = json!({
            "owner": "did:tenzro:human:alice",
            "file_count": 3,
            "total_bytes": 300,
            "files_with_open_deal": 1,
            "files_without_open_deal": 2,
            "renter_address": "abc",
        });
        let u: StorageUsage = serde_json::from_value(wire).expect("parses");
        assert_eq!(u.files_without_open_deal, 2);
        assert_eq!(
            u.files_with_open_deal + u.files_without_open_deal,
            u.file_count
        );
    }
}
