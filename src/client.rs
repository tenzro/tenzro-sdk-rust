//! Main SDK client for Tenzro Network
//!
//! This module provides the primary entry point for interacting with Tenzro Network.

use crate::config::SdkConfig;
use crate::error::{SdkError, SdkResult};
use crate::rpc::RpcClient;
use crate::types::Address;
use crate::{
    agent::AgentClient, agent_payments::AgentPaymentClient, ap2::Ap2Client, api_key::ApiKeyClient,
    auth::AuthClient, bridge::BridgeClient, canton::CantonClient,
    circuit_breaker::CircuitBreakerClient, compliance::ComplianceClient, contract::ContractClient,
    cortex::CortexClient, crypto::CryptoClient, custody::CustodyClient, debridge::DebridgeClient,
    erc7802::Erc7802Client, events::EventClient, governance::GovernanceClient,
    identity::IdentityClient, inference::InferenceClient, marketplace::MarketplaceClient,
    nanopayment::NanopaymentClient, nft::NftClient, payment::PaymentClient,
    provider::ProviderClient, settlement::SettlementClient, skill::SkillClient,
    staking::StakingClient, streaming::StreamingClient, task::TaskClient, tee::TeeClient,
    token::TokenClient, tool::ToolClient, wallet::WalletClient, zk::ZkClient,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

/// Main Tenzro Network client
///
/// The primary entry point for developers to interact with Tenzro Network.
///
/// # Example
///
/// ```no_run
/// use tenzro_sdk::TenzroClient;
///
/// #[tokio::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
///
///     let block_number = client.block_number().await?;
///     println!("Current block: {}", block_number);
///
///     Ok(())
/// }
/// ```
#[derive(Clone)]
pub struct TenzroClient {
    config: Arc<SdkConfig>,
    pub(crate) rpc: Arc<RpcClient>,
}

impl TenzroClient {
    /// Creates a new client connected to the given RPC endpoint.
    ///
    /// This is the simplest way to get started. Uses default timeout and settings.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use tenzro_sdk::TenzroClient;
    ///
    /// #[tokio::main]
    /// async fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
    ///     println!("Connected!");
    ///     Ok(())
    /// }
    /// ```
    pub async fn new(endpoint: &str) -> SdkResult<Self> {
        let config = SdkConfig::builder().endpoint(endpoint).build()?;
        Self::connect(config).await
    }

    /// Connects to a Tenzro Network node with full configuration.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use tenzro_sdk::{TenzroClient, config::SdkConfig};
    ///
    /// #[tokio::main]
    /// async fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     let config = SdkConfig::testnet();
    ///     let client = TenzroClient::connect(config).await?;
    ///     Ok(())
    /// }
    /// ```
    pub async fn connect(config: SdkConfig) -> SdkResult<Self> {
        tracing::info!("Connecting to Tenzro Network at {}", config.endpoint);

        let timeout = Duration::from_millis(config.timeout_ms);
        let rpc = RpcClient::new(&config.endpoint, timeout)?;

        let client = Self {
            config: Arc::new(config),
            rpc: Arc::new(rpc),
        };

        tracing::info!("Successfully connected to Tenzro Network");
        Ok(client)
    }

    /// Constructs a client that dispatches JSON-RPC calls directly to an
    /// embedded [`tenzro_node::TenzroNode`] running in the same process.
    /// No HTTP, no localhost port, no IPC overhead — the same gate +
    /// handler chain the HTTP endpoint runs, invoked as a function
    /// call. Available behind the `embedded` cargo feature.
    ///
    /// Intended for desktop apps (e.g. `tenzro-inference`) and
    /// in-process test harnesses where the SDK consumer and the node
    /// live in the same process.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use std::sync::Arc;
    /// use tenzro_sdk::TenzroClient;
    ///
    /// // `node_handle` came from `tenzro_node::spawn_in_background(...)`
    /// let client = TenzroClient::embedded(node_handle.node());
    /// let block = client.block_number().await?;
    /// ```
    #[cfg(feature = "embedded")]
    pub fn embedded(node: Arc<tenzro_node::TenzroNode>) -> Self {
        let config = SdkConfig::builder()
            .endpoint("embedded:///")
            .build()
            .expect("static embedded config builds");
        Self {
            config: Arc::new(config),
            rpc: Arc::new(RpcClient::embedded(node)),
        }
    }

    /// Checks if the node is reachable by calling `eth_chainId`
    pub async fn is_connected(&self) -> bool {
        self.get_chain_id().await.is_ok()
    }

    /// Gets the current block number (height)
    pub async fn block_number(&self) -> SdkResult<u64> {
        let hex: String = self
            .rpc
            .call("tenzro_blockNumber", serde_json::json!([]))
            .await?;
        parse_hex_u64(&hex)
    }

    /// Gets a block by its height
    pub async fn get_block(&self, height: u64) -> SdkResult<BlockInfo> {
        let block: BlockInfo = self
            .rpc
            .call(
                "tenzro_getBlock",
                serde_json::json!([{ "block_number": height }]),
            )
            .await?;
        Ok(block)
    }

    /// Gets the latest block
    pub async fn get_latest_block(&self) -> SdkResult<BlockInfo> {
        let block: BlockInfo = self
            .rpc
            .call(
                "tenzro_getBlock",
                serde_json::json!([{ "height": "latest" }]),
            )
            .await?;
        Ok(block)
    }

    /// Fetch a contiguous range of blocks for catch-up sync.
    ///
    /// Returns up to `max_results` blocks (default 64, capped at 256). The
    /// response includes `next_height` and `more_available` so a lagging
    /// client can paginate forward until caught up. `more_available` reflects
    /// whether the chain has further blocks beyond `next_height`, independent
    /// of the requested `end_height`, so a sync loop can step over pruning
    /// gaps by repeatedly calling with `start_height = response.next_height`.
    pub async fn get_block_range(
        &self,
        start_height: u64,
        end_height: u64,
        max_results: Option<u64>,
    ) -> SdkResult<BlockRange> {
        let mut params = serde_json::json!({
            "startHeight": start_height,
            "endHeight": end_height,
        });
        if let Some(max) = max_results {
            params["maxResults"] = serde_json::json!(max);
        }
        let range: BlockRange = self.rpc.call("tenzro_getBlockRange", params).await?;
        Ok(range)
    }

    /// Gets the balance of an address (in wei)
    pub async fn get_balance(&self, address: Address) -> SdkResult<u128> {
        let hex: String = self
            .rpc
            .call(
                "tenzro_getBalance",
                serde_json::json!([format!("0x{}", hex::encode(address.as_bytes()))]),
            )
            .await?;
        parse_hex_u128(&hex)
    }

    /// Gets the nonce of an address
    pub async fn get_nonce(&self, address: Address) -> SdkResult<u64> {
        let hex: String = self
            .rpc
            .call(
                "tenzro_getNonce",
                serde_json::json!([format!("0x{}", hex::encode(address.as_bytes()))]),
            )
            .await?;
        parse_hex_u64(&hex)
    }

    /// Gets the chain ID
    pub async fn get_chain_id(&self) -> SdkResult<u64> {
        let hex: String = self.rpc.call("eth_chainId", serde_json::json!([])).await?;
        parse_hex_u64(&hex)
    }

    /// Returns the current effective gas price in wei (base fee + suggested
    /// priority tip). Tracks the EIP-1559 fee market — value adjusts ±12.5%
    /// per block based on parent gas usage vs. the 15M target.
    pub async fn gas_price(&self) -> SdkResult<u128> {
        let hex: String = self.rpc.call("eth_gasPrice", serde_json::json!([])).await?;
        parse_hex_u128(&hex)
    }

    /// Returns a suggested EIP-1559 priority fee (tip) in wei. Use this to
    /// fill `maxPriorityFeePerGas` on a Type-2 transaction; derive the base-fee
    /// portion from `fee_history` or the parent block's `base_fee_per_gas`.
    pub async fn max_priority_fee_per_gas(&self) -> SdkResult<u128> {
        let hex: String = self
            .rpc
            .call("eth_maxPriorityFeePerGas", serde_json::json!([]))
            .await?;
        parse_hex_u128(&hex)
    }

    /// Returns base-fee history and gas-usage ratios for the last `block_count`
    /// blocks. `newest_block` is a hex height or `"latest"`. `reward_percentiles`
    /// requests per-block tip percentiles (e.g. `[25.0, 50.0, 75.0]`); pass
    /// `None` to omit. `base_fee_per_gas` returns `block_count + 1` entries —
    /// the last is the predicted base fee for the next block. Used by wallets
    /// to model `maxFeePerGas` and `maxPriorityFeePerGas`.
    pub async fn fee_history(
        &self,
        block_count: u64,
        newest_block: &str,
        reward_percentiles: Option<&[f64]>,
    ) -> SdkResult<FeeHistory> {
        let percentiles = reward_percentiles
            .map(|p| serde_json::json!(p))
            .unwrap_or(serde_json::json!([]));
        let history: FeeHistory = self
            .rpc
            .call(
                "eth_feeHistory",
                serde_json::json!([format!("0x{:x}", block_count), newest_block, percentiles]),
            )
            .await?;
        Ok(history)
    }

    /// Signs and sends a transfer atomically via the node's hybrid signing
    /// path (`tenzro_signAndSendTransaction`).
    ///
    /// The node resolves the signing wallet from the ambient auth context
    /// (DPoP-bound bearer JWT), constructs the canonical `Transaction::hash()`
    /// preimage including the PQ public key, signs both the Ed25519 and
    /// ML-DSA-65 legs, and submits to the mempool. Private keys never travel
    /// over the wire. `from` must be the wallet's derived address — the
    /// admission-time sender-impersonation guard rejects any other sender.
    pub async fn send_transaction(
        &self,
        from: Address,
        to: Address,
        value: u64,
        gas_limit: Option<u64>,
        gas_price: Option<u64>,
    ) -> SdkResult<String> {
        let mut tx = serde_json::json!({
            "from": format!("0x{}", hex::encode(from.as_bytes())),
            "to": format!("0x{}", hex::encode(to.as_bytes())),
            "value": value,
        });

        if let Some(gl) = gas_limit {
            tx["gas_limit"] = serde_json::json!(gl);
        }
        if let Some(gp) = gas_price {
            tx["gas_price"] = serde_json::json!(gp);
        }

        let tx_hash: String = self.rpc.call("tenzro_signAndSendTransaction", tx).await?;
        Ok(tx_hash)
    }

    /// Gets information about the connected node
    pub async fn node_info(&self) -> SdkResult<NodeInfo> {
        let rpc_info: serde_json::Value = self
            .rpc
            .call("tenzro_nodeInfo", serde_json::json!([]))
            .await?;

        Ok(NodeInfo {
            version: rpc_info["version"]
                .as_str()
                .unwrap_or("unknown")
                .to_string(),
            chain_id: self.config.chain_id,
            block_height: rpc_info["block_height"].as_u64().unwrap_or(0),
            peer_count: rpc_info["peer_count"].as_u64().unwrap_or(0) as u32,
            syncing: rpc_info["state"]
                .as_str()
                .map(|s| s == "syncing")
                .unwrap_or(false),
        })
    }

    /// Gets the node status via the Web API
    pub async fn get_status(&self) -> SdkResult<NodeStatus> {
        self.rpc.get("/status").await
    }

    /// Requests testnet TNZO tokens from the faucet
    pub async fn request_faucet(&self, address: Address) -> SdkResult<FaucetResponse> {
        let body = serde_json::json!({
            "address": format!("0x{}", hex::encode(address.as_bytes())),
        });
        self.rpc.post("/faucet", &body).await
    }

    /// Gets the TNZO total supply
    pub async fn total_supply(&self) -> SdkResult<String> {
        self.rpc
            .call("tenzro_totalSupply", serde_json::json!([]))
            .await
    }

    /// Gets the peer count
    pub async fn peer_count(&self) -> SdkResult<u64> {
        let hex: String = self
            .rpc
            .call("tenzro_peerCount", serde_json::json!([]))
            .await?;
        parse_hex_u64(&hex)
    }

    /// Gets the libp2p network metrics snapshot.
    ///
    /// Returns counters and gauges from `tenzro_network::NetworkMetrics`,
    /// including `peer_address_migrations_total` for QUIC path migration /
    /// mobile network switch / NAT rebinding observability.
    pub async fn network_stats(&self) -> SdkResult<NetworkStats> {
        let v: serde_json::Value = self
            .rpc
            .call("tenzro_getNetworkStats", serde_json::json!([]))
            .await?;
        serde_json::from_value(v).map_err(SdkError::from)
    }

    /// Creates a wallet client for wallet operations
    pub fn wallet(&self) -> WalletClient {
        WalletClient::new(self.rpc.clone())
    }

    /// Creates a passkey-first custody client — enrollment, signing, social
    /// recovery, session-key grants, hardware-signer install, smart-account
    /// queries. Maps 1:1 to the `tenzro_*Passkey*` / `tenzro_*Recovery*` /
    /// `tenzro_*SessionKey*` / `tenzro_*HardwareSigner*` /
    /// `tenzro_*SmartAccount*` RPC surface.
    pub fn passkey_rpc(&self) -> crate::passkey_client::PasskeyClient {
        crate::passkey_client::PasskeyClient::new(self.rpc.clone())
    }

    /// Creates an inference client for AI model inference
    pub fn inference(&self) -> InferenceClient {
        InferenceClient::new(self.rpc.clone())
    }

    /// Creates a multi-modal client over the node's ONNX runtimes —
    /// forecast, vision encoders, text embeddings, click-driven and
    /// text-promptable segmentation, detection, audio ASR, and video.
    /// Each modality exposes the curated catalog, the loaded set, load,
    /// unload, and one inference verb.
    pub fn multimodal(&self) -> crate::multimodal::MultimodalClient {
        crate::multimodal::MultimodalClient::new(self.rpc.clone())
    }

    /// Creates a Cortex client for recurrent-depth reasoning operations.
    ///
    /// Cortex meters and bills recurrent-loop depth directly, as its own
    /// primitive.
    /// Use this to submit reasoning requests with explicit budget envelopes
    /// (Fast / Standard / Deep / Institutional tiers) and receive signed
    /// receipts binding inputs, outputs, and worker identity.
    pub fn cortex(&self) -> CortexClient {
        CortexClient::new(self.rpc.clone())
    }

    /// Creates a settlement client for payment settlement
    pub fn settlement(&self) -> SettlementClient {
        SettlementClient::new(self.rpc.clone())
    }

    /// Creates an agent client for AI agent operations
    pub fn agent(&self) -> AgentClient {
        AgentClient::new(self.rpc.clone())
    }

    /// Creates an identity client for TDIP identity operations
    pub fn identity(&self) -> IdentityClient {
        IdentityClient::new(self.rpc.clone())
    }

    /// Creates a payment client for MPP/x402 payment operations
    pub fn payment(&self) -> PaymentClient {
        PaymentClient::new(self.rpc.clone())
    }

    /// Creates a governance client for governance operations
    pub fn governance(&self) -> GovernanceClient {
        GovernanceClient::new(self.rpc.clone())
    }

    /// Creates a provider client for network participation and model serving
    pub fn provider(&self) -> ProviderClient {
        ProviderClient::new(self.rpc.clone())
    }

    /// Creates a storage client for decentralized object storage and streaming
    /// storage deals (targets a node serving the `storage` role).
    pub fn storage(&self) -> crate::storage::StorageClient {
        crate::storage::StorageClient::new(self.rpc.clone())
    }

    /// Creates a compute client for fixed-term CPU/GPU rentals and streaming
    /// compute deals (targets a node serving the `ai` role).
    pub fn compute(&self) -> crate::compute::ComputeClient {
        crate::compute::ComputeClient::new(self.rpc.clone())
    }

    /// Creates a task client for task marketplace operations
    pub fn task(&self) -> TaskClient {
        TaskClient::new(self.rpc.clone())
    }

    /// Creates a marketplace client for agent template marketplace operations
    pub fn marketplace(&self) -> MarketplaceClient {
        MarketplaceClient::new(self.rpc.clone())
    }

    /// Creates a memory client for per-agent memory tier operations
    /// (`tenzro_memory*`). Requires DPoP+JWT bearer auth via
    /// `TENZRO_BEARER_JWT` / `TENZRO_DPOP_PROOF` env vars.
    pub fn memory(&self) -> crate::memory::MemoryClient {
        crate::memory::MemoryClient::new(self.rpc.clone())
    }

    /// Creates a Canton client for Canton/DAML operations
    pub fn canton(&self) -> CantonClient {
        CantonClient::new(self.rpc.clone())
    }

    /// Creates a staking client for TNZO staking operations
    pub fn staking(&self) -> StakingClient {
        StakingClient::new(self.rpc.clone())
    }

    /// Creates a token client for token registry and cross-VM operations
    pub fn token(&self) -> TokenClient {
        TokenClient::new(self.rpc.clone())
    }

    /// Creates a contract client for smart contract deployment
    pub fn contract(&self) -> ContractClient {
        ContractClient::new(self.rpc.clone())
    }

    /// Creates a skill client for Skills Registry operations
    pub fn skill(&self) -> SkillClient {
        SkillClient::new(self.rpc.clone())
    }

    /// Creates a tool client for Tool Registry operations
    pub fn tool(&self) -> ToolClient {
        ToolClient::new(self.rpc.clone())
    }

    /// Creates a knowledge client for Knowledge Registry operations
    /// (vector DBs, RAG indices, document corpora, data feeds,
    /// embedding stores).
    pub fn knowledge(&self) -> crate::knowledge::KnowledgeClient {
        crate::knowledge::KnowledgeClient::new(self.rpc.clone())
    }

    /// Creates a unified-resource client for cross-registry discovery
    /// (`tenzro_listResources`), single-call invocation
    /// (`tenzro_useResource`), and atomic child-agent spawn
    /// (`tenzro_spawnChildAgent`).
    pub fn resources(&self) -> crate::resources::ResourcesClient {
        crate::resources::ResourcesClient::new(self.rpc.clone())
    }

    /// Creates a managed-database client for the engine catalog, database
    /// create/rescale/drop, partition placement, connection issuance, and
    /// engine-dialect queries (Postgres / Qdrant / Valkey / Lance / Tantivy).
    pub fn database(&self) -> crate::database::DatabaseClient {
        crate::database::DatabaseClient::new(self.rpc.clone())
    }

    /// Creates an object-storage client for the `/v1/files` surface.
    ///
    /// Requires an API key carrying the `storage` scope; the key's subject is
    /// the tenant who owns every file uploaded through it.
    pub fn files(&self) -> crate::files::FilesClient {
        crate::files::FilesClient::new(self.rpc.clone())
    }

    /// The universal gateway: discover and call any method this node serves.
    ///
    /// The typed clients above cover the surfaces worth a dedicated signature.
    /// This covers the rest, so nothing the node can do is unreachable from the
    /// SDK — and, because it enumerates the node's own registry rather than a
    /// list compiled into this crate, it cannot fall behind a node newer than
    /// the SDK.
    pub fn gateway(&self) -> crate::gateway::GatewayClient {
        crate::gateway::GatewayClient::new(self.rpc.clone())
    }

    /// Creates an MCP plugin host client. Operator-only — used to
    /// populate the sealed credential vault that the plugin host
    /// references when dispatching tenant invocations to upstream MCPs.
    pub fn mcp_host(&self) -> crate::mcp_host::McpHostClient {
        crate::mcp_host::McpHostClient::new(self.rpc.clone())
    }

    /// Creates an AP2 client for agentic payment protocol operations
    pub fn ap2(&self) -> Ap2Client {
        Ap2Client::new(self.rpc.clone())
    }

    /// Creates a bridge client for cross-chain token transfer operations
    pub fn bridge(&self) -> BridgeClient {
        BridgeClient::new(self.rpc.clone())
    }

    /// Creates a Chainlink CCIP client. Wraps the `tenzro_ccip*`
    /// JSON-RPC namespace on the node (fee quote, send, track,
    /// supported chains/tokens/lanes, CCT pool inspection, rate
    /// limits, and a router-mediated `bridge` that pins the route
    /// to the CCIP adapter).
    pub fn ccip(&self) -> crate::ccip::CcipClient {
        crate::ccip::CcipClient::new(self.rpc.clone())
    }

    /// Creates an agent payment client for spending policies and transactions
    pub fn agent_payments(&self) -> AgentPaymentClient {
        AgentPaymentClient::new(self.rpc.clone())
    }

    /// Creates a circuit breaker client for provider health management
    pub fn circuit_breaker(&self) -> CircuitBreakerClient {
        CircuitBreakerClient::new(self.rpc.clone())
    }

    /// Creates a nanopayment client for micropayment channel operations
    pub fn nanopayment(&self) -> NanopaymentClient {
        NanopaymentClient::new(self.rpc.clone())
    }

    /// Creates an ERC-7802 client for cross-chain token mint/burn operations
    pub fn erc7802(&self) -> Erc7802Client {
        Erc7802Client::new(self.rpc.clone())
    }

    /// Creates an ERC-8004 client for the trustless agents registry
    /// (identity, reputation, validation) on any EVM chain
    pub fn erc8004(&self) -> crate::erc8004::Erc8004Client {
        crate::erc8004::Erc8004Client::new(self.rpc.clone())
    }

    /// Creates a Wormhole client for cross-chain token transfers and
    /// VAA helpers via the node's Wormhole BridgeRouter adapter
    pub fn wormhole(&self) -> crate::wormhole::WormholeClient {
        crate::wormhole::WormholeClient::new(self.rpc.clone())
    }

    /// Creates an Iroh client for the `tenzro_iroh_*` namespace —
    /// endpoint id / ALPNs / publish / fetch over the shared
    /// `IrohBackedResolver` (QUIC + Pkarr + iroh-blobs substrate that
    /// also backs DA, training gradients, sealed shards, model fetch,
    /// agent memory archive, and A2A-over-iroh).
    pub fn iroh(&self) -> crate::iroh::IrohClient {
        crate::iroh::IrohClient::new(self.rpc.clone())
    }

    /// Creates an app-hosting client for the site / function / machine /
    /// lease JSON-RPC surface — deploy a static site, a `wasi:http`
    /// function, or a Firecracker microVM and serve it under a public
    /// hostname routed from the operator's ingress edge to any serving
    /// node over the `tenzro/http` ALPN. Mutations are DID-owner
    /// authenticated via `with_did_envelope`.
    pub fn hosting(&self) -> crate::hosting::HostingClient {
        crate::hosting::HostingClient::new(self.rpc.clone())
    }

    /// Creates an adaptive-burn governance dial client — read-only
    /// access to the current `BurnRateConfig`, rolling supply metrics,
    /// recommended burn-rate action, and in-flight adaptive-burn
    /// governance proposals.
    pub fn adaptive_burn(&self) -> crate::adaptive_burn::AdaptiveBurnClient {
        crate::adaptive_burn::AdaptiveBurnClient::new(self.rpc.clone())
    }

    /// Creates a device-binding client — the devices bound to an identity,
    /// what each proved about the hardware holding its key, whether a wallet
    /// may be created yet, and machine ownership transfer.
    pub fn device(&self) -> crate::device::DeviceClient {
        crate::device::DeviceClient::new(self.rpc.clone())
    }

    /// Creates a validator registry read client — `getValidatorState`
    /// / `listValidators` / `listActiveValidators`. Read-only;
    /// validators self-register via the staking transaction path.
    pub fn validators(&self) -> crate::validator::ValidatorClient {
        crate::validator::ValidatorClient::new(self.rpc.clone())
    }

    /// Creates a Tenzro Train read-side inspection client — list
    /// active runs, fetch a single run by `task_id`, fetch a sealed
    /// receipt, and fetch the installed Confidential-tier sealed-shard
    /// manifest. Safe to expose to monitoring agents — no write surface.
    pub fn training_inspection(&self) -> crate::training::TrainingInspectionClient {
        crate::training::TrainingInspectionClient::new(self.rpc.clone())
    }

    /// Creates a Tenzro Train write-side client — post tasks, enroll
    /// trainers (including Confidential-tier enrollments that bind a
    /// TEE attestation to the sealed-shard manifest), submit outer
    /// gradients, finalize rounds, install sealed-shard manifests.
    /// The wallet kernel signs every write through the configured
    /// custody quorum; this client is the wire surface that the
    /// wallet's training adapter routes through.
    pub fn training(&self) -> crate::training::TrainingClient {
        crate::training::TrainingClient::new(self.rpc.clone())
    }

    /// Creates a Tenzro Media Gen read-side client — the curated
    /// diffusers catalog, a pixel-step price quote, the job queue, the
    /// worker registry, a job's signed receipt, and the rendered bytes
    /// or intermediate latent behind it. No write surface.
    pub fn media_gen_inspection(&self) -> crate::media_gen::MediaGenInspectionClient {
        crate::media_gen::MediaGenInspectionClient::new(self.rpc.clone())
    }

    /// Creates a Tenzro Media Gen write-side client — post a job, enroll
    /// a worker, claim a job or one expert half of it, report progress,
    /// publish rendered bytes, hand an intermediate latent to the
    /// low-noise partner, and seal the receipt.
    pub fn media_gen(&self) -> crate::media_gen::MediaGenClient {
        crate::media_gen::MediaGenClient::new(self.rpc.clone())
    }

    /// Creates a validator-side SLA fault-detector inspection client.
    /// Wraps `tenzro_slaIssueProbe`, `tenzro_slaListOutstandingProbes`,
    /// and `tenzro_slaGetParams`. The probe-issuing call is
    /// validator-only; on a non-validator node it returns
    /// `-32000 SlaManager not initialized`.
    pub fn sla(&self) -> crate::sla::SlaClient {
        crate::sla::SlaClient::new(self.rpc.clone())
    }

    /// Creates a state-sync snapshot client. Wraps the read half of
    /// state-sync — `tenzro_listSnapshots`, `tenzro_getSnapshotManifest`,
    /// and `tenzro_getSnapshotChunk`. Callers MUST verify a manifest's
    /// `state_root_hex` against a trusted QC at the same height before
    /// applying it; the manifest attests only to its own chunks.
    pub fn snapshot(&self) -> crate::snapshot::SnapshotClient {
        crate::snapshot::SnapshotClient::new(self.rpc.clone())
    }

    /// Creates a SeedAgent registry client (Spec 10) — read-only
    /// access to the singleton `TreasuryEarmark`, registered `Charter`s,
    /// provisioned `SeedAgentRecord`s, and network activity metrics.
    pub fn seed_agent(&self) -> crate::seed_agent::SeedAgentClient {
        crate::seed_agent::SeedAgentClient::new(self.rpc.clone())
    }

    /// Creates an ERC-7683 cross-chain intent client (Spec 4) —
    /// origin-side order reads, destination-side fill writes, and
    /// fill-record reads.
    pub fn erc7683(&self) -> crate::erc7683::Erc7683Client {
        crate::erc7683::Erc7683Client::new(self.rpc.clone())
    }

    /// Creates an EIP-7702 (Set EOA Account Code) helper client.
    /// Wraps `tenzro_eip7702SigningHash`, `tenzro_eip7702BuildDesignator`,
    /// `tenzro_eip7702ParseDesignator`, and `tenzro_eip7702ProtocolInfo`.
    /// These are stateless helpers — the EOA's secp256k1 signature
    /// and the on-chain installation of the designator are performed
    /// out of band by the caller.
    pub fn eip7702(&self) -> crate::eip7702::Eip7702Client {
        crate::eip7702::Eip7702Client::new(self.rpc.clone())
    }

    /// Creates a CCT (Chainlink Cross-Chain Token) client for inspecting
    /// the canonical TNZO CCT pool registry
    pub fn cct(&self) -> crate::cct::CctClient {
        crate::cct::CctClient::new(self.rpc.clone())
    }

    /// Creates a Capital Intent client for regulated capital allocation
    /// over tokenized assets (`tenzro_capitalIntent*`), 1:1-backed
    /// reserve attestations, and attested mints
    pub fn capital(&self) -> crate::capital::CapitalClient {
        crate::capital::CapitalClient::new(self.rpc.clone())
    }

    /// Creates a multi-agent saga workflow client. Drives workflows
    /// through Execute → Verify → Compensate step lifecycles with optional
    /// per-step escrow and Canton DAML mirroring.
    pub fn workflow(&self) -> crate::workflow::WorkflowClient {
        crate::workflow::WorkflowClient::new(self.rpc.clone())
    }

    /// Creates a Permit2 `SignatureTransfer` client. Wraps the
    /// `tenzro_permit2*` RPCs (domain separator, digest, atomic
    /// verify + nonce consume, nonce read). Used by gasless flows and
    /// ERC-7683 origin opens.
    pub fn permit2(&self) -> crate::permit2::Permit2Client {
        crate::permit2::Permit2Client::new(self.rpc.clone())
    }

    /// Creates a Secure-Mint registry client. Enforces a per-token
    /// 1:1 reserve-attestation invariant for tokenized real-world
    /// assets via `tenzro_setSecureMintPolicy`, `tenzro_secureMintApply`,
    /// `tenzro_secureMintRecordBurn`, etc.
    pub fn secure_mint(&self) -> crate::secure_mint::SecureMintClient {
        crate::secure_mint::SecureMintClient::new(self.rpc.clone())
    }

    /// Creates a stable-asset issuance client. Issuer-agnostic stable-unit
    /// policies layered on the Secure-Mint reserve floor via
    /// `tenzro_registerStableAsset`, `tenzro_mintStableAsset`,
    /// `tenzro_redeemStableAsset`, `tenzro_getStableAsset`.
    pub fn stable_asset(&self) -> crate::stable_asset::StableAssetClient {
        crate::stable_asset::StableAssetClient::new(self.rpc.clone())
    }

    /// Creates an ERC-7943 (uRWA) client. Read paths
    /// (`tenzro_urwaIsKillSwitched`, `tenzro_urwaGetFrozenTokens`)
    /// are public; mutation paths
    /// (`tenzro_urwaSetFrozenTokens`, `tenzro_urwaTriggerKillSwitch`,
    /// `tenzro_urwaClearKillSwitch`) require the operator admin token
    /// to be configured on the underlying client.
    pub fn urwa(&self) -> crate::urwa::UrwaClient {
        crate::urwa::UrwaClient::new(self.rpc.clone())
    }

    /// Creates an IVMS101 Travel Rule envelope client.
    pub fn ivms101(&self) -> crate::ivms101::Ivms101Client {
        crate::ivms101::Ivms101Client::new(self.rpc.clone())
    }

    /// Creates a TEE-attested clock client.
    pub fn attested_clock(&self) -> crate::attested_clock::AttestedClockClient {
        crate::attested_clock::AttestedClockClient::new(self.rpc.clone())
    }

    /// Creates an A2A v1.0 SignedAgentCard canonical-hash client.
    pub fn signed_agent_card(&self) -> crate::signed_agent_card::SignedAgentCardClient {
        crate::signed_agent_card::SignedAgentCardClient::new(self.rpc.clone())
    }

    /// Creates a Wormhole NTT (Native Token Transfers) catalog client.
    pub fn wormhole_ntt(&self) -> crate::wormhole_ntt::WormholeNttClient {
        crate::wormhole_ntt::WormholeNttClient::new(self.rpc.clone())
    }

    /// Creates a bridge-fee-in-TNZO client. Quotes destination-native
    /// fees in TNZO and enumerates per-adapter sponsorship pool vault
    /// addresses.
    pub fn bridge_fee(&self) -> crate::bridge_fee::BridgeFeeClient {
        crate::bridge_fee::BridgeFeeClient::new(self.rpc.clone())
    }

    /// Creates a Hyperlane V3 messaging client. Tenzro runs a
    /// sovereign Tenzro-validator-set ISM.
    pub fn hyperlane(&self) -> crate::hyperlane::HyperlaneClient {
        crate::hyperlane::HyperlaneClient::new(self.rpc.clone())
    }

    /// Creates an Axelar GMP client. Reach into Cosmos / Move /
    /// Stellar / XRPL / and 30+ chains via canonical `call_contract`
    /// + Gas Service pre-pay.
    pub fn axelar(&self) -> crate::axelar::AxelarClient {
        crate::axelar::AxelarClient::new(self.rpc.clone())
    }

    /// Creates a Babylon Bitcoin staking client. Register a Tenzro
    /// validator as a Babylon finality provider, submit EOTS over
    /// Tenzro block hashes, read aggregated BTC stake.
    pub fn babylon(&self) -> crate::babylon::BabylonClient {
        crate::babylon::BabylonClient::new(self.rpc.clone())
    }

    /// Creates a CAIP discovery client for `tenzro_caip2` /
    /// `tenzro_caip10` / `tenzro_caip19` per the submitted `tenzro`
    /// CASA namespace.
    pub fn caip(&self) -> crate::caip::CaipClient {
        crate::caip::CaipClient::new(self.rpc.clone())
    }

    /// Discovery + helper RPCs for the IBC-Eureka, NEAR Chain
    /// Signatures, BitVM2, Hyperbridge, Stargate V2 Hydra, Universal
    /// Resolver, SIWT, KERI, MPC pre-sign / PKR, global supply, and
    /// Institution-identity modules.
    pub fn discovery(&self) -> crate::discovery::DiscoveryClient {
        crate::discovery::DiscoveryClient::new(self.rpc.clone())
    }

    /// Creates an NFT client for collection and token management
    pub fn nft(&self) -> NftClient {
        NftClient::new(self.rpc.clone())
    }

    /// Creates a compliance client for ERC-3643 regulated token operations
    pub fn compliance(&self) -> ComplianceClient {
        ComplianceClient::new(self.rpc.clone())
    }

    /// Creates an event client for querying and subscribing to on-chain events
    pub fn events(&self) -> EventClient {
        EventClient::new(self.rpc.clone())
    }

    /// Creates a deBridge DLN client for cross-chain swaps
    pub fn debridge(&self) -> DebridgeClient {
        DebridgeClient::new(self.rpc.clone())
    }

    /// Creates a crypto client for cryptographic operations
    pub fn crypto(&self) -> CryptoClient {
        CryptoClient::new(self.rpc.clone())
    }

    /// Creates a TEE client for Trusted Execution Environment operations
    pub fn tee(&self) -> TeeClient {
        TeeClient::new(self.rpc.clone())
    }

    /// Creates a ZK client for zero-knowledge proof operations
    pub fn zk(&self) -> ZkClient {
        ZkClient::new(self.rpc.clone())
    }

    /// Creates a custody client for key custody and wallet security operations
    pub fn custody(&self) -> CustodyClient {
        CustodyClient::new(self.rpc.clone())
    }

    /// Creates a streaming client for real-time inference and event streaming
    pub fn streaming(&self) -> StreamingClient {
        StreamingClient::new(self.rpc.clone())
    }

    /// Creates an auth client for OAuth 2.1 + DPoP onboarding,
    /// JWT/DID revocation, and HITL approval flows.
    pub fn auth(&self) -> AuthClient {
        AuthClient::new(self.rpc.clone())
    }

    /// Creates an API-key management client.
    ///
    /// Surfaces both control planes:
    /// - **Operator** (admin-token-gated): `create` / `list` / `revoke` —
    ///   issue, enumerate, and revoke any key on this node. Sourced from
    ///   `TENZRO_ADMIN_TOKEN` by the underlying `RpcClient`.
    /// - **Subject** (`X-Tenzro-Api-Key`-authenticated): `list_mine` /
    ///   `revoke_mine` — manage keys belonging to the caller's own
    ///   subject. Sourced from `TENZRO_API_KEY`.
    ///
    /// Every Tenzro node operator holds their own admin token for
    /// *their own* node. There is no global "Tenzro Labs token," and
    /// admin capabilities do not extend to network-wide state — see
    /// `docs/api-keys.md`.
    pub fn api_key(&self) -> ApiKeyClient {
        ApiKeyClient::new(self.rpc.clone())
    }

    /// Returns the SDK configuration
    pub fn config(&self) -> &SdkConfig {
        &self.config
    }

    /// Returns the RPC endpoint URL for the HTTP backend, or `None`
    /// when this client was constructed with the embedded backend
    /// (the embedded backend has no URL — calls dispatch directly into
    /// an `Arc<TenzroNode>` in the same process).
    pub fn endpoint(&self) -> Option<&str> {
        self.rpc.endpoint()
    }

    /// Gets a transaction by hash.
    ///
    /// Resolves from finalized storage first, then falls back to the consensus
    /// mempool. The returned object's `status` field is `"pending"` while the
    /// transaction is in-mempool and `"finalized"` once it has been included in
    /// a block — callers polling immediately after broadcast can therefore
    /// distinguish "not yet finalized" from "unknown hash" (the RPC returns
    /// `null` only when the hash is unknown to both storage and mempool).
    pub async fn get_transaction(&self, hash: &str) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_getTransaction", serde_json::json!([hash]))
            .await
    }

    /// Checks if the node is syncing
    pub async fn syncing(&self) -> SdkResult<bool> {
        let result: serde_json::Value = self
            .rpc
            .call("tenzro_syncing", serde_json::json!([]))
            .await?;
        Ok(result
            .get("syncing")
            .and_then(|v| v.as_bool())
            .unwrap_or(false))
    }

    /// Gets the finalized block height
    pub async fn get_finalized_block(&self) -> SdkResult<u64> {
        let hex: String = self
            .rpc
            .call("tenzro_getFinalizedBlock", serde_json::json!([]))
            .await?;
        parse_hex_u64(&hex)
    }

    /// Exports the node configuration
    pub async fn export_config(&self) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_exportConfig", serde_json::json!([]))
            .await
    }

    /// Gets transaction history for an address
    pub async fn get_transaction_history(
        &self,
        address: &str,
        limit: Option<u32>,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_getTransactionHistory",
                serde_json::json!([{"address": address, "limit": limit}]),
            )
            .await
    }

    /// Lists all accounts
    pub async fn list_accounts(&self) -> SdkResult<serde_json::Value> {
        self.rpc
            .call("tenzro_listAccounts", serde_json::json!([]))
            .await
    }
}

