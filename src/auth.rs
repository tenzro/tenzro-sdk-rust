//! OAuth 2.1 + DPoP onboarding helpers for Tenzro Network.
//!
//! Onboarding uses OAuth 2.1 (RFC 6749 successor) + DPoP-bound JWTs
//! (RFC 9449) + Rich Authorization Requests (RFC 9396). Participants —
//! humans, delegated agents under a human controller, and fully
//! autonomous agents — onboard via the three RPCs exposed here. Each
//! call provisions a TDIP identity (+ MPC wallet) and returns a JWT
//! bound to a holder-supplied DPoP `jkt` (RFC 7638 thumbprint of the
//! holder's Ed25519 public key).
//!
//! Subsequent privileged calls (sign + send transaction, escrow create,
//! release/refund, etc.) authenticate by sending the JWT in the
//! `Authorization: Bearer <jwt>` header alongside a per-request DPoP proof
//! in the `DPoP` header (when the token is DPoP-bound). The SDK forwards
//! both headers automatically when the `TENZRO_BEARER_JWT` and
//! `TENZRO_DPOP_PROOF` environment variables are set — see
//! [`crate::rpc::RpcClient`] for the transport-level wiring.
//!
//! # Example
//!
//! ```no_run
//! # use tenzro_sdk::{TenzroClient, config::SdkConfig};
//! # #[tokio::main]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let client = TenzroClient::connect(SdkConfig::testnet()).await?;
//! let auth = client.auth();
//! let session = auth.onboard_human("Alice", None).await?;
//! println!("DID:    {}", session.identity["did"]);
//! println!("Wallet: {}", session.wallet["address"]);
//! println!("Token:  {}…", &session.access_token[..32]);
//! # Ok(()) }
//! ```

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Client for OAuth 2.1 onboarding RPCs.
///
/// Construct via [`crate::TenzroClient::auth`].
#[derive(Clone)]
pub struct AuthClient {
    rpc: Arc<RpcClient>,
}

