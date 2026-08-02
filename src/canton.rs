//! Canton/DAML SDK for Tenzro Network
//!
//! This module provides Canton synchronizer domain and DAML contract interaction
//! functionality, including domain listing, contract queries, and command submission.
//!
//! Uses the Canton 3.5+ JSON Ledger API v2 endpoints:
//! - Commands: `POST /v2/commands/submit-and-wait-for-transaction`
//! - Active contracts: `POST /v2/state/active-contracts` (with `identifierFilter`)
//! - Events: `POST /v2/events/events-by-contract-id`

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Canton client for Canton/DAML operations
///
/// # Example
///
/// ```no_run
/// # use tenzro_sdk::{TenzroClient, config::SdkConfig};
/// # #[tokio::main]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let config = SdkConfig::testnet();
/// # let client = TenzroClient::connect(config).await?;
/// let canton = client.canton();
///
/// // List available Canton synchronizer domains
/// let domains = canton.list_domains().await?;
/// for domain in &domains.domains {
///     println!("Domain: {} ({})", domain.id, domain.name);
/// }
///
/// // Pin calls to one Canton network when the key authorizes several.
/// let mainnet = client.canton().on_network("mainnet");
/// let health = mainnet.health().await?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct CantonClient {
    rpc: Arc<RpcClient>,
    network: Option<String>,
}