/// Information about a Tenzro Network node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeInfo {
    /// Node software version
    pub version: String,
    /// Chain ID the node is connected to
    pub chain_id: u64,
    /// Current block height
    pub block_height: u64,
    /// Number of connected peers
    pub peer_count: u32,
    /// Whether the node is currently syncing
    pub syncing: bool,
}

/// Snapshot of libp2p network metrics exposed by `tenzro_getNetworkStats`.
///
/// All counter fields are monotonically-increasing totals since process start.
/// Gauge fields (`peers_connected`, `kad_routing_table_size`,
/// `gossipsub_mesh_size`) are instantaneous values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkStats {
    /// `false` when the network service has not been initialized.
    pub available: bool,
    /// Set when `available` is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default)]
    pub events_dropped: u64,
    #[serde(default)]
    pub dials_rejected_per_ip: u64,
    #[serde(default)]
    pub dials_rejected_global: u64,
    #[serde(default)]
    pub gossip_rejected_validator_only: u64,
    #[serde(default)]
    pub gossip_rejected_invalid: u64,
    #[serde(default)]
    pub gossip_rejected_duplicate: u64,
    #[serde(default)]
    pub gossip_published: u64,
    #[serde(default)]
    pub gossip_accepted: u64,
    #[serde(default)]
    pub connections_established: u64,
    #[serde(default)]
    pub connections_inbound_total: u64,
    #[serde(default)]
    pub connections_outbound_total: u64,
    #[serde(default)]
    pub peers_banned: u64,
    #[serde(default)]
    pub peers_connected: i64,
    #[serde(default)]
    pub kad_routing_table_size: i64,
    #[serde(default)]
    pub gossipsub_mesh_size: i64,
    /// Counter incremented on every observed remote-multiaddr change for an
    /// already-known peer (QUIC path migration, mobile network switch, NAT rebinding).
    #[serde(default)]
    pub peer_address_migrations_total: u64,
}