impl AuthClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Onboard a new **human** participant — provisions a TDIP `did:tenzro:human:*`
    /// identity, a fresh MPC wallet, and returns an OAuth 2.1 access token.
    ///
    /// # Arguments
    ///
    /// * `display_name` — human-readable label surfaced in approver UIs.
    /// * `dpop_jkt` — optional RFC 7638 JWK thumbprint of the holder's Ed25519
    ///   public key. If supplied, the issued JWT is DPoP-bound to that key
    ///   and every subsequent privileged call must accompany the bearer with
    ///   a fresh DPoP proof signed by the same key. Strongly recommended.
    pub async fn onboard_human(
        &self,
        display_name: &str,
        dpop_jkt: Option<&str>,
    ) -> SdkResult<OnboardSession> {
        let mut params = serde_json::json!({ "display_name": display_name });
        if let Some(jkt) = dpop_jkt {
            params["dpop_jkt"] = serde_json::Value::String(jkt.to_string());
        }
        self.rpc.call("tenzro_onboardHuman", params).await
    }

    /// Onboard a **delegated agent** that acts on behalf of an existing
    /// `controller_did` (typically a human). The agent inherits the
    /// controller's act-chain and is bounded by `delegation_scope`.
    ///
    /// Revoking the controller DID via [`Self::revoke_did`] cascades and
    /// invalidates this agent's token automatically.
    pub async fn onboard_delegated_agent(
        &self,
        controller_did: &str,
        capabilities: Vec<String>,
        delegation_scope: serde_json::Value,
        dpop_jkt: Option<&str>,
    ) -> SdkResult<OnboardSession> {
        let mut params = serde_json::json!({
            "controller_did": controller_did,
            "capabilities": capabilities,
            "delegation_scope": delegation_scope,
        });
        if let Some(jkt) = dpop_jkt {
            params["dpop_jkt"] = serde_json::Value::String(jkt.to_string());
        }
        self.rpc.call("tenzro_onboardDelegatedAgent", params).await
    }

    /// Onboard a **fully autonomous agent**. Unlike a delegated agent, this
    /// has no human controller — instead the agent must post a TNZO bond
    /// (slashable on misbehaviour) at `bond_funding_address` before
    /// onboarding succeeds.
    pub async fn onboard_autonomous_agent(
        &self,
        bond_funding_address: &str,
        dpop_jkt: Option<&str>,
    ) -> SdkResult<OnboardSession> {
        let mut params = serde_json::json!({
            "bond_funding_address": bond_funding_address,
        });
        if let Some(jkt) = dpop_jkt {
            params["dpop_jkt"] = serde_json::Value::String(jkt.to_string());
        }
        self.rpc.call("tenzro_onboardAutonomousAgent", params).await
    }

    /// Exchange a long-lived refresh token for a fresh access token. Mirrors
    /// OAuth 2.1 `grant_type=refresh_token`. Refresh tokens are opaque UUIDs
    /// with a 30-day TTL; access tokens are HS256 JWTs with a 1-hour TTL.
    ///
    /// If `dpop_jkt` is supplied, the new access token is DPoP-bound to that
    /// thumbprint. The refresh token itself is **not** rotated in V1.
    pub async fn refresh_token(
        &self,
        refresh_token: &str,
        dpop_jkt: Option<&str>,
    ) -> SdkResult<RefreshedToken> {
        let mut params = serde_json::json!({ "refresh_token": refresh_token });
        if let Some(jkt) = dpop_jkt {
            params["dpop_jkt"] = serde_json::Value::String(jkt.to_string());
        }
        self.rpc.call("tenzro_refreshToken", params).await
    }

    /// Mint a fresh access + refresh token pair against an existing MPC
    /// wallet. Useful when the holder already provisioned a wallet via
    /// `tenzro_createWallet` and now wants OAuth-style auth credentials
    /// without re-running the full onboarding flow.
    ///
    /// Returns the same shape as the three onboard variants —
    /// `OnboardSession` — so it slots into existing session-management code.
    pub async fn link_wallet_for_auth(
        &self,
        wallet_id: &str,
        dpop_jkt: Option<&str>,
        display_name: Option<&str>,
        ttl_secs: Option<u64>,
    ) -> SdkResult<OnboardSession> {
        let mut params = serde_json::json!({ "wallet_id": wallet_id });
        if let Some(jkt) = dpop_jkt {
            params["dpop_jkt"] = serde_json::Value::String(jkt.to_string());
        }
        if let Some(name) = display_name {
            params["display_name"] = serde_json::Value::String(name.to_string());
        }
        if let Some(ttl) = ttl_secs {
            params["ttl_secs"] = serde_json::Value::Number(ttl.into());
        }
        self.rpc.call("tenzro_linkWalletForAuth", params).await
    }

    /// Revoke a single JWT by its `jti` claim. The token is added to the
    /// engine's revocation set and any subsequent validation fails.
    ///
    /// `did_envelope` is the hex envelope proving control of the token's
    /// bearer DID **or** of the controller DID that authorized it, bound to
    /// method `tenzro_revokeJwt` with the `jti` bytes as the params hash. A
    /// `jti` travels in every audit row, so it is an identifier, not a
    /// credential.
    pub async fn revoke_jwt(
        &self,
        jti: &str,
        did_envelope: &str,
        reason: Option<&str>,
    ) -> SdkResult<RevokeResponse> {
        let params = serde_json::json!({
            "jti": jti,
            "did_envelope": did_envelope,
            "reason": reason.unwrap_or("revoked via SDK"),
        });
        self.rpc.call("tenzro_revokeJwt", params).await
    }

    /// Revoke an entire identity by DID. Every JWT minted under this DID
    /// (and every descendant DID in the act-chain) is invalidated
    /// transitively, and the TDIP revocation is gossiped to peer registries.
    ///
    /// Requires **both** the operator admin token on the transport and a
    /// `did_envelope` from the DID itself or, for a machine, its controller —
    /// bound to method `tenzro_revokeDid` with the DID string as the params
    /// hash.
    pub async fn revoke_did(
        &self,
        did: &str,
        did_envelope: &str,
        reason: Option<&str>,
    ) -> SdkResult<RevokeResponse> {
        let params = serde_json::json!({
            "did": did,
            "did_envelope": did_envelope,
            "reason": reason.unwrap_or("revoked via SDK"),
        });
        self.rpc.call("tenzro_revokeDid", params).await
    }

    /// TDIP/GDPR Article 17 right-to-erasure. Hard-deletes a previously
    /// revoked identity from the registry and persistent storage.
    ///
    /// The identity MUST already be `Revoked` — call [`revoke_did`] first,
    /// allow the cascading revocation broadcaster to propagate, and then
    /// call this. Distinct from [`revoke_did`] which is a logical delete.
    ///
    /// Returns the erased DID and confirmation status.
    pub async fn forget_identity(&self, did: &str) -> SdkResult<serde_json::Value> {
        let params = serde_json::json!({ "did": did });
        self.rpc.call("tenzro_forgetIdentity", params).await
    }

    /// List approvals in `Pending` status for the given approver DID.
    /// Returns the records the approver should review and decide on.
    pub async fn list_pending_approvals(&self, approver_did: &str) -> SdkResult<PendingApprovals> {
        let params = serde_json::json!({ "approver_did": approver_did });
        self.rpc.call("tenzro_listPendingApprovals", params).await
    }

    /// Decide a pending approval — either `"approved"` or `"denied"`. Only
    /// the recorded approver DID may decide; mismatched approvers are
    /// rejected with JSON-RPC error code `-32001` (forbidden).
    ///
    /// `deny_reason` is recorded on a denial and returned to the requesting
    /// agent when it retries, so the agent can act on why it was refused.
    /// It is ignored for an approval.
    pub async fn decide_approval(
        &self,
        approval_id: &str,
        decision: &str,
        approver_did: &str,
        deny_reason: Option<&str>,
    ) -> SdkResult<ApprovalDecision> {
        let mut params = serde_json::json!({
            "approval_id": approval_id,
            "decision": decision,
            "approver_did": approver_did,
        });
        if let Some(reason) = deny_reason {
            params["deny_reason"] = serde_json::Value::String(reason.to_string());
        }
        self.rpc.call("tenzro_decideApproval", params).await
    }

    /// Fetch a single approval record by id. The engine lazy-transitions
    /// an expired `Pending` record to `Expired` on this read path, so a
    /// returned `Pending` record is guaranteed to still be live.
    /// Returns JSON-RPC `-32000` if the id is unknown.
    pub async fn get_approval(&self, approval_id: &str) -> SdkResult<ApprovalRecord> {
        let params = serde_json::json!({ "approval_id": approval_id });
        self.rpc.call("tenzro_getApproval", params).await
    }

    /// **RFC 8693 OAuth 2.0 Token Exchange.** Exchange a parent JWT for a
    /// narrower child JWT bound to a different DPoP key, with a strictly
    /// subset of the parent's RAR grants and AAP capabilities. The child
    /// token's `controller_did` is set to the parent's `sub`, extending
    /// the act-chain by one hop.
    ///
    /// Subset enforcement is performed by the AS — `requested_rar` and
    /// `requested_aap_capabilities` must be a strict subset of what the
    /// parent already holds. Anything outside the parent's authority is
    /// rejected with JSON-RPC error code `-32002`.
    ///
    /// # Arguments
    ///
    /// * `subject_token` — the parent JWT (validated for signature, exp,
    ///   and revocation by the AS).
    /// * `child_bearer_did` — DID that will be the `sub` of the child JWT.
    /// * `child_dpop_jkt` — RFC 7638 JWK thumbprint of the child holder's
    ///   Ed25519 public key. The child token will be DPoP-bound to it.
    /// * `requested_rar` — typed scope envelope (RFC 9396) the child should
    ///   carry. Must be a subset of the parent's `authorization_details`.
    /// * `requested_aap_capabilities` — AAP `aap_capabilities` claim list.
    ///   Must be a subset of the parent's capabilities.
    /// * `requested_ttl_secs` — optional override; clamped to the engine's
    ///   `max_ttl_secs` and parent's remaining lifetime.
    pub async fn exchange_token(
        &self,
        subject_token: &str,
        child_bearer_did: &str,
        child_dpop_jkt: &str,
        requested_rar: serde_json::Value,
        requested_aap_capabilities: Vec<serde_json::Value>,
        requested_ttl_secs: Option<u64>,
    ) -> SdkResult<TokenExchangeResult> {
        let mut params = serde_json::json!({
            "subject_token": subject_token,
            "child_bearer_did": child_bearer_did,
            "child_dpop_jkt": child_dpop_jkt,
            "requested_rar": requested_rar,
            "requested_aap_capabilities": requested_aap_capabilities,
        });
        if let Some(ttl) = requested_ttl_secs {
            params["requested_ttl_secs"] = serde_json::Value::Number(ttl.into());
        }
        self.rpc.call("tenzro_exchangeToken", params).await
    }

    /// **RFC 7662 OAuth 2.0 Token Introspection.** Ask the AS whether a
    /// token is currently active and, if so, return its full claim set
    /// (RAR, AAP, cnf, controller_did, etc.). Per RFC 7662 §2.2 a failed
    /// validation returns `{"active": false}` with no other fields — the
    /// AS deliberately does not leak why the token is inactive.
    ///
    /// Use this from a downstream resource server that wants to validate
    /// a bearer token without re-implementing JWT signature checking.
    pub async fn introspect_token(&self, token: &str) -> SdkResult<IntrospectionResult> {
        let params = serde_json::json!({ "token": token });
        self.rpc.call("tenzro_introspectToken", params).await
    }

    /// **RFC 8414 / RFC 9728 OAuth Authorization Server / Protected
    /// Resource Metadata.** Returns the same metadata document the AS
    /// publishes at `GET /.well-known/openid-configuration`. Useful for
    /// JSON-RPC-only clients (CLI, agents) that don't want to also speak
    /// HTTP discovery.
    pub async fn oauth_discovery(&self) -> SdkResult<OAuthDiscovery> {
        self.rpc
            .call("tenzro_oauthDiscovery", serde_json::Value::Null)
            .await
    }
}