impl CantonClient {
    /// Creates a new Canton client
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc, network: None }
    }

    /// Pins every call on the returned client to one Canton network —
    /// `"devnet"` or `"mainnet"`.
    ///
    /// Only needed when the presenting API key authorizes more than one
    /// network: the node resolves a single-network key on its own, and
    /// refuses a multi-network key that names none. Naming a network the
    /// key does not authorize is refused with `-32004`.
    pub fn on_network(&self, network: impl Into<String>) -> Self {
        Self {
            rpc: self.rpc.clone(),
            network: Some(network.into()),
        }
    }

    /// Dispatches a Canton RPC, injecting the pinned `canton_network`
    /// when one is set. Every method in this module routes through here
    /// so network selection cannot be missed on a newly added method.
    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        mut params: serde_json::Value,
    ) -> SdkResult<T> {
        if let Some(net) = &self.network
            && let serde_json::Value::Object(obj) = &mut params
        {
            obj.insert(
                "canton_network".to_string(),
                serde_json::Value::String(net.clone()),
            );
        }
        self.rpc.call(method, params).await
    }

    /// Lists configured Canton synchronizer domains on this node
    ///
    /// Returns the `{enabled, domains}` envelope from the node. When Canton is
    /// not enabled the call still succeeds with `enabled: false` and an empty
    /// `domains` array — callers should check `enabled` before proceeding.
    pub async fn list_domains(&self) -> SdkResult<CantonDomainList> {
        self.call("tenzro_listCantonDomains", serde_json::json!({}))
            .await
    }

    /// Queries active DAML contracts on the shared Canton domain.
    ///
    /// The Canton v2 active-contracts endpoint requires at least one template
    /// id. Pass either a single `template_id` or a list via the
    /// [`DamlContractsQuery`] builder. The optional `query` object is applied
    /// client-side against `createArguments` as a structural filter.
    pub async fn list_contracts(
        &self,
        query: DamlContractsQuery,
    ) -> SdkResult<DamlContractsResponse> {
        let mut params = serde_json::Map::new();
        if !query.template_ids.is_empty() {
            params.insert(
                "template_ids".to_string(),
                serde_json::json!(query.template_ids),
            );
        }
        if let Some(filter) = query.query {
            params.insert("query".to_string(), filter);
        }
        self.call(
            "tenzro_listDamlContracts",
            serde_json::Value::Object(params),
        )
        .await
    }

    /// Submits a DAML `create` command on the configured Canton domain.
    ///
    /// `act_as` overrides the party the command is submitted as. When
    /// `None`, the node resolves the party from the calling API key's
    /// bound `canton_user_id` (`primaryParty`). Pass `Some(party)` to
    /// pin the command to a specific party — the node verifies the
    /// caller is authorized on that party before forwarding.
    ///
    /// The node mediates the call to the Canton participant; callers
    /// never handle the upstream credentials.
    pub async fn create_contract(
        &self,
        template_id: &str,
        create_arguments: serde_json::Value,
        act_as: Option<&str>,
    ) -> SdkResult<DamlCommandResult> {
        let mut params = serde_json::json!({
            "command_type": "create",
            "template_id": template_id,
            "create_arguments": create_arguments,
        });
        if let Some(party) = act_as {
            params["act_as"] = serde_json::Value::String(party.to_string());
        }
        self.call("tenzro_submitDamlCommand", params).await
    }

    /// Submits a DAML `exercise` command on an existing contract.
    ///
    /// `act_as` overrides the party the command is submitted as. See
    /// [`create_contract`](Self::create_contract) for the semantics.
    pub async fn exercise_choice(
        &self,
        template_id: &str,
        contract_id: &str,
        choice: &str,
        choice_argument: serde_json::Value,
        act_as: Option<&str>,
    ) -> SdkResult<DamlCommandResult> {
        let mut params = serde_json::json!({
            "command_type": "exercise",
            "template_id": template_id,
            "contract_id": contract_id,
            "choice": choice,
            "choice_argument": choice_argument,
        });
        if let Some(party) = act_as {
            params["act_as"] = serde_json::Value::String(party.to_string());
        }
        self.call("tenzro_submitDamlCommand", params).await
    }

    /// Submits a DAML `create` command bound to an AP2 mandate pair.
    ///
    /// The node validates `mandate.checkout` against
    /// `mandate.payment` with delegation enforcement on — the AP2
    /// cart invariants, the signer's TDIP `DelegationScope`, and the
    /// runtime spending policy all have to admit the amount before
    /// the DAML command reaches the participant. Canton's own
    /// `AuthService` is the second gate: the key's Canton user still
    /// needs `CanActAs` on the submitting party.
    ///
    /// Use this instead of [`create_contract`](Self::create_contract)
    /// when an autonomous agent is writing to Canton on a
    /// controller's authority, so the ledger write and the mandate
    /// that authorized it are recorded together.
    pub async fn create_contract_with_mandate(
        &self,
        mandate: &CantonMandate,
        template_id: &str,
        create_arguments: serde_json::Value,
        act_as: Option<&str>,
    ) -> SdkResult<MandateSubmitReceipt> {
        let mut params = serde_json::json!({
            "mandate": {
                "checkout": mandate.checkout,
                "payment": mandate.payment,
            },
            "command_type": "create",
            "template_id": template_id,
            "create_arguments": create_arguments,
        });
        if let Some(party) = act_as {
            params["act_as"] = serde_json::Value::String(party.to_string());
        }
        self.call("tenzro_canton_submitWithMandate", params).await
    }

    /// Submits a DAML `exercise` command bound to an AP2 mandate
    /// pair. See
    /// [`create_contract_with_mandate`](Self::create_contract_with_mandate)
    /// for the validation order.
    pub async fn exercise_choice_with_mandate(
        &self,
        mandate: &CantonMandate,
        template_id: &str,
        contract_id: &str,
        choice: &str,
        choice_argument: serde_json::Value,
        act_as: Option<&str>,
    ) -> SdkResult<MandateSubmitReceipt> {
        let mut params = serde_json::json!({
            "mandate": {
                "checkout": mandate.checkout,
                "payment": mandate.payment,
            },
            "command_type": "exercise",
            "template_id": template_id,
            "contract_id": contract_id,
            "choice": choice,
            "choice_argument": choice_argument,
        });
        if let Some(party) = act_as {
            params["act_as"] = serde_json::Value::String(party.to_string());
        }
        self.call("tenzro_canton_submitWithMandate", params).await
    }

    /// Allocate a new party on the participant via `POST /v2/parties`.
    ///
    /// Returns the participant's response containing the
    /// fully-qualified party id `<party_id_hint>::<participant-hash>`.
    /// The newly-allocated party has no `CanActAs` / `CanReadAs`
    /// grants on any user by default — follow up with
    /// [`grant_user_rights`] so the operator's OAuth user can submit
    /// DAML commands on behalf of the new party.
    pub async fn allocate_party(
        &self,
        party_id_hint: &str,
        display_name: Option<&str>,
    ) -> SdkResult<serde_json::Value> {
        let mut params = serde_json::Map::new();
        params.insert(
            "party_id_hint".into(),
            serde_json::Value::String(party_id_hint.to_string()),
        );
        if let Some(d) = display_name {
            params.insert(
                "display_name".into(),
                serde_json::Value::String(d.to_string()),
            );
        }
        self.call("tenzro_allocateParty", serde_json::Value::Object(params))
            .await
    }

    /// Grant `CanActAs` / `CanReadAs` rights on a party to a user
    /// (Canton 3.5+ User Management Service via
    /// `POST /v2/users/{userId}/rights`).
    ///
    /// Without these grants, the calling user cannot submit DAML
    /// commands on behalf of a newly-allocated party. Pass
    /// `user_id = None` to grant to the calling principal's own
    /// Canton user. For users under a non-default
    /// IdentityProviderConfig (Stage 2 tenants), pass
    /// `identity_provider_id` — Canton otherwise resolves the user in
    /// the default IDP and returns 403.
    pub async fn grant_user_rights(
        &self,
        user_id: Option<&str>,
        party: &str,
        can_act_as: bool,
        can_read_as: bool,
        identity_provider_id: Option<&str>,
    ) -> SdkResult<serde_json::Value> {
        let mut params = serde_json::Map::new();
        if let Some(u) = user_id {
            params.insert("user_id".into(), serde_json::Value::String(u.to_string()));
        }
        params.insert("party".into(), serde_json::Value::String(party.to_string()));
        params.insert("can_act_as".into(), serde_json::Value::Bool(can_act_as));
        params.insert("can_read_as".into(), serde_json::Value::Bool(can_read_as));
        if let Some(idp) = identity_provider_id {
            params.insert(
                "identity_provider_id".into(),
                serde_json::Value::String(idp.to_string()),
            );
        }
        self.call(
            "tenzro_canton_grantUserRights",
            serde_json::Value::Object(params),
        )
        .await
    }

    /// List the rights granted to a Canton user
    /// (`GET /v2/users/{userId}/rights`). Pass `None` to list rights
    /// for the OAuth principal's own user.
    pub async fn list_user_rights(&self, user_id: Option<&str>) -> SdkResult<serde_json::Value> {
        let params = match user_id {
            Some(u) => serde_json::json!({ "user_id": u }),
            None => serde_json::json!({}),
        };
        self.call("tenzro_canton_listUserRights", params).await
    }

    /// Subject self-read: returns the Canton call aggregates for the
    /// API key presented by this RPC client. Counters are maintained
    /// server-side in RocksDB (`CF_CANTON_ANALYTICS`) — every
    /// canton-scoped call increments `calls_total` (or
    /// `errors_total`) plus the corresponding per-method bucket.
    /// Lets a tenant answer "how many DAML transactions have I
    /// submitted, and which methods am I hitting?" without operator
    /// help.
    pub async fn get_my_analytics(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_getMyAnalytics", serde_json::json!({}))
            .await
    }

    /// Operator admin-read: returns every per-tenant aggregate.
    /// Gated behind the operator admin token (`X-Tenzro-Admin-Token`)
    /// at the node — non-admin callers see `-32001`. Optional
    /// `key_id` filter narrows to a single tenant.
    pub async fn list_api_key_analytics(
        &self,
        key_id: Option<&str>,
    ) -> SdkResult<serde_json::Value> {
        let params = match key_id {
            Some(k) => serde_json::json!({ "key_id": k }),
            None => serde_json::json!({}),
        };
        self.call("tenzro_canton_listApiKeyAnalytics", params).await
    }

    /// Operator admin-read: collapses the per-tenant aggregates into
    /// buckets. `group_by` accepts `"subject"` (the default — labels
    /// buckets with the API key's subject) or `"key_id"` (labels with
    /// the raw key id). Admin-token-gated at the node; non-admin
    /// callers see `-32001`.
    pub async fn aggregate_analytics(
        &self,
        group_by: Option<&str>,
    ) -> SdkResult<AggregateAnalytics> {
        let params = match group_by {
            Some(g) => serde_json::json!({ "group_by": g }),
            None => serde_json::json!({}),
        };
        self.call("tenzro_canton_aggregateAnalytics", params).await
    }

    // ── Canton 3.5+ JSON Ledger API extension methods ──

    /// Upload a DAR (DAML Archive) to the participant via
    /// `POST /v2/packages`. `dar_bytes` is the raw DAR file bytes; the
    /// node base64-encodes them on the way out.
    pub async fn upload_dar(&self, dar_bytes: &[u8]) -> SdkResult<serde_json::Value> {
        use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
        let b64 = B64.encode(dar_bytes);
        self.call(
            "tenzro_canton_uploadDar",
            serde_json::json!({ "dar_content_base64": b64 }),
        )
        .await
    }

    /// List every party known to the participant. Note: on the Tenzro
    /// DevNet the `daml_ledger_api` scope may not grant read access to
    /// the party registry; expect `{"partyDetails":[]}` in that case.
    pub async fn list_parties(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_listParties", serde_json::json!({}))
            .await
    }

    /// Combined health probe: `/livez`, `/readyz`, `/v2/version`.
    /// Returns `{alive, ready, ready_detail, version}` where `version`
    /// carries Canton CIP feature flags when reachable.
    pub async fn health(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_health", serde_json::json!({}))
            .await
    }

    /// Returns participant version + CIP feature flags via
    /// `GET /v2/version`.
    pub async fn version(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_version", serde_json::json!({}))
            .await
    }

    /// Fetch a Canton transaction tree by update id (hex string).
    pub async fn get_transaction(&self, update_id: &str) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_canton_getTransaction",
            serde_json::json!({ "update_id": update_id }),
        )
        .await
    }

    /// List every DAML package installed on the participant.
    pub async fn list_packages(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_listPackages", serde_json::json!({}))
            .await
    }

    /// Returns the Canton Coin (CIP-56) balance for the participant's
    /// party by summing every `Splice.Amulet:Amulet` contract the
    /// party is a stakeholder on.
    pub async fn canton_coin_balance(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_coinBalance", serde_json::json!({}))
            .await
    }

    /// Returns the participant's Canton fee schedule sourced from the
    /// latest `Splice.AmuletRules:AmuletRules` contract.
    pub async fn fee_schedule(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_feeSchedule", serde_json::json!({}))
            .await
    }

    /// Returns the synchronizers the participant's party is currently
    /// connected to.
    pub async fn connected_synchronizers(&self) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_canton_connectedSynchronizers",
            serde_json::json!({}),
        )
        .await
    }

    /// Returns the Canton user record for the calling principal via
    /// CIP-26 User Management.
    pub async fn get_my_user(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_getMyUser", serde_json::json!({}))
            .await
    }

    /// Watch active contracts for a specific party
    /// (`tenzro_canton_watchParty`).
    ///
    /// The presenting API key must (a) carry a `canton_user_id`
    /// binding and (b) be authorized for `party`. Either the party
    /// matches the key's resolved `primaryParty`, or the party is on
    /// the key's `can_read_as_parties` / `can_act_as_parties`
    /// agent-delegation whitelist. Anything else returns `-32004`.
    ///
    /// Used by autonomous agents that need to subscribe to a specific
    /// counterparty party they have been granted read access on,
    /// rather than reading their own primary party.
    pub async fn watch_party(
        &self,
        party: &str,
        template_ids: &[&str],
    ) -> SdkResult<WatchPartySnapshot> {
        self.call(
            "tenzro_canton_watchParty",
            serde_json::json!({
                "party": party,
                "template_ids": template_ids,
            }),
        )
        .await
    }

    /// Operator-only: register a per-tenant Canton
    /// IdentityProviderConfig (Stage 2.b). Admin-token-gated at the
    /// node — non-admin callers see `-32001`.
    ///
    /// `issuer_url`, `jwks_url`, `audience` come from the tenant's
    /// own OAuth issuer; subsequent `tenzro_createApiKey` calls
    /// against this IDP route the tenant's JWTs through their own
    /// upstream while staying isolated from the operator's IDP.
    pub async fn create_idp(
        &self,
        identity_provider_id: &str,
        issuer_url: &str,
        jwks_url: &str,
        audience: &str,
    ) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_canton_createIdp",
            serde_json::json!({
                "identity_provider_id": identity_provider_id,
                "issuer_url": issuer_url,
                "jwks_url": jwks_url,
                "audience": audience,
            }),
        )
        .await
    }

    /// Operator-only: list every Canton IdentityProviderConfig the
    /// participant is configured against (Stage 2.b roster).
    /// Admin-token-gated.
    pub async fn list_idps(&self) -> SdkResult<serde_json::Value> {
        self.call("tenzro_canton_listIdps", serde_json::json!({}))
            .await
    }

    /// Operator-only: delete a Canton IdentityProviderConfig. The
    /// tenant whose IDP is being deleted must already be revoked or
    /// migrated — Canton refuses to delete an IDP that has live
    /// users. Admin-token-gated.
    pub async fn delete_idp(&self, identity_provider_id: &str) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_canton_deleteIdp",
            serde_json::json!({
                "identity_provider_id": identity_provider_id,
            }),
        )
        .await
    }

    /// Operator-only: mirror a Tenzro workflow into a Canton
    /// synchronizer as a `Tenzro.Workflow:WorkflowAnchor` contract.
    /// The contract owner is the operator's participant-default
    /// party — the mirrored payload is internal node state, so this
    /// surface is admin-token-gated at the node.
    pub async fn mirror_workflow_to_canton(
        &self,
        workflow_id: &str,
        synchronizer_id: &str,
    ) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_mirrorWorkflowToCanton",
            serde_json::json!({
                "workflow_id": workflow_id,
                "synchronizer_id": synchronizer_id,
            }),
        )
        .await
    }

    /// Operator-only: mirror an Obligation under an already-mirrored
    /// workflow as a `Tenzro.Workflow:ObligationAnchor` contract.
    /// `parent_contract_id` is the WorkflowAnchor created by
    /// `mirror_workflow_to_canton`. Admin-token-gated.
    pub async fn mirror_obligation_to_canton(
        &self,
        obligation_id: &str,
        parent_contract_id: &str,
    ) -> SdkResult<serde_json::Value> {
        self.call(
            "tenzro_mirrorObligationToCanton",
            serde_json::json!({
                "obligation_id": obligation_id,
                "parent_contract_id": parent_contract_id,
            }),
        )
        .await
    }
}

