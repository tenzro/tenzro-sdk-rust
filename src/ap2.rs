//! AP2 Agentic Payment Protocol SDK for Tenzro Network
//!
//! This module provides the AP2 (Agentic Payment Protocol) for session-based
//! agent-to-provider payment flows via the A2A server.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// AP2 client for agentic payment protocol operations
///
/// Manages payment sessions between agents and providers, including
/// authorization, execution, and cancellation of payments.
///
/// # Example
///
/// ```no_run
/// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let config = SdkConfig::testnet();
/// # let client = TenzroClient::connect(config).await?;
/// let ap2 = client.ap2();
///
/// // Create an AP2 payment session
/// let session = ap2.create_session(
///     "did:tenzro:machine:agent-1",
///     "did:tenzro:machine:provider-1",
///     "inference",
///     1_000_000,
///     "TNZO",
/// ).await?;
/// println!("Session: {}", session.session_id);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Ap2Client {
    rpc: Arc<RpcClient>,
}

impl Ap2Client {
    /// Creates a new AP2 client
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Creates an AP2 payment session between an agent and a provider
    ///
    /// The session establishes a spending cap for the agent to authorize
    /// individual payments against.
    ///
    /// # Arguments
    ///
    /// * `agent_did` - DID of the paying agent
    /// * `provider_did` - DID of the service provider
    /// * `service` - Service type (e.g., "inference", "tee", "storage")
    /// * `max_amount` - Maximum amount the session can spend
    /// * `asset` - Asset symbol (e.g., "TNZO", "USDC")
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let session = ap2.create_session(
    ///     "did:tenzro:machine:agent-1",
    ///     "did:tenzro:machine:provider-1",
    ///     "inference",
    ///     5_000_000,
    ///     "TNZO",
    /// ).await?;
    /// println!("Session created: {}", session.session_id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn create_session(
        &self,
        agent_did: &str,
        provider_did: &str,
        service: &str,
        max_amount: u64,
        asset: &str,
    ) -> SdkResult<Ap2Session> {
        self.rpc
            .call(
                "tenzro_ap2CreateSession",
                serde_json::json!([{
                    "agent_did": agent_did,
                    "provider_did": provider_did,
                    "service": service,
                    "max_amount": max_amount,
                    "asset": asset,
                }]),
            )
            .await
    }