/// One of the three onboarding RPCs (or `link_wallet_for_auth`) returns
/// this session bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardSession {
    /// Provisioned TDIP identity record.
    pub identity: serde_json::Value,
    /// Provisioned MPC wallet record (id + address).
    pub wallet: serde_json::Value,
    /// OAuth 2.1 access token (HS256 JWT, optionally DPoP-bound). Send as
    /// `Authorization: Bearer <token>` on subsequent privileged calls.
    /// When DPoP-bound, also send a fresh `DPoP: <proof>` header.
    pub access_token: String,
    /// Always `"Bearer"` (RFC 6750 token type, even though DPoP-bound).
    #[serde(default)]
    pub token_type: String,
    /// Access-token lifetime in seconds (default 3600).
    #[serde(default)]
    pub expires_in: u64,
    /// Long-lived refresh token (opaque UUID, 30-day TTL). Exchange via
    /// [`AuthClient::refresh_token`] when the access token expires. Treat
    /// as a secret — leakage allows minting access tokens until revocation.
    #[serde(default)]
    pub refresh_token: String,
    /// Refresh-token lifetime in seconds (default 30 days).
    #[serde(default)]
    pub refresh_token_expires_in: u64,
    /// `true` iff the access token requires a DPoP proof on every call.
    #[serde(default)]
    pub dpop_bound: bool,
    /// RFC 9396 Rich Authorization Request payload echoed back, describing
    /// the act-chain and capabilities the token is authorized for.
    #[serde(default)]
    pub authorization_details: serde_json::Value,
}

