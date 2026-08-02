//! Multi-modal AI client — the ONNX-backed runtimes on a Tenzro node.
//!
//! Covers forecast (timeseries), vision encoders, text embeddings,
//! click-driven segmentation, text-promptable segmentation, detection, audio
//! (ASR), and video.
//!
//! Every modality has the same surface shape: `list_*_catalog()` to browse
//! curated models, `list_*_models()` to inspect what is currently loaded,
//! `load_*_model()` to bring one online, `unload_*_model()` to drop it, and one
//! inference verb.
//!
//! Most loaders need the ONNX already on the node's filesystem — the paths are
//! node-local, not client-local. Two fetch from HuggingFace Hub themselves:
//! [`MultimodalClient::load_text_embedding_model`] when called with a catalog
//! id and no path, and [`MultimodalClient::load_text_segmentation_model`]
//! always.
//!
//! `catalog_id` inherits the structural parameters from the curated catalog
//! entry and enforces its license tier: the node refuses with JSON-RPC
//! `-32010` when the operator has not accepted that entry's terms. Acceptance
//! is a node-operator startup flag, never a client parameter.
//!
//! The runtimes are feature-gated. A node built without the `onnx` feature
//! answers every load and inference call with JSON-RPC `-32011`.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

// ─── Generic shapes ──────────────────────────────────────────────────────

/// Model ids a runtime currently holds in memory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedModelsList {
    /// Loaded model ids
    #[serde(default)]
    pub models: Vec<String>,
}

/// Result of a `load_*_model` call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadModelResult {
    /// Id the model was registered under
    pub model_id: String,
    /// Whether the runtime holds it now
    #[serde(default)]
    pub loaded: bool,
}

/// Result of an `unload_*_model` call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnloadModelResult {
    /// Id that was asked for
    pub model_id: String,
    /// `false` when the runtime was not holding it
    #[serde(default)]
    pub removed: bool,
}

// ─── Forecast (timeseries) ───────────────────────────────────────────────

/// Curated forecast catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForecastCatalogEntry {
    /// Catalog id, passed as `catalog_id` to the loader
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Input context window the graph expects
    #[serde(default)]
    pub context_length: u32,
    /// Longest horizon the graph predicts
    #[serde(default)]
    pub max_horizon: u32,
    /// `Permissive` / `Attribution` / `CommercialCustom` / `NonCommercial`
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Parameters for [`MultimodalClient::load_forecast_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadForecastModelParams {
    /// Id to register under
    pub model_id: String,
    /// Node-local filesystem path to the ONNX file
    pub path: String,
    /// Inherit `context_length` / `max_horizon` / `output_name` / `batch_size`
    /// from the catalog, and enforce the entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u32>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_horizon: Option<u32>,
    /// ONNX output tensor to read. Required for multi-output graphs such as
    /// the TimesFM 2.5 transformers export, where output[0] is
    /// `last_hidden_state` and the forecast is `full_predictions`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_name: Option<String>,
    /// Fixed leading batch dim (default 1). The TimesFM 2.5 transformers ONNX
    /// needs 2, because its decoder averages flip-invariance across the batch
    /// axis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_size: Option<u32>,
}

/// Parameters for [`MultimodalClient::forecast`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForecastParams {
    /// Loaded model id
    pub model_id: String,
    /// Observed series, oldest first
    pub history: Vec<f64>,
    /// Steps to predict
    pub horizon: u32,
    /// Quantile levels to return alongside the point forecast
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantiles: Option<Vec<f64>>,
    /// Sampling interval of `history`, used for billing and for labelling the
    /// returned steps
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_seconds: Option<u64>,
}

// ─── Vision encoders (CLIP / SigLIP2 / DINOv3) ───────────────────────────

/// Curated vision-encoder catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Square input resolution
    #[serde(default)]
    pub input_size: u32,
    /// Output vector width
    #[serde(default)]
    pub embedding_dim: u32,
    /// `clip` / `imagenet` / `siglip`
    #[serde(default)]
    pub normalization: String,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Parameters for [`MultimodalClient::load_vision_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadVisionModelParams {
    /// Id to register under
    pub model_id: String,
    /// Node-local path to the ONNX file
    pub path: String,
    /// Inherit `input_size` / `embedding_dim` / `normalization` from the
    /// catalog, and enforce the entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_size: Option<u32>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedding_dim: Option<u32>,
    /// `clip` / `imagenet` / `siglip`. Defaults to `clip`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalization: Option<String>,
}

/// Parameters for [`MultimodalClient::image_embed`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageEmbedParams {
    /// Loaded model id
    pub model_id: String,
    /// Base64-encoded PNG / JPEG / WebP bytes
    pub image_base64: String,
    /// L2-normalize the returned vector
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize: Option<bool>,
}