/// Response envelope for `tenzro_listCantonDomains`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CantonDomainList {
    /// Whether Canton/DAML is enabled on this node
    #[serde(default)]
    pub enabled: bool,
    /// Configured synchronizer domains
    #[serde(default)]
    pub domains: Vec<CantonDomain>,
    /// Optional human-readable status message (present when `enabled` is false)
    #[serde(default)]
    pub message: Option<String>,
}

/// A Canton synchronizer domain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CantonDomain {
    /// Synchronizer / domain identifier
    #[serde(default)]
    pub id: String,
    /// Human-readable domain name
    #[serde(default)]
    pub name: String,
    /// Native settlement token for this domain
    #[serde(default)]
    pub native_token: String,
    /// Expected finality time in seconds
    #[serde(default)]
    pub finality_time_secs: u64,
}

/// Query parameters for [`CantonClient::list_contracts`]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DamlContractsQuery {
    /// One or more DAML template ids (required — at least one)
    pub template_ids: Vec<String>,
    /// Optional structural filter applied against `createArguments`
    pub query: Option<serde_json::Value>,
}

impl DamlContractsQuery {
    /// Build a query for a single template id
    pub fn for_template(template_id: impl Into<String>) -> Self {
        Self {
            template_ids: vec![template_id.into()],
            query: None,
        }
    }

