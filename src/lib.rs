//! Tenzro Network Rust SDK
//!
//! The official Rust SDK for building applications on Tenzro Network,
//! an AI-Native, Agentic, Tokenized Settlement Layer blockchain.
//!
//! # Overview
//!
//! This SDK provides a clean, ergonomic API for developers to:
//! - Connect to Tenzro Network nodes
//! - Manage wallets and transactions
//! - Perform AI model inference
//! - Execute settlement and payments
//! - Register and interact with AI agents
//! - Participate in governance
//! - Bridge tokens cross-chain
//! - Manage identity (DIDs, credentials)
//! - Use TEE attestation and ZK proofs
//! - Deploy and interact with smart contracts
//!
//! # Quick Start
//!
//! ```no_run
//! use tenzro_sdk::TenzroClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Connect to testnet
//!     let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
//!
//!     // Create wallet
//!     let wallet = client.wallet().create_wallet().await?;
//!     println!("Address: {}", wallet.address);
//!
//!     // Register identity
//!     let identity = client.identity().register_human("Alice").await?;
//!     println!("DID: {}", identity.did);
//!
//!     // List AI models
//!     let models = client.inference().list_models().await?;
//!     println!("{} models available", models.len());
//!
//!     Ok(())
//! }
//! ```
//!
//! # Modules
//!
//! The SDK is organized into domain-specific modules accessible via the
//! [`TenzroClient`]:
//!
//! - [`wallet`] -- Create wallets, check balances, send transactions
//! - [`identity`] -- TDIP DIDs, credentials, usernames, delegation
//! - [`agent`] -- Register agents, spawn, swarms, messaging
//! - [`inference`] -- Model discovery, inference requests
//! - [`token`] -- Create tokens, cross-VM transfers, registry
//! - [`bridge`] -- LayerZero, CCIP, deBridge bridging
//! - [`settlement`] -- Escrow, micropayments, batch settlement
//! - [`payment`] -- MPP, x402 payment protocols
//! - [`governance`] -- Proposals, voting, delegation
//! - [`staking`] -- Stake, unstake, rewards
//! - [`crypto`] -- Sign, verify, encrypt, decrypt, hash
//! - [`tee`] -- TEE attestation, seal/unseal
//! - [`zk`] -- ZK proof generation and verification
//! - [`custody`] -- MPC wallets, keystores, session keys
//! - [`contract`] -- Deploy contracts, ABI encoding
//! - [`app`] -- AppClient for developer-funded patterns

pub mod adaptive_burn;
pub mod agent;
pub mod agent_payments;
pub mod ap2;
pub mod api_key;
pub mod app;
pub mod attested_clock;
pub mod auth;
pub mod axelar;
pub mod babylon;
pub mod bridge;
pub mod bridge_fee;
pub mod caip;
pub mod canton;
pub mod capital;
pub mod ccip;
pub mod cct;
pub mod circuit_breaker;
pub mod client;
pub mod compliance;
pub mod compute;
pub mod config;
pub mod contract;
pub mod cortex;
pub mod crypto;
pub mod custody;
pub mod debridge;
pub mod discovery;
pub mod eip7702;
pub mod erc7683;
pub mod erc7802;
pub mod erc8004;
pub mod error;
pub mod events;
pub mod governance;
pub mod hosting;
pub mod hyperlane;
pub mod identity;
pub mod inference;
pub mod iroh;
pub mod ivms101;
pub mod lifi;
pub mod marketplace;
pub mod media_gen;
pub mod memory;
pub mod multimodal;
pub mod nanopayment;
pub mod nft;
pub mod passkey;
pub mod passkey_client;
pub mod signed_agent_card;
pub mod urwa;
pub mod wormhole_ntt;

/// Hardware-backed device keys + the biometric `KeystoreUnlocker` that makes
/// an embedded node's FROST wallet persist across restarts (macOS/iOS Secure
/// Enclave + Touch ID). Re-exports the [`tenzro-device-key`] crate so a Rust
/// embedder gets the unlocker without a second direct dependency:
///
/// ```ignore
/// use tenzro_sdk::device_key::SecureEnclaveUnlocker;
/// let unlocker = std::sync::Arc::new(
///     SecureEnclaveUnlocker::under_data_dir(&node_config.data_dir),
/// );
/// // tenzro_node::spawn_in_background_with_unlocker(node_config, unlocker).await?;
/// ```
///
/// Gated behind the `device-key` cargo feature, which is declared-but-inert
/// until `tenzro-device-key` is published to crates.io — same staging as the
/// `embedded` feature. See `Cargo.toml` for the one-line wiring to flip at
/// publish time.
#[cfg(feature = "device-key")]
pub mod device_key {
    pub use tenzro_device_key::*;
}
pub mod database;
pub mod files;
pub mod gateway;
pub mod knowledge;
pub mod mcp_host;
pub mod payment;
pub mod permit2;
pub mod provider;
pub mod resources;
pub mod rpc;
pub mod secure_mint;
pub mod seed_agent;
pub mod settlement;
pub mod signer;
pub mod skill;
pub mod sla;
pub mod snapshot;
pub mod stable_asset;
pub mod staking;
pub mod storage;
pub mod streaming;
pub mod svm_cross_vm;
pub mod task;
pub mod tee;
pub mod token;
pub mod tool;
pub mod training;
pub mod types;
pub mod validator;
pub mod wallet;
pub mod workflow;
pub mod wormhole;
pub mod zk;