/// An embedding vector plus its width.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbedResult {
    /// The vector
    #[serde(default)]
    pub embedding: Vec<f32>,
    /// Vector width
    #[serde(default)]
    pub dim: u32,
}

/// Cosine similarity between an image embedding and a text embedding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageTextSimilarityResult {
    /// Cosine similarity in `[-1, 1]`
    #[serde(default)]
    pub similarity: f32,
    /// Width of the vectors compared
    #[serde(default)]
    pub dim: u32,
}

// ─── Text embeddings ─────────────────────────────────────────────────────

/// Curated text-embedding catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEmbeddingCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Full output width, before any Matryoshka truncation
    #[serde(default)]
    pub embedding_dim: u32,
    /// Whether the model was trained for prefix truncation
    #[serde(default)]
    pub supports_matryoshka: bool,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Pooling strategy over the encoder's last hidden state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextEmbeddingFamily {
    /// Last-token pooling with Qwen3-Embedding's instruction prefix
    Qwen3,
    /// Read the `[CLS]` position
    Cls,
    /// Attention-masked mean over all positions
    Mean,
    /// Read a graph that already exposes a pooled `sentence_embedding` output
    SentenceEmbedding,
}

/// Parameters for [`MultimodalClient::load_text_embedding_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadTextEmbeddingModelParams {
    /// Id to register under. Doubles as the catalog id on the HuggingFace path
    pub model_id: String,
    /// Omit to have the node fetch the ONNX graph and tokenizer from
    /// HuggingFace Hub, using `model_id` as the catalog id. Set it to point at
    /// files already on the node's filesystem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Required alongside `path`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokenizer_path: Option<String>,
    /// Required alongside `path` unless `catalog_id` covers it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<TextEmbeddingFamily>,
    /// Inherit `embedding_dim` / `max_sequence_length` from the catalog, and
    /// enforce the entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when neither `catalog_id` nor the HuggingFace path is used
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedding_dim: Option<u32>,
    /// Token ceiling per input. Defaults to 512
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_sequence_length: Option<u32>,
}

/// Parameters for [`MultimodalClient::text_embed`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextEmbedParams {
    /// Loaded model id
    pub model_id: String,
    /// Texts to embed, one vector returned per input
    pub inputs: Vec<String>,
    /// Matryoshka truncation width (Qwen3-Embedding, EmbeddingGemma)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requested_dim: Option<u32>,
    /// L2-normalize each vector. Re-normalization after truncation is what
    /// makes a truncated vector comparable to a full-width one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize: Option<bool>,
}

/// One vector per input.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEmbedResult {
    /// Vectors, in input order
    #[serde(default)]
    pub embeddings: Vec<Vec<f32>>,
    /// Width of each vector
    #[serde(default)]
    pub dim: u32,
}

// ─── Segmentation (SAM 2 / EdgeSAM / MobileSAM) ─────────────────────────

/// Curated segmentation catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentationCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Decoder ABI: `sam1` or `sam2`
    #[serde(default)]
    pub family: String,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Decoder ABI. `Sam1` is the 6-input EdgeSAM / MobileSAM graph; `Sam2` is the
/// 7-input graph with high-resolution feature taps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentationFamily {
    /// EdgeSAM / MobileSAM
    Sam1,
    /// SAM 2
    Sam2,
}

/// Parameters for [`MultimodalClient::load_segmentation_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadSegmentationModelParams {
    /// Id to register under
    pub model_id: String,
    /// Node-local path to the image-encoder ONNX
    pub encoder_path: String,
    /// Node-local path to the mask-decoder ONNX
    pub decoder_path: String,
    /// Inherit `family` / `input_size` from the catalog, and enforce the
    /// entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<SegmentationFamily>,
    /// Encoder input resolution. Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_size: Option<u32>,
}