    /// Build a query for multiple template ids
    pub fn for_templates(template_ids: impl IntoIterator<Item = String>) -> Self {
        Self {
            template_ids: template_ids.into_iter().collect(),
            query: None,
        }
    }

    /// Attach a structural filter
    pub fn with_query(mut self, query: serde_json::Value) -> Self {
        self.query = Some(query);
        self
    }
}

/// Response envelope for `tenzro_listDamlContracts`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamlContractsResponse {
    /// Active contracts matching the query
    #[serde(default)]
    pub contracts: Vec<DamlContract>,
    /// Template ids that were queried (echoed for traceability)
    #[serde(default)]
    pub template_ids: Vec<String>,
    /// Structural filter that was applied (echoed for traceability)
    #[serde(default)]
    pub query: serde_json::Value,
}

/// A DAML contract on a Canton domain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamlContract {
    /// Contract ID
    #[serde(default)]
    pub contract_id: String,
    /// DAML template ID (e.g., "Tenzro.Workflow:WorkflowAnchor")
    #[serde(default)]
    pub template_id: String,
    /// Contract payload (create arguments)
    #[serde(default)]
    pub payload: serde_json::Value,
}

/// Result from submitting a DAML command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamlCommandResult {
    /// "create" or "exercise"
    #[serde(default)]
    pub command_type: String,
    /// DAML template ID the command was submitted against
    #[serde(default)]
    pub template_id: String,
    /// Created contract ID (for create commands)
    #[serde(default)]
    pub contract_id: Option<String>,
    /// Contract payload returned by the participant (for create commands)
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
    /// Choice name (for exercise commands)
    #[serde(default)]
    pub choice: Option<String>,
    /// Exercise result (for exercise commands)
    #[serde(default)]
    pub exercise_result: Option<serde_json::Value>,
    /// Ledger events produced by the command (for exercise commands)
    #[serde(default)]
    pub events: Option<serde_json::Value>,
}