/// Block information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockInfo {
    /// Block height
    pub height: u64,
    /// Block hash
    pub hash: String,
    /// Previous block hash
    #[serde(default)]
    pub prev_hash: String,
    /// State root
    #[serde(default)]
    pub state_root: String,
    /// Transaction root
    #[serde(default)]
    pub tx_root: String,
    /// Block timestamp
    #[serde(default)]
    pub timestamp: String,
    /// Block proposer
    #[serde(default)]
    pub proposer: String,
    /// Transaction count
    #[serde(default)]
    pub tx_count: u64,
    /// Gas used
    #[serde(default)]
    pub gas_used: u64,
    /// Gas limit
    #[serde(default)]
    pub gas_limit: u64,
    /// EIP-1559 base fee per gas in wei (hex-encoded). `None` for pre-fee-market
    /// blocks. Use `eth_feeHistory` for time-series base-fee modeling.
    #[serde(default, rename = "base_fee_per_gas")]
    pub base_fee_per_gas: Option<String>,
}

/// Paginated block range response from `tenzro_getBlockRange`.
///
/// Each block is a free-form `serde_json::Value` so callers can parse height,
/// hash, timestamp (millis), proposer, and the rest without committing to a
/// fixed schema. Use `next_height` and `more_available` to drive pagination:
///
/// ```ignore
/// let mut cur = 0u64;
/// loop {
///     let r = client.get_block_range(cur, cur + 255, Some(256)).await?;
///     for block in &r.blocks { /* ... */ }
///     if !r.more_available { break; }
///     cur = r.next_height;
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockRange {
    /// Returned block summaries (heights between `startHeight` and the
    /// server-clamped end, inclusive). May be empty when the requested
    /// window falls inside a pruning gap.
    #[serde(default)]
    pub blocks: Vec<serde_json::Value>,
    /// Height the client should request next. Always advances, even when
    /// `blocks` is empty (server skips past gaps).
    #[serde(rename = "nextHeight", default)]
    pub next_height: u64,
    /// True if the chain has further blocks beyond `next_height`. Independent
    /// of the requested `endHeight` so a lagging client knows whether to keep
    /// paginating.
    #[serde(rename = "moreAvailable", default)]
    pub more_available: bool,
    /// Local node's tip at the time of the call.
    #[serde(rename = "localTip", default)]
    pub local_tip: u64,
}