/// A point anchoring the mask to a pixel. `is_foreground` distinguishes "this
/// is the object" from "this is background".
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PointPrompt {
    /// Pixel column in the original image
    pub x: f32,
    /// Pixel row in the original image
    pub y: f32,
    /// `true` includes the point in the object, `false` excludes it
    pub is_foreground: bool,
}

/// Prompt for [`MultimodalClient::segment`]. Coordinates are original-image
/// pixels — the runtime scales them into encoder space itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SegmentPrompt {
    /// A single point
    Point {
        /// Pixel column
        x: f32,
        /// Pixel row
        y: f32,
        /// Foreground or background
        is_foreground: bool,
    },
    /// A corner-pair box
    Box {
        /// Left
        x0: f32,
        /// Top
        y0: f32,
        /// Right
        x1: f32,
        /// Bottom
        y1: f32,
    },
    /// Several points at once, mixing foreground and background
    Points {
        /// The points
        points: Vec<PointPrompt>,
    },
}

/// Parameters for [`MultimodalClient::segment`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SegmentParams {
    /// Loaded model id
    pub model_id: String,
    /// Base64-encoded PNG / JPEG / WebP bytes
    pub image_base64: String,
    /// Where to anchor the mask
    pub prompts: Vec<SegmentPrompt>,
}

// ─── Text-promptable segmentation (SAM 3 / SAM 3.1) ─────────────────────

/// Curated text-promptable segmentation catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextSegmentationCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Box prompt for [`MultimodalClient::text_segment`] — centre plus extent,
/// unlike the corner pairs the click-driven [`SegmentPrompt::Box`] takes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TextSegmentBoxPrompt {
    /// Centre column
    pub cx: f32,
    /// Centre row
    pub cy: f32,
    /// Width
    pub w: f32,
    /// Height
    pub h: f32,
}

/// Parameters for [`MultimodalClient::text_segment`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextSegmentParams {
    /// Loaded model id
    pub model_id: String,
    /// Base64-encoded PNG / JPEG / WebP bytes
    pub image_base64: String,
    /// Free-text label, e.g. `"dog"`. Pass `""` together with `box_prompt` to
    /// run box-only mode.
    pub text_prompt: String,
    /// Restrict the search to one region
    #[serde(skip_serializing_if = "Option::is_none")]
    pub box_prompt: Option<TextSegmentBoxPrompt>,
    /// Defaults to 0.5
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_threshold: Option<f32>,
}

// ─── Detection (RF-DETR, D-FINE) ─────────────────────────────────────────

/// Curated detection catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Post-processing ABI: `rf_detr` or `d_fine`
    #[serde(default)]
    pub family: String,
    /// Size of the label space the graph indexes
    #[serde(default)]
    pub num_classes: u32,
    /// Square input resolution
    #[serde(default)]
    pub input_size: u32,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Post-processing ABI. `RfDetr` indexes 90 COCO classes and returns raw
/// logits in `cxcywh`; `DFine` indexes 80 and returns sorted `xyxy` pixels.
/// Both are NMS-free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionFamily {
    /// RF-DETR
    RfDetr,
    /// D-FINE
    DFine,
}

/// Parameters for [`MultimodalClient::load_detection_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadDetectionModelParams {
    /// Id to register under
    pub model_id: String,
    /// Node-local path to the ONNX file
    pub path: String,
    /// Inherit `family` / `input_size` / `num_classes` from the catalog, and
    /// enforce the entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<DetectionFamily>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_size: Option<u32>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_classes: Option<u32>,
}

/// Parameters for [`MultimodalClient::detect`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetectParams {
    /// Loaded model id
    pub model_id: String,
    /// Base64-encoded PNG / JPEG / WebP bytes
    pub image_base64: String,
    /// Drop boxes scoring below this. Defaults to 0.25
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_threshold: Option<f32>,
}

/// One detected object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detection {
    /// `[x0, y0, x1, y1]` in original-image pixels
    pub bbox: [f32; 4],
    /// Index into the model's label space
    pub label_id: u32,
    /// Confidence in `[0, 1]`
    pub score: f32,
}

// ─── Audio ASR ───────────────────────────────────────────────────────────

/// Curated audio (ASR) catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Decoder pipeline: `moonshine` / `whisper` / `parakeet` / `canary`
    #[serde(default)]
    pub family: String,
    /// Longest clip the graph accepts in one pass
    #[serde(default)]
    pub max_audio_seconds: u32,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Decoder pipeline. Each family has its own mel-spectrogram front end and