    /// Authorizes a payment within an existing AP2 session
    ///
    /// Creates an authorization for a specific amount that can then
    /// be executed. Authorizations expire if not executed promptly.
    ///
    /// # Arguments
    ///
    /// * `session_id` - The AP2 session ID
    /// * `amount` - Amount to authorize
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let auth = ap2.authorize_payment("session-123", 100_000).await?;
    /// println!("Authorization: {}", auth.authorization_id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn authorize_payment(
        &self,
        session_id: &str,
        amount: u64,
    ) -> SdkResult<Ap2Authorization> {
        self.rpc
            .call(
                "tenzro_ap2AuthorizePayment",
                serde_json::json!([{
                    "session_id": session_id,
                    "amount": amount,
                }]),
            )
            .await
    }

    /// Executes a previously authorized payment
    ///
    /// Settles the authorized payment on-chain and returns a receipt.
    ///
    /// # Arguments
    ///
    /// * `session_id` - The AP2 session ID
    /// * `authorization_id` - The authorization to execute
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let receipt = ap2.execute_payment("session-123", "auth-456").await?;
    /// println!("Payment settled: {}", receipt.receipt_id);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn execute_payment(
        &self,
        session_id: &str,
        authorization_id: &str,
    ) -> SdkResult<crate::payment::PaymentReceipt> {
        self.rpc
            .call(
                "tenzro_ap2ExecutePayment",
                serde_json::json!([{
                    "session_id": session_id,
                    "authorization_id": authorization_id,
                }]),
            )
            .await
    }

    /// Cancels an AP2 session and refunds any unspent funds
    ///
    /// # Arguments
    ///
    /// * `session_id` - The AP2 session ID to cancel
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let result = ap2.cancel_session("session-123").await?;
    /// println!("Refunded: {}", result.refunded);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn cancel_session(&self, session_id: &str) -> SdkResult<CancelResult> {
        self.rpc
            .call(
                "tenzro_ap2CancelSession",
                serde_json::json!([{
                    "session_id": session_id,
                }]),
            )
            .await
    }

    /// Gets the current state of an AP2 session
    ///
    /// # Arguments
    ///
    /// * `session_id` - The AP2 session ID
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let session = ap2.get_session("session-123").await?;
    /// println!("Spent: {} / {}", session.spent, session.max_amount);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_session(&self, session_id: &str) -> SdkResult<Ap2Session> {
        self.rpc
            .call(
                "tenzro_ap2GetSession",
                serde_json::json!([{
                    "session_id": session_id,
                }]),
            )
            .await
    }

    /// Lists all AP2 sessions for an agent
    ///
    /// # Arguments
    ///
    /// * `agent_did` - DID of the agent
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let config = SdkConfig::testnet();
    /// # let client = TenzroClient::connect(config).await?;
    /// let ap2 = client.ap2();
    /// let sessions = ap2.list_agent_sessions("did:tenzro:machine:agent-1").await?;
    /// println!("Agent has {} sessions", sessions.len());
    /// # Ok(())
    /// # }
    /// ```
    pub async fn list_agent_sessions(&self, agent_did: &str) -> SdkResult<Vec<Ap2Session>> {
        self.rpc
            .call(
                "tenzro_ap2ListSessions",
                serde_json::json!([{
                    "agent_did": agent_did,
                }]),
            )
            .await
    }

    // ─── AP2 Mandate Signing + Verification (Google AP2 spec) ────────────

    /// Signs an AP2 Checkout or Payment mandate via the auth-bound wallet's
    /// Ed25519 key, returning a verified `Vdc` envelope.
    ///
    /// The node builds the canonical AP2 v0.2 preimage internally and signs
    /// with `WalletService` — the caller never sees raw key material. The
    /// returned VDC self-verifies before being sent back, so a wrong DID /
    /// wallet pairing surfaces immediately.
    ///
    /// # Auth
    /// DPoP+JWT mandatory. The wallet must be Ed25519. `signer_did` MUST
    /// match the controller of the auth-bound wallet (principal for checkout,
    /// agent for payment).
    ///
    /// # Arguments
    ///
    /// * `mandate_kind` - `"checkout"` or `"payment"`
    /// * `mandate` - the full CheckoutMandate or PaymentMandate JSON
    /// * `signer_did` - signer DID (principal for checkout, agent for payment)
    pub async fn sign_mandate(
        &self,
        mandate_kind: &str,
        mandate: serde_json::Value,
        signer_did: &str,
    ) -> SdkResult<serde_json::Value> {
        self.rpc
            .call(
                "tenzro_ap2SignMandate",
                serde_json::json!([{
                    "mandate_kind": mandate_kind,
                    "mandate": mandate,
                    "signer_did": signer_did,
                }]),
            )
            .await
    }

    /// Verifies a single AP2 mandate (Verifiable Digital Credential)
    ///
    /// Checks the VDC proof, issuer, and schema for Checkout and Payment
    /// mandates per Google's AP2 specification.
    ///
    /// # Arguments
    ///
    /// * `vdc` - The full JSON-LD VC envelope with proof
    pub async fn verify_mandate(
        &self,
        vdc: serde_json::Value,
    ) -> SdkResult<Ap2MandateVerification> {
        self.rpc
            .call(
                "tenzro_ap2VerifyMandate",
                serde_json::json!([{ "vdc": vdc }]),
            )
            .await
    }

    /// Validates an AP2 Checkout+Payment mandate pair for consistency
    ///
    /// Ensures the payment mandate references the checkout mandate,
    /// amounts/items match the checkout constraints, and both VDCs verify.
    /// When `enforce_delegation` is true, additionally cross-checks the
    /// agent's TDIP `DelegationScope` against the checkout total via
    /// `IdentityRegistry::enforce_operation(agent_did, "payment", total)`.
    /// This is the AP2 + TDIP gate: AP2 authorizes the principal-signed
    /// mandate; TDIP authorizes the agent's broader operating envelope. Both
    /// must admit the checkout.
    ///
    /// # Arguments
    ///
    /// * `checkout_vdc` - The principal-signed CheckoutMandate VDC.
    /// * `payment_vdc` - The agent-signed PaymentMandate VDC.
    /// * `enforce_delegation` - If true, run the TDIP delegation gate after
    ///   AP2 validation succeeds. Pass `false` for AP2-only validation.
    pub async fn validate_mandate_pair(
        &self,
        checkout_vdc: serde_json::Value,
        payment_vdc: serde_json::Value,
        enforce_delegation: bool,
    ) -> SdkResult<Ap2MandatePairValidation> {
        self.rpc
            .call(
                "tenzro_ap2ValidateMandatePair",
                serde_json::json!([{
                    "checkout_vdc": checkout_vdc,
                    "payment_vdc": payment_vdc,
                    "enforce_delegation": enforce_delegation,
                }]),
            )
            .await
    }

    /// Returns AP2 protocol metadata (version, supported mandate types, VC formats)
    pub async fn protocol_info(&self) -> SdkResult<Ap2ProtocolInfo> {
        self.rpc
            .call("tenzro_ap2ProtocolInfo", serde_json::json!([]))
            .await
    }

    /// Lists the persisted AP2 mandates authorized by a controller DID
    /// (`tenzro_listMandates`). Each record captures the validated
    /// checkout/payment pair — amounts, asset, chain, merchant, expiry, and
    /// the stored checkout/payment VDCs — so a controller can audit what
    /// its agents were authorized to spend.
    pub async fn list_mandates(
        &self,
        controller_did: impl Into<String>,
    ) -> SdkResult<Ap2MandateList> {
        self.rpc
            .call(
                "tenzro_listMandates",
                serde_json::json!([{ "controller_did": controller_did.into() }]),
            )
            .await
    }
}