/// Result of [`AuthClient::refresh_token`]. The refresh token is **not**
/// rotated in V1 — only the access token changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshedToken {
    /// New access-token JWT.
    pub access_token: String,
    /// Always `"Bearer"`.
    #[serde(default)]
    pub token_type: String,
    /// Access-token lifetime in seconds.
    #[serde(default)]
    pub expires_in: u64,
    /// `true` iff the new access token is DPoP-bound (i.e., the request
    /// supplied `dpop_jkt` and the engine encoded a `cnf.jkt` claim).
    #[serde(default)]
    pub dpop_bound: bool,
}

/// Result of `revoke_jwt` / `revoke_did`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevokeResponse {
    /// Engine status string — typically `"revoked"`.
    #[serde(default)]
    pub status: String,
    /// Number of JTIs invalidated by this call (>1 indicates cascade).
    #[serde(default)]
    pub affected_jti_count: u64,
}

/// Result of `list_pending_approvals`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingApprovals {
    /// Number of pending records returned.
    #[serde(default)]
    pub count: u64,
    /// The records themselves — opaque JSON to keep the SDK decoupled
    /// from `tenzro-auth` storage internals.
    #[serde(default)]
    pub pending: Vec<serde_json::Value>,
}

/// Result of `decide_approval`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalDecision {
    /// New status — `"Approved"` or `"Denied"`.
    #[serde(default)]
    pub status: String,
    /// Echo of the approval id.
    #[serde(default)]
    pub approval_id: String,
}

/// Result of `get_approval` — a single approval record. Matches the
/// wire shape produced by `approval_to_json` in `tenzro-node`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRecord {
    /// Engine-assigned unique identifier for this approval.
    #[serde(default)]
    pub approval_id: String,
    /// DID that initiated the request and is waiting on a decision.
    #[serde(default)]
    pub requester_did: String,
    /// DID that must approve or deny the request.
    #[serde(default)]
    pub approver_did: String,
    /// Creation time (Unix epoch, ms).
    #[serde(default)]
    pub created_at_ms: u64,
    /// Hard expiry — past this point the engine lazy-transitions the
    /// record to `Expired` on the next read.
    #[serde(default)]
    pub expires_at_ms: u64,
    /// Lifecycle state as a debug-printed enum string
    /// (`"Pending"` / `"Approved"` / `"Denied"` / `"Expired"`).
    #[serde(default)]
    pub status: String,
    /// Decision timestamp (Unix epoch, ms). `None` while still pending.
    #[serde(default)]
    pub decided_at_ms: Option<u64>,
    /// Approver's explanation for a denial, surfaced to the requesting
    /// agent when it retries so it can act on the reason.
    #[serde(default)]
    pub deny_reason: Option<String>,
    /// Short human-readable summary of the request.
    #[serde(default)]
    pub summary: String,
    /// Action identifier (free-form, e.g. `"wallet.transfer"`).
    #[serde(default)]
    pub action: String,
}