/// decoding loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioFamily {
    /// Moonshine v2
    Moonshine,
    /// Whisper / Distil-Whisper
    Whisper,
    /// Parakeet-TDT, RNN-T joint decoding
    Parakeet,
    /// Canary, NeMo Conformer AED
    Canary,
}

/// Which Whisper export is behind the graph — they differ in decoder prefix
/// and language support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhisperVariant {
    /// English-only Distil-Whisper (small.en / medium.en)
    #[serde(rename = "distil-en")]
    DistilEn,
    /// Multilingual Distil-Whisper large-v3
    #[serde(rename = "distil-large-v3")]
    DistilLargeV3,
    /// Whisper large-v3-turbo
    #[serde(rename = "large-v3-turbo")]
    LargeV3Turbo,
}

/// Canary's decoder prefix language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CanaryLang {
    /// English
    En,
    /// German
    De,
    /// Spanish
    Es,
    /// French
    Fr,
}

/// Parameters for [`MultimodalClient::load_audio_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadAudioModelParams {
    /// Id to register under
    pub model_id: String,
    /// Node-local path to the encoder ONNX
    pub encoder_path: String,
    /// Node-local path to the decoder ONNX
    pub decoder_path: String,
    /// Required for `moonshine` and `whisper`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokenizer_path: Option<String>,
    /// Required for `parakeet` and `canary`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preprocessor_path: Option<String>,
    /// Required for `parakeet` and `canary`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vocab_path: Option<String>,
    /// Inherit `family` / `max_audio_seconds` (and the inferred Whisper
    /// variant) from the catalog, and enforce the entry's license tier
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Required when `catalog_id` is omitted
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<AudioFamily>,
    /// Defaults to 30
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_audio_seconds: Option<u32>,
    /// Required for Whisper-family loads unless `catalog_id` covers it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whisper_variant: Option<WhisperVariant>,
    /// Canary only. Defaults to `En`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_lang: Option<CanaryLang>,
    /// Canary only. Defaults to `En` — set it differently from `source_lang`
    /// to translate rather than transcribe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_lang: Option<CanaryLang>,
}

/// Parameters for [`MultimodalClient::transcribe`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranscribeParams {
    /// Loaded model id
    pub model_id: String,
    /// Base64-encoded WAV / FLAC / MP3 bytes
    pub audio_base64: String,
    /// BCP-47 hint for multilingual graphs
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Return per-segment timings
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamps: Option<bool>,
    /// Decoding temperature
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

// ─── Video ───────────────────────────────────────────────────────────────

/// Curated video catalog entry. These describe the reference clip encoders;
/// [`MultimodalClient::load_video_model`] composes over an image encoder
/// instead.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoCatalogEntry {
    /// Catalog id
    pub id: String,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// License tier
    #[serde(default)]
    pub license_tier: String,
    /// Remaining catalog fields
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Parameters for [`MultimodalClient::load_video_model`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoadVideoModelParams {
    /// Id to register the clip encoder under
    pub model_id: String,
    /// Id of an image encoder already online via
    /// [`MultimodalClient::load_vision_model`]
    pub vision_model_id: String,
    /// Frames to sample per clip. Defaults to 8, clamped to `1..=128`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_frames: Option<u32>,
}

/// Parameters for [`MultimodalClient::video_embed`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoEmbedParams {
    /// Loaded clip-encoder id
    pub model_id: String,
    /// Base64-encoded video container bytes
    pub video_base64: String,
    /// L2-normalize the pooled vector
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize: Option<bool>,
    /// Keep every `frame_stride`-th decoded frame instead of spreading the
    /// samples evenly across the clip. Still capped at the `num_frames` the
    /// clip encoder was registered with, so a tight stride surveys the opening
    /// of the clip rather than the whole of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_stride: Option<u32>,
}

// ─── Client ──────────────────────────────────────────────────────────────