/// AP2 mandate pair authorizing a Canton write.
///
/// Both halves are verifiable digital credentials: `checkout` is the
/// cart mandate the controller signed, `payment` is the payment
/// mandate the agent signed against it. The node cross-checks them
/// before touching the participant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CantonMandate {
    /// Signed cart mandate (AP2 `checkout_vdc`)
    pub checkout: serde_json::Value,
    /// Signed payment mandate (AP2 `payment_vdc`)
    pub payment: serde_json::Value,
}

/// Result from a mandate-bound DAML submission: the AP2 validation
/// receipt paired with the ledger outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MandateSubmitReceipt {
    /// Mandate validation receipt (signer DIDs, amount, policy verdict)
    #[serde(default)]
    pub ap2_receipt: serde_json::Value,
    /// Ledger result for the submitted DAML command
    pub canton_receipt: DamlCommandResult,
}

/// Active-contracts snapshot for a single party, as returned by
/// [`CantonClient::watch_party`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchPartySnapshot {
    /// Fully-qualified party the snapshot was taken for
    #[serde(default)]
    pub party: String,
    /// Template ids the snapshot was filtered to
    #[serde(default)]
    pub template_ids: Vec<String>,
    /// Contracts active at the participant's current ledger offset
    #[serde(default)]
    pub active_contracts: serde_json::Value,
    /// Number of contracts in `active_contracts`
    #[serde(default)]
    pub count: usize,
}

/// Per-tenant Canton call counters collapsed into buckets, as returned
/// by [`CantonClient::aggregate_analytics`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregateAnalytics {
    /// `"subject"` or `"key_id"` — what the bucket keys name
    #[serde(default)]
    pub group_by: String,
    /// One bucket per distinct key, sorted by `last_called_at` descending
    #[serde(default)]
    pub buckets: Vec<AnalyticsBucket>,
    /// Number of per-tenant rows that went into the buckets
    #[serde(default)]
    pub row_count: usize,
}

/// One bucket of [`AggregateAnalytics`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsBucket {
    /// Subject or key id, per the enclosing `group_by`
    #[serde(default)]
    pub key: String,
    /// Canton calls attributed to this bucket
    #[serde(default)]
    pub total_calls: u64,
    /// Unix millis of the most recent call in this bucket
    #[serde(default)]
    pub last_called_at: i64,
}