// Re-export main types for convenience
pub use client::{BlockInfo, BlockRange, FaucetResponse, NodeInfo, NodeStatus, TenzroClient};
pub use config::SdkConfig;
pub use error::{SdkError, SdkResult};
pub use rpc::RpcClient;

// Re-export core types
pub use types::{
    Address, AgentIdentity, AgentTemplate, CanonicalModelHash, MmprojSpec, ModelFileRecord,
    ModelInfo, PeerHintRecord, ServingProfile, TaskInfo, TaskQuote,
};

// Re-export SVM Cross-VM constants and instruction builders
pub use svm_cross_vm::{
    PROGRAM_ID_DERIVATION_DOMAIN, TENZRO_CROSS_VM_PROGRAM_ID, TENZRO_CROSS_VM_PROGRAM_ID_BASE58,
    TENZRO_CROSS_VM_PROGRAM_ID_HEX, encode_bridge_from_evm, encode_bridge_to_evm,
    encode_register_token_pointer, encode_transfer_cross_vm,
};

// Re-export client modules
pub use adaptive_burn::AdaptiveBurnClient;
pub use agent::AgentClient;
pub use agent_payments::AgentPaymentClient;
pub use ap2::{Ap2Client, Ap2MandatePairValidation, Ap2MandateVerification, Ap2ProtocolInfo};
pub use api_key::{
    ApiKeyClient, ApiKeyList, ApiKeyRecord, CreateApiKeyParams, CreatedApiKey, KeyClass,
    MyApiKeyList, RevokeApiKeyResult,
};
pub use app::{
    AppClient, AppRecord, AppSigningKeySpec, AppSigningKeyView, DidEnvelope, EnvelopeSigner,
    SettleOutcome, SettlementAuthorization,
};
pub use auth::{
    ApprovalDecision, ApprovalRecord, AuthClient, IntrospectionResult, OAuthDiscovery,
    OnboardSession, PendingApprovals, RefreshedToken, RevokeResponse, TokenExchangeResult,
};
pub use bridge::BridgeClient;
pub use canton::{
    CantonClient, CantonDomain, CantonDomainList, CantonMandate, DamlCommandResult, DamlContract,
    DamlContractsQuery, DamlContractsResponse, MandateSubmitReceipt,
};
pub use ccip::{
    CcipClient, CcipExecutionState, CcipFeeQuote, CcipSendEnvelope, CcipTokenAmount,
    CcipTransferResult,
};
pub use cct::{CctClient, CctPool, CctPoolList};
pub use circuit_breaker::CircuitBreakerClient;
pub use compliance::{ComplianceClient, ComplianceResult, ComplianceRules, FreezeResult};
pub use contract::{CallResult, ContractClient, DeployResult};
pub use cortex::{
    AttestationRequirement, CortexClient, CortexMetadata, CortexPricing, CortexReceipt,
    CortexRequest, CortexResponse, CortexWorkerEntry, CortexWorkerList, ReasoningTier,
};
pub use crypto::{
    CryptoClient, DecryptResult, DerivedKey, EncryptResult, KeyPair, SharedSecret, SignatureResult,
    VerifyResult,
};
pub use custody::{
    CustodyClient, EncryptedKeystore, KeyShare, MpcWallet, RotationResult, SessionKey,
    SpendingPolicy as CustodySpendingPolicy,
};
pub use debridge::{
    DebridgeChain, DebridgeClient, DebridgeInstructions, DebridgeSwapResult, DebridgeTokenInfo,
    DebridgeTxData,
};
pub use eip7702::{
    Eip7702Client, Eip7702Designator, Eip7702ParsedDesignator, Eip7702ProtocolInfo,
    Eip7702SigningHash,
};
pub use erc7683::{Erc7683Client, Erc7683OrderList, Erc7683Output};
pub use erc7802::Erc7802Client;
pub use erc8004::{Erc8004Agent, Erc8004AgentId, Erc8004Calldata, Erc8004Client, Erc8004Metadata};
pub use events::{
    Event, EventClient, Subscription, WebhookDeletion, WebhookList, WebhookRegistration,
};
pub use governance::{
    DelegationResult, GovernanceClient, GovernanceProposal, VoteReceipt, VotingPower,
};
pub use hosting::{
    DeployFunctionBuilder, DeployMachineBuilder, HostingClient, PublishSiteBuilder, SiteRoute,
};
pub use identity::{IdentityClient, IdentityInfo, IdentityType, UsernameResolution};
pub use inference::{
    BillableTotals, BillableUnits, GenerationStats, GlobalUsageStats, InferenceClient,
    InferenceUsage, IntentParams, ModelHashList, ModelUsageStats, OrchestrateRequest,
    OrchestrationOutcome, OrchestrationStep, ProviderUsageStats, RouteDecision, RouteOutcome,
    UsageRecord,
};
pub use iroh::{
    IrohAlpnEntry, IrohAlpnList, IrohClient, IrohEndpointId, IrohInfo, IrohPublishResult,
};
pub use lifi::{
    LifiChain, LifiClient, LifiQuote, LifiRoute, LifiRouteRequest, LifiStatus,
    LifiTransactionRequest,
};
pub use marketplace::MarketplaceClient;
pub use media_gen::{
    MediaGenCatalog, MediaGenClient, MediaGenInspectionClient, MediaGenJobList, MediaGenPayload,
    MediaGenPublished, MediaGenQuote, MediaGenWorkerList,
};
pub use nanopayment::NanopaymentClient;
pub use nft::{CollectionInfo, MintResult, NftClient, NftInfo, NftTransferResult, PointerResult};
pub use passkey::{
    AuthenticatorAssertion, AuthenticatorRegistration, CrossDeviceLink, PasskeyConfig,
    PasskeyCredential, PasskeyWallet, PlatformAuthenticator, SoftwareP256Authenticator,
    WebAuthnSigner, WebAuthnValidator,
};
pub use payment::{
    GatewayInfo, PaymentChallenge, PaymentClient, PaymentReceipt, PaymentSession,
    X402SchemeDescriptor, X402SchemeRegistry,
};
pub use provider::{
    ChatMessage, ChatOptions, ChatResponse, ComputeBond, ComputeBondParams, DownloadProgress,
    GpuDevice, GpuVendor, HardwareProfile, ModelEndpoint, ModelLoad, ParticipateResponse,
    ProviderClient, ProviderStats, ServeOptions, Visibility,
};
pub use seed_agent::SeedAgentClient;
pub use settlement::{SettleResponse, SettlementClient, SettlementRequest};
pub use signer::{
    Erc7579ModuleType, GuardianSignature, KeyBlob, KeyId, KeyStorage, PackedUserOperation,
    RecoveryError, RecoveryGuardian, RecoveryProposal, SignContext, Signature, Signer, SignerError,
    SignerKind, StorageCapabilities, StorageError, StoragePolicy, TeeBackend, TxHash, Validator,
    ValidatorError,
};
pub use skill::SkillClient;
pub use sla::{SlaClient, SlaOutstandingProbe, SlaOutstandingProbes, SlaParams, SlaProbeIssued};
pub use snapshot::{
    SnapshotChunk, SnapshotChunkApplied, SnapshotClient, SnapshotList, SnapshotManifest,
    SnapshotOfferAccepted, SnapshotSummary,
};
pub use staking::StakingClient;
pub use streaming::{
    Event as StreamEvent, SseConnection, StreamResult, StreamingClient, SubscriptionHandle,
};
pub use task::TaskClient;
pub use tee::{
    AttestationResult, SealedData, TeeClient, TeeInfo, TeeProvider, TeeVerifyResult, UnsealedData,
};
pub use token::{
    PendingWithdrawal, TokenBalance, TokenClient, TokenInfo, TokenList, TokenListEntry,
    TransferResult, TreasuryApproval, TreasuryConfig, TreasuryExecution, WTNZO_EVM_ADDRESS,
    WrapResult,
};
pub use tool::ToolClient;
pub use training::{
    ListTrainingRunsResult, SealedDatasetManifest, SealedShardEnvelope, TrainerDaemonStatus,
    TrainingInspectionClient, TrainingReceipt, TrainingRun, TrainingRunStatus,
};
pub use validator::{
    ListValidatorsResult, ValidatorClient, ValidatorRegistryEntry, ValidatorStatus,
};
pub use wallet::{AssetBalance, HybridSigner, WalletBalance, WalletClient};
pub use wormhole::{WormholeChainId, WormholeClient, WormholeTransferResult, WormholeVaaId};
pub use zk::{CircuitInfo, ProvingKey, ZkClient, ZkProof, ZkVerifyResult};