/// Client for the ONNX-backed multi-modal runtimes on a Tenzro node.
///
/// # Example
///
/// ```no_run
/// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
/// # use tenzro_sdk::multimodal::{LoadVisionModelParams, ImageEmbedParams};
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let client = TenzroClient::connect(SdkConfig::testnet()).await?;
/// let mm = client.multimodal();
///
/// // Browse what the node curates, then bring one online. `catalog_id`
/// // carries the structural parameters, so only the path is left to give.
/// let catalog = mm.list_vision_catalog().await?;
/// println!("{} vision encoders curated", catalog.models.len());
///
/// mm.load_vision_model(&LoadVisionModelParams {
///     model_id: "clip-b32".into(),
///     path: "/var/lib/tenzro/onnx/clip-vit-base-patch32.onnx".into(),
///     catalog_id: Some("clip-vit-b32".into()),
///     ..Default::default()
/// })
/// .await?;
///
/// let embedded = mm
///     .image_embed(&ImageEmbedParams {
///         model_id: "clip-b32".into(),
///         image_base64: "<base64 png>".into(),
///         normalize: Some(true),
///     })
///     .await?;
/// println!("{}-dim vector", embedded.dim);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct MultimodalClient {
    rpc: Arc<RpcClient>,
}

/// Curated entries for one modality.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogList<T> {
    /// The entries
    #[serde(default = "Vec::new")]
    pub models: Vec<T>,
}

impl MultimodalClient {
    /// Creates a new multi-modal client.
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    // ── Forecast ──

    /// Lists the curated forecast (timeseries) models.
    pub async fn list_forecast_catalog(&self) -> SdkResult<CatalogList<ForecastCatalogEntry>> {
        self.rpc
            .call("tenzro_listForecastCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the forecast models the node currently holds in memory.
    pub async fn list_forecast_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listForecastModels", serde_json::json!([]))
            .await
    }

    /// Brings a forecast model online from an ONNX file on the node's
    /// filesystem.
    pub async fn load_forecast_model(
        &self,
        params: &LoadForecastModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadForecastModel", serde_json::json!([params]))
            .await
    }

    /// Drops a forecast model from memory.
    pub async fn unload_forecast_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadForecastModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Predicts `horizon` steps beyond the supplied `history`.
    pub async fn forecast(&self, params: &ForecastParams) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_forecast", serde_json::json!([params]))
            .await
    }

    // ── Vision ──