/// The set of persisted AP2 mandates for a controller DID.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2MandateList {
    #[serde(default)]
    pub controller_did: String,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub mandates: Vec<Ap2MandateRecord>,
}

/// A persisted AP2 mandate record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2MandateRecord {
    #[serde(default)]
    pub mandate_id: String,
    #[serde(default)]
    pub payment_mandate_id: String,
    #[serde(default)]
    pub controller_did: String,
    #[serde(default)]
    pub agent_did: String,
    #[serde(default)]
    pub merchant_did: String,
    #[serde(default)]
    pub description: String,
    /// Per-mandate spend ceiling as a decimal string.
    #[serde(default)]
    pub max_amount: String,
    /// Payment total as a decimal string.
    #[serde(default)]
    pub total_amount: String,
    #[serde(default)]
    pub asset: String,
    #[serde(default)]
    pub chain: String,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub delegation_enforced: bool,
    #[serde(default)]
    pub validated_at_ms: u64,
    #[serde(default)]
    pub checkout_vdc: serde_json::Value,
    #[serde(default)]
    pub payment_vdc: serde_json::Value,
}

/// An AP2 payment session between an agent and provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2Session {
    /// Unique session identifier
    #[serde(default)]
    pub session_id: String,
    /// DID of the paying agent
    #[serde(default)]
    pub agent_did: String,
    /// DID of the service provider
    #[serde(default)]
    pub provider_did: String,
    /// Service type (e.g., "inference", "tee")
    #[serde(default)]
    pub service: String,
    /// Maximum amount the session can spend
    #[serde(default)]
    pub max_amount: u64,
    /// Total amount spent so far
    #[serde(default)]
    pub spent: u64,
    /// Asset symbol (e.g., "TNZO")
    #[serde(default)]
    pub asset: String,
    /// Session status (e.g., "active", "cancelled", "completed")
    #[serde(default)]
    pub status: String,
    /// Session creation timestamp (Unix seconds)
    #[serde(default)]
    pub created_at: u64,
}