/// Result of [`AuthClient::exchange_token`] — the issued child JWT and
/// its delegation envelope per RFC 8693 §2.2.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenExchangeResult {
    /// The newly-issued child JWT (HS256, DPoP-bound to `child_dpop_jkt`).
    pub access_token: String,
    /// Lifetime of the child token in seconds.
    pub expires_in: u64,
    /// Always `"DPoP"` — child tokens are always DPoP-bound (RFC 9449).
    pub token_type: String,
    /// Always `"urn:ietf:params:oauth:token-type:jwt"` — the format of
    /// the issued token (RFC 8693 §2.2).
    pub issued_token_type: String,
    /// Echo of the delegation envelope: `{ controller_did, depth, … }`.
    /// The exact shape is defined by `tenzro_auth::TokenExchangeOutcome`
    /// — kept as opaque JSON in the SDK to avoid recapitulating every
    /// AAP claim type.
    pub delegation: serde_json::Value,
}

/// Result of [`AuthClient::introspect_token`] — the RFC 7662 §2.2
/// introspection response. When `active` is `false`, all other fields
/// are absent (the AS does not leak why the token is inactive).
///
/// The full claim set (RAR `authorization_details`, AAP `aap_*` claims,
/// `cnf`, `controller_did`, etc.) is returned as opaque JSON to keep
/// the SDK decoupled from `tenzro-auth` internals — callers that need
/// typed access can deserialize the `claims` map themselves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntrospectionResult {
    /// `true` iff the token validates and its controller chain is not
    /// revoked.
    pub active: bool,
    /// Full claim set when active; empty when inactive. Includes
    /// `sub`, `iss`, `aud`, `iat`, `nbf`, `exp`, `jti`, `cnf`,
    /// `controller_did`, `authorization_details`, and any present
    /// `aap_*` claims.
    #[serde(flatten)]
    pub claims: serde_json::Map<String, serde_json::Value>,
}

/// Result of [`AuthClient::oauth_discovery`] — the OAuth 2.0
/// authorization-server metadata document (RFC 8414) augmented with
/// the AAP-specific extensions.
///
/// Mirrors the document published at
/// `GET /.well-known/openid-configuration` on the AS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthDiscovery {
    /// Issuer DID — typically `did:tenzro:node:<node_id>`.
    pub issuer: String,
    /// `POST` endpoint for authorization-code, refresh-token, and
    /// token-exchange grants.
    pub token_endpoint: String,
    /// `POST` endpoint for RFC 7662 token introspection.
    pub introspection_endpoint: String,
    /// `POST` endpoint for RFC 7009 token revocation.
    pub revocation_endpoint: String,
    /// All grant types the AS accepts. Includes
    /// `urn:ietf:params:oauth:grant-type:token-exchange`,
    /// `authorization_code`, and `refresh_token`.
    pub grant_types_supported: Vec<String>,
    /// Authentication methods at the token endpoint
    /// (`"none"` for public clients, `"private_key_jwt"`).
    pub token_endpoint_auth_methods_supported: Vec<String>,
    /// Authorization-code response types — currently `["code"]`.
    pub response_types_supported: Vec<String>,
    /// DPoP signing algorithms accepted on proofs — currently
    /// `["EdDSA"]` (Ed25519 per RFC 8037).
    pub dpop_signing_alg_values_supported: Vec<String>,
    /// RFC 9396 RAR `type` values the AS recognises:
    /// `transfer`, `create_escrow`, `discharge_escrow`, `inference`,
    /// `stake`, `vote`, `contract`, `register_identity`,
    /// `resource_invocation`.
    pub authorization_details_types_supported: Vec<String>,
    /// AAP claim names the AS issues — `aap_agent`, `aap_task`,
    /// `aap_capabilities`, `aap_oversight`, `aap_delegation`,
    /// `aap_context`, `aap_audit`.
    pub aap_claims_supported: Vec<String>,
}