/// EIP-1559 fee-history payload from `eth_feeHistory`.
///
/// `base_fee_per_gas` has length `block_count + 1` — the trailing entry is the
/// predicted base fee for the next block, suitable as the floor of a Type-2
/// transaction's `maxFeePerGas`. `reward[i][j]` is the `j`-th requested
/// percentile of priority tips paid in block `oldest_block + i` (empty when no
/// percentiles were requested).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeHistory {
    /// Lowest block height covered by this response (hex-encoded).
    #[serde(rename = "oldestBlock", default)]
    pub oldest_block: String,
    /// Per-block base fees in wei (hex-encoded). Length = `block_count + 1`.
    #[serde(rename = "baseFeePerGas", default)]
    pub base_fee_per_gas: Vec<String>,
    /// Per-block `gas_used / gas_limit` ratio.
    #[serde(rename = "gasUsedRatio", default)]
    pub gas_used_ratio: Vec<f64>,
    /// Per-block tip percentiles (wei, hex-encoded). Empty when
    /// `reward_percentiles` was `None`.
    #[serde(default)]
    pub reward: Option<Vec<Vec<String>>>,
}

/// Node status from Web API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeStatus {
    /// Node state (running, syncing, etc.)
    #[serde(default)]
    pub node_state: String,
    /// Node role (validator, user, etc.)
    #[serde(default)]
    pub role: String,
    /// Health status
    #[serde(default)]
    pub health: String,
    /// Current block height
    #[serde(default)]
    pub block_height: u64,
    /// Number of connected peers
    #[serde(default)]
    pub peer_count: u64,
    /// Uptime in seconds
    #[serde(default)]
    pub uptime_secs: u64,
}

/// Faucet response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaucetResponse {
    /// Whether the request succeeded
    pub success: bool,
    /// Transaction hash (if successful)
    pub tx_hash: Option<String>,
    /// Amount sent (e.g., "100 TNZO")
    #[serde(default)]
    pub amount: String,
    /// Status message
    #[serde(default)]
    pub message: String,
}

/// Parse a hex string (with or without "0x" prefix) into u64
fn parse_hex_u128(hex_str: &str) -> SdkResult<u128> {
    let stripped = hex_str.strip_prefix("0x").unwrap_or(hex_str);
    u128::from_str_radix(stripped, 16)
        .map_err(|e| SdkError::RpcError(format!("Failed to parse hex '{}': {}", hex_str, e)))
}

fn parse_hex_u64(hex_str: &str) -> SdkResult<u64> {
    let stripped = hex_str.strip_prefix("0x").unwrap_or(hex_str);
    u64::from_str_radix(stripped, 16)
        .map_err(|e| SdkError::RpcError(format!("Failed to parse hex '{}': {}", hex_str, e)))
}