/// An authorization for a payment within an AP2 session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2Authorization {
    /// Unique authorization identifier
    #[serde(default)]
    pub authorization_id: String,
    /// Session this authorization belongs to
    #[serde(default)]
    pub session_id: String,
    /// Authorized amount
    #[serde(default)]
    pub amount: u64,
    /// Asset symbol
    #[serde(default)]
    pub asset: String,
    /// Expiration timestamp (Unix seconds)
    #[serde(default)]
    pub expires_at: u64,
}

/// Result from cancelling an AP2 session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelResult {
    /// Session that was cancelled
    #[serde(default)]
    pub session_id: String,
    /// Amount refunded to the agent
    #[serde(default)]
    pub refunded: u64,
}

/// Result of verifying a single AP2 mandate (Checkout / Payment VDC).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2MandateVerification {
    /// Whether the VDC proof is valid
    #[serde(default)]
    pub valid: bool,
    /// Mandate id carried by the VDC (set on success)
    #[serde(default)]
    pub mandate_id: Option<String>,
    /// Mandate kind: "checkout" | "payment" (set on success)
    #[serde(default)]
    pub kind: Option<String>,
    /// DID that signed the VDC (set on success)
    #[serde(default)]
    pub signer_did: Option<String>,
    /// Signature algorithm the VDC was signed under (set on success)
    #[serde(default)]
    pub alg: Option<String>,
    /// Reason for failure if `valid` is false
    #[serde(default)]
    pub error: Option<String>,
}

/// Result of validating a Checkout+Payment mandate pair.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2MandatePairValidation {
    /// Whether the pair is mutually consistent and both VDCs verify
    #[serde(default)]
    pub valid: bool,
    /// Mandate id of the checkout VDC (set on success)
    #[serde(default)]
    pub checkout_mandate_id: Option<String>,
    /// Mandate id of the payment VDC (set on success)
    #[serde(default)]
    pub payment_mandate_id: Option<String>,
    /// Principal DID (checkout signer, set on success)
    #[serde(default)]
    pub principal_did: Option<String>,
    /// Agent DID (payment signer, set on success)
    #[serde(default)]
    pub agent_did: Option<String>,
    /// Whether the TDIP delegation gate ran in addition to AP2 validation.
    /// Mirrors the `enforce_delegation` request flag.
    #[serde(default)]
    pub delegation_enforced: bool,
    /// Reason for failure if `valid` is false
    #[serde(default)]
    pub error: Option<String>,
}

/// AP2 protocol metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ap2ProtocolInfo {
    /// AP2 protocol version
    #[serde(default)]
    pub version: String,
    /// Algorithm mandates are signed under (e.g. "ed25519")
    #[serde(default)]
    pub signing_alg: String,
    /// Supported mandate kinds (`["checkout", "payment"]`)
    #[serde(default)]
    pub mandate_kinds: Vec<String>,
    /// Recognized `vct` claim values (e.g. `["mandate.checkout.1", …]`)
    #[serde(default)]
    pub vct_claims: Vec<String>,
    /// Supported presence modes (`["human_present", "human_not_present"]`)
    #[serde(default)]
    pub presence_modes: Vec<String>,
    /// Accepted `cnf` key-binding forms (`["jwk", "did"]`)
    #[serde(default)]
    pub cnf_forms: Vec<String>,
    /// How each `cnf` form is enforced, keyed by form
    #[serde(default)]
    pub cnf_enforcement: serde_json::Value,
    /// Ceilings applied during mandate-pair validation, outermost first
    #[serde(default)]
    pub ceilings: Vec<String>,
    /// Stripe SPT ceiling trigger, checks, and resolver
    #[serde(default)]
    pub spt_enforcement: serde_json::Value,
    /// On-chain escrow ceiling trigger, checks, and selectors
    #[serde(default)]
    pub escrow_enforcement: serde_json::Value,
    /// Agent-bond violation reporting flow and recognized violation kinds
    #[serde(default)]
    pub agent_bond_enforcement: serde_json::Value,
    /// Tenzro-specific mandate fields layered on top of AP2
    #[serde(default)]
    pub tenzro_extensions: serde_json::Value,
}