    /// Lists the curated vision encoders.
    pub async fn list_vision_catalog(&self) -> SdkResult<CatalogList<VisionCatalogEntry>> {
        self.rpc
            .call("tenzro_listVisionCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the vision encoders the node currently holds in memory.
    pub async fn list_vision_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listVisionModels", serde_json::json!([]))
            .await
    }

    /// Brings a vision encoder online from an ONNX file on the node's
    /// filesystem.
    pub async fn load_vision_model(
        &self,
        params: &LoadVisionModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadVisionModel", serde_json::json!([params]))
            .await
    }

    /// Drops a vision encoder from memory.
    pub async fn unload_vision_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadVisionModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Embeds one image.
    pub async fn image_embed(&self, params: &ImageEmbedParams) -> SdkResult<EmbedResult> {
        self.rpc
            .call("tenzro_imageEmbed", serde_json::json!([params]))
            .await
    }

    /// Scores an image against a text query. Needs a paired text tower, so it
    /// only works for the CLIP and SigLIP2 entries — a self-supervised
    /// encoder like DINOv3 has no text side to compare against.
    pub async fn image_text_similarity(
        &self,
        model_id: &str,
        image_base64: &str,
        text: &str,
    ) -> SdkResult<ImageTextSimilarityResult> {
        self.rpc
            .call(
                "tenzro_imageTextSimilarity",
                serde_json::json!([{
                    "model_id": model_id,
                    "image_base64": image_base64,
                    "text": text,
                }]),
            )
            .await
    }

    // ── Text embeddings ──

    /// Lists the curated text-embedding models.
    pub async fn list_text_embedding_catalog(
        &self,
    ) -> SdkResult<CatalogList<TextEmbeddingCatalogEntry>> {
        self.rpc
            .call("tenzro_listTextEmbeddingCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the text-embedding models the node currently holds in memory.
    pub async fn list_text_embedding_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listTextEmbeddingModels", serde_json::json!([]))
            .await
    }

    /// Brings a text-embedding model online. Called with a `catalog_id` and no
    /// `path`, the node fetches the ONNX graph and tokenizer from HuggingFace
    /// Hub itself.
    pub async fn load_text_embedding_model(
        &self,
        params: &LoadTextEmbeddingModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadTextEmbeddingModel", serde_json::json!([params]))
            .await
    }

    /// Drops a text-embedding model from memory.
    pub async fn unload_text_embedding_model(
        &self,
        model_id: &str,
    ) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadTextEmbeddingModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Embeds a batch of texts, one vector per input.
    pub async fn text_embed(&self, params: &TextEmbedParams) -> SdkResult<TextEmbedResult> {
        self.rpc
            .call("tenzro_textEmbed", serde_json::json!([params]))
            .await
    }

    // ── Segmentation ──

    /// Lists the curated click-driven segmentation models.
    pub async fn list_segmentation_catalog(
        &self,
    ) -> SdkResult<CatalogList<SegmentationCatalogEntry>> {
        self.rpc
            .call("tenzro_listSegmentationCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the segmentation models the node currently holds in memory.
    pub async fn list_segmentation_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listSegmentationModels", serde_json::json!([]))
            .await
    }

    /// Brings a segmentation model online. Takes two graphs: the image encoder
    /// runs once per image, the mask decoder once per prompt.
    pub async fn load_segmentation_model(
        &self,
        params: &LoadSegmentationModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadSegmentationModel", serde_json::json!([params]))
            .await
    }

    /// Drops a segmentation model from memory.
    pub async fn unload_segmentation_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadSegmentationModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Produces masks for the prompted regions of an image.
    pub async fn segment(&self, params: &SegmentParams) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_segment", serde_json::json!([params]))
            .await
    }

    // ── Text-promptable segmentation ──

    /// Lists the curated text-promptable segmentation models.
    pub async fn list_text_segmentation_catalog(
        &self,
    ) -> SdkResult<CatalogList<TextSegmentationCatalogEntry>> {
        self.rpc
            .call("tenzro_listTextSegmentationCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the text-promptable segmentation models the node currently holds
    /// in memory.
    pub async fn list_text_segmentation_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listTextSegmentationModels", serde_json::json!([]))
            .await
    }

    /// Brings a text-promptable segmentation model online. This loader always
    /// fetches from HuggingFace Hub, so it takes only the catalog id — there
    /// are no paths to supply.
    pub async fn load_text_segmentation_model(&self, model_id: &str) -> SdkResult<LoadModelResult> {
        self.rpc
            .call(
                "tenzro_loadTextSegmentationModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Drops a text-promptable segmentation model from memory.
    pub async fn unload_text_segmentation_model(
        &self,
        model_id: &str,
    ) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadTextSegmentationModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Segments every instance matching a free-text label — open-vocabulary,
    /// so the label need not come from a fixed class list.
    pub async fn text_segment(&self, params: &TextSegmentParams) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_textSegment", serde_json::json!([params]))
            .await
    }

    // ── Detection ──

    /// Lists the curated detection models.
    pub async fn list_detection_catalog(&self) -> SdkResult<CatalogList<DetectionCatalogEntry>> {
        self.rpc
            .call("tenzro_listDetectionCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the detection models the node currently holds in memory.
    pub async fn list_detection_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listDetectionModels", serde_json::json!([]))
            .await
    }

    /// Brings a detection model online from an ONNX file on the node's
    /// filesystem.
    pub async fn load_detection_model(
        &self,
        params: &LoadDetectionModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadDetectionModel", serde_json::json!([params]))
            .await
    }

    /// Drops a detection model from memory.
    pub async fn unload_detection_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadDetectionModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Locates objects in an image. Both families are NMS-free, so the boxes
    /// come back ready to use.
    pub async fn detect(&self, params: &DetectParams) -> SdkResult<Vec<Detection>> {
        self.rpc
            .call("tenzro_detect", serde_json::json!([params]))
            .await
    }

    // ── Audio ──

    /// Lists the curated audio (ASR) models.
    pub async fn list_audio_catalog(&self) -> SdkResult<CatalogList<AudioCatalogEntry>> {
        self.rpc
            .call("tenzro_listAudioCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the audio models the node currently holds in memory.
    pub async fn list_audio_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listAudioModels", serde_json::json!([]))
            .await
    }

    /// Brings an ASR model online. Which auxiliary paths are required depends
    /// on the family: Moonshine and Whisper need a tokenizer, Parakeet and
    /// Canary need a preprocessor and a vocabulary.
    pub async fn load_audio_model(
        &self,
        params: &LoadAudioModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadAudioModel", serde_json::json!([params]))
            .await
    }

    /// Drops an ASR model from memory.
    pub async fn unload_audio_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadAudioModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Transcribes audio to text.
    pub async fn transcribe(&self, params: &TranscribeParams) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_transcribe", serde_json::json!([params]))
            .await
    }

    // ── Video ──

    /// Lists the V-JEPA 2 entries the node knows about. They describe the
    /// reference clip encoders; [`MultimodalClient::load_video_model`]
    /// composes over an image encoder instead.
    pub async fn list_video_catalog(&self) -> SdkResult<CatalogList<VideoCatalogEntry>> {
        self.rpc
            .call("tenzro_listVideoCatalog", serde_json::json!([]))
            .await
    }

    /// Lists the clip encoders the node currently holds in memory.
    pub async fn list_video_models(&self) -> SdkResult<LoadedModelsList> {
        self.rpc
            .call("tenzro_listVideoModels", serde_json::json!([]))
            .await
    }

    /// Registers a clip encoder over an image encoder that
    /// [`MultimodalClient::load_vision_model`] has already brought online.
    /// Each call samples `num_frames` frames, embeds them through that
    /// encoder, and mean-pools. The node answers JSON-RPC `-32004` when
    /// `vision_model_id` names an encoder it has not loaded.
    pub async fn load_video_model(
        &self,
        params: &LoadVideoModelParams,
    ) -> SdkResult<LoadModelResult> {
        self.rpc
            .call("tenzro_loadVideoModel", serde_json::json!([params]))
            .await
    }

    /// Drops a clip encoder from memory. The image encoder underneath it stays
    /// loaded.
    pub async fn unload_video_model(&self, model_id: &str) -> SdkResult<UnloadModelResult> {
        self.rpc
            .call(
                "tenzro_unloadVideoModel",
                serde_json::json!([{ "model_id": model_id }]),
            )
            .await
    }

    /// Embeds a video clip into a single pooled vector. Frame extraction goes
    /// through the node's `ffmpeg`.
    pub async fn video_embed(&self, params: &VideoEmbedParams) -> SdkResult<EmbedResult> {
        self.rpc
            .call("tenzro_videoEmbed", serde_json::json!([params]))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_prompt_tags_on_type() {
        let point = serde_json::to_value(SegmentPrompt::Point {
            x: 12.0,
            y: 34.0,
            is_foreground: true,
        })
        .unwrap();
        assert_eq!(point["type"], "point");
        assert_eq!(point["is_foreground"], true);

        let boxed = serde_json::to_value(SegmentPrompt::Box {
            x0: 1.0,
            y0: 2.0,
            x1: 3.0,
            y1: 4.0,
        })
        .unwrap();
        assert_eq!(boxed["type"], "box");
    }

    /// Absent optionals must not reach the node as explicit nulls — the
    /// handlers distinguish "not supplied" from "supplied as null".
    #[test]
    fn absent_optionals_are_omitted() {
        let params = LoadVisionModelParams {
            model_id: "clip".into(),
            path: "/tmp/clip.onnx".into(),
            catalog_id: Some("clip-vit-b32".into()),
            ..Default::default()
        };
        let json = serde_json::to_value(&params).unwrap();
        assert!(json.get("input_size").is_none());
        assert!(json.get("normalization").is_none());
        assert_eq!(json["catalog_id"], "clip-vit-b32");
    }

    #[test]
    fn whisper_variant_uses_hyphenated_wire_names() {
        assert_eq!(
            serde_json::to_value(WhisperVariant::DistilLargeV3).unwrap(),
            serde_json::json!("distil-large-v3")
        );
    }

    #[test]
    fn families_serialize_snake_case() {
        assert_eq!(
            serde_json::to_value(DetectionFamily::RfDetr).unwrap(),
            serde_json::json!("rf_detr")
        );
        assert_eq!(
            serde_json::to_value(SegmentationFamily::Sam2).unwrap(),
            serde_json::json!("sam2")
        );
        assert_eq!(
            serde_json::to_value(TextEmbeddingFamily::SentenceEmbedding).unwrap(),
            serde_json::json!("sentence_embedding")
        );
        assert_eq!(
            serde_json::to_value(CanaryLang::De).unwrap(),
            serde_json::json!("de")
        );
    }
}
