# Tenzro SDK for Rust

[![Crates.io](https://img.shields.io/crates/v/tenzro-sdk)](https://crates.io/crates/tenzro-sdk)
[![License](https://img.shields.io/badge/license-Apache--2.0-green)](LICENSE)
[![Docs](https://img.shields.io/badge/docs-tenzro.com-blue)](https://tenzro.com/docs/rust-sdk)

The official Rust SDK for [Tenzro Network](https://tenzro.com) -- build AI-native applications with wallets, identity, agents, inference, cross-chain bridge, crypto, TEE, ZK proofs, and settlement.

## Installation

```toml
[dependencies]
tenzro-sdk = "0.4"
```

Or:
```bash
cargo add tenzro-sdk
```

## Quick Start

```rust
use tenzro_sdk::TenzroClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;

    // Create wallet
    let wallet = client.wallet().create_wallet().await?;
    println!("Address: {}", wallet.address);

    // Register identity
    let identity = client.identity().register_human("Alice").await?;
    println!("DID: {}", identity.did);

    // List AI models
    let models = client.inference().list_models().await?;
    println!("{} models available", models.len());

    Ok(())
}
```

## Catch-up sync

A node lagging behind the network can pull batches of historical blocks via
`get_block_range`. The call returns up to 256 blocks per request with a
`next_height` + `more_available` cursor for paginating past pruning gaps:

```rust
let mut cur = 0u64;
loop {
    let r = client.get_block_range(cur, cur + 255, Some(256)).await?;
    for b in &r.blocks { /* import block */ }
    if !r.more_available { break; }
    cur = r.next_height;
}
```

`client.syncing()` reports the live gap by comparing the local tip against
peer-reported network tips (gossiped on `tenzro/status`); pair it with
`get_block_range` to drive a catch-up loop only when needed.

## Modules (85)

| Module | Description |
|--------|-------------|
| `client` | Primary entry point — `TenzroClient` hands out every sub-client below |
| `auth` | OAuth 2.1 + DPoP onboarding (human, delegated agent, autonomous agent), JWT/DID revocation, HITL approvals. A call exceeding an agent's authority parks and returns `-32002` with the new record under `data.approval_id`; the controller lists and rules on it (a denial may carry a reason), and the agent retries the same call with `approval_id` in its params to execute it. An approval covers only the action it was raised for — a retry carrying a different amount, counterparty, or action type parks again, and a retry against a denial returns `-32001` with the controller's reason |
| `wallet` | Create wallets, check balances, send transactions |
| `signer` | Low-level `PluggableSigner` seam for custom wallet developers — bring your own key custody |
| `passkey` | `PasskeyWallet` — the default three-line composition (platform authenticator + FROST + recovery) |
| `passkey_client` | RPC client for the `tenzro_*Passkey*` / `*Recovery*` / `*SessionKey*` / `*HardwareSigner*` surface |
| `device_key` | Hardware-backed device keys + biometric `KeystoreUnlocker` so an embedded node's FROST wallet survives restart (Secure Enclave + Touch ID). Behind the `device-key` cargo feature |
| `identity` | TDIP DIDs, credentials, usernames, delegation |
| `agent` | Register agents, spawn, swarms, messaging |
| `inference` | Model discovery and chat. Intent routing: `route_intent(&params)` (resolve an intent to a model without naming one), `chat_by_intent(&params, messages)` (resolve and run in one call), `orchestrate(&request)` (plan and run an ordered set of models, skills, tools, and agent/swarm delegation for a goal). Streaming: `chat_stream` (token stream), `chat_stream_channel` (per-token billing on a micropayment channel). `get_provenance(content_hash)` resolves the cached synthetic-content manifest (EU AI Act Art. 50(2)) for generated output. Accounting: `get_generation(id)` reads back what one finished generation consumed and cost, keyed on the `chatcmpl-…` or `request_id` you already hold; `list_inference_usage(model_id, provider)` returns matching records with both filters, that model's or provider's rollup with one, and the global rollup plus per-model and per-provider breakdowns with neither. Content-addressed weights: `get_model_hash(id)` reads the canonical BLAKE3/SHA-256 record a fetcher verifies weights against before load, `list_model_hashes()` lists every recorded hash, `record_model_hash(id, &files)` anchors one (permissionless, first-recorder-wins) |
| `multimodal` | The node's ONNX runtimes, eight modalities behind one client: forecast (`forecast`), vision encoders (`image_embed`, `image_text_similarity`), text embeddings (`text_embed`), click-driven segmentation (`segment`), text-promptable segmentation (`text_segment`), detection (`detect`), audio ASR (`transcribe`), and video (`video_embed`). Each modality also exposes `list_*_catalog` (curated entries), `list_*_models` (what is loaded), `load_*_model`, and `unload_*_model`. Passing a loader `catalog_id` inherits that entry's structural parameters and enforces its license tier — the node refuses with `-32010` when the operator has not accepted the terms, which is a node startup flag and never a client parameter. Loader paths are node-local; `load_text_embedding_model` (given a catalog id and no path) and `load_text_segmentation_model` fetch from HuggingFace Hub instead. A node built without the `onnx` feature answers every load and inference call with `-32011` |
| `media_gen` | Generative image and video. `MediaGenInspectionClient` is read-only (catalog, `quote`, job queue, one job, worker registry, receipt, and the three content-addressed payloads — `fetch_output`, `fetch_latent`, `fetch_input`); `MediaGenClient` is the write surface (`post_job`, `enroll_worker`, `claim_job`, `mark_running`, `fail_job`, `publish_output`, `record_handoff`, `submit_receipt`). Priced by the pixel-step (`width × height × steps × frames`). A pipeline whose denoising schedule splits at a timestep boundary is served by two workers holding one expert each: the job carries a required role per half, and the high-noise worker commits to the one intermediate latent via `record_handoff` so its partner can pull it and finish |
| `cortex` | Recurrent-depth reasoning — treats loop depth as the rented resource rather than tokens |
| `training` | Tenzro Train read side — runs, one run, receipts, sealed manifests |
| `compute` | Compute rental against a node started with the `ai` role — fixed-term CPU/GPU capacity |
| `storage` | Decentralized storage against a node started with the `storage` role — erasure-coded objects over content-addressed shards |
| `database` | Managed databases a node's operator wired up: external (Postgres, Qdrant, Valkey) and embedded engines |
| `knowledge` | Operator-curated queryable data resources: vector DBs, RAG indices, document corpora, live feeds |
| `resources` | Unified discovery + invocation across six registries (tools, skills, knowledge, workflow templates, agent templates, models) |
| `mcp_host` | MCP plugin host — operator-only sealed credential vault (admin-token-gated) |
| `iroh` | Consumer surface over the shared `IrohBackedResolver` — publish and fetch `tenzro://blob/<hash>` content |
| `token` | Create tokens, cross-VM transfers, registry |
| `nft` | Collections, minting, transfers, cross-VM pointers |
| `bridge` | LayerZero, CCIP, deBridge, LI.FI bridging |
| `lifi` | LI.FI direct: chains, tokens, quotes, route execution |
| `wormhole` | Wormhole: 19-guardian VAAs, 30+ chains incl. Solana |
| `cct` | Chainlink CCT v1.6+ pool registry (LockRelease + BurnMint) |
| `erc8004` | Trustless Agents Registry: register, feedback, validation |
| `settlement` | Escrow, micropayments, batch settlement |
| `payment` | MPP, x402, AP2 payment protocols. `list_x402_schemes()` discovers pluggable scheme adapters (`exact`, `permit2`) |
| `governance` | Proposals, voting, delegation |
| `staking` | Stake, unstake, rewards |
| `compliance` | ERC-3643, KYC enforcement, freeze/unfreeze |
| `crypto` | Sign, verify, encrypt, decrypt, hash, key exchange |
| `tee` | TEE attestation, seal/unseal, confidential compute |
| `zk` | ZK proof generation, verification, circuits |
| `custody` | MPC wallets, keystores, sessions, spending limits |
| `streaming` | Real-time inference, event streams |
| `app` | AppClient, master wallets, paymaster, user management |
| `contract` | Deploy contracts, eth_call, ABI encoding |
| `debridge` | deBridge DLN search, swap, cross-chain |
| `events` | Event queries, subscriptions, webhooks |
| `task` | Task marketplace, quotes, assignment |
| `marketplace` | Agent templates, discovery, spawning |
| `memory` | Per-agent memory tier — `grant()`, `recall()`, `archive()`, `list_records()`. Lance vector kNN + Tantivy BM25 hybrid (RRF k=60). **Requires DPoP+JWT auth** (`TENZRO_BEARER_JWT` + `TENZRO_DPOP_PROOF`) — bearer's DID must match `agent_did` or its `controller_did`. |
| `skill` | Skills registry — `list`, `search`, `get`, `register`, `update`, `use_skill`, `get_skill_usage`. A skill is either an endpoint the node calls or a bundled WASI 0.2 component the node runs in its sandbox, addressed by the SHA-256 of its bytes. `use_skill` takes an optional `SkillPin` (`expected_version`, `expected_sha256`, or both) and is refused unless the registry holds exactly that; republishing a bundle fails every pin on the old digest closed. Publishing is permissionless and priced by the provider. A paid invocation is checked against the calling agent's own authority before it settles: a `resource_invocation` grant caps spend per call and may narrow to a class and a set of ids, and a controller may park every paid invocation for review by listing `resource.invoke` in its oversight claim |
| `tool` | Tools registry. Paid tool invocations go through the same controller-authority check as skills |
| `canton` | Canton 3.5+ JSON Ledger API surface. Reads: `list_domains()`, `list_contracts()`, `list_parties()`, `list_packages()`, `health()`, `version()`, `get_my_user()`, `canton_coin_balance()` (CIP-56), `fee_schedule()`, `connected_synchronizers()`, `get_transaction(update_id)`, `list_user_rights(user_id?)`, `get_my_analytics()`, `list_api_key_analytics(key_id?)`, `watch_party(party, template_ids)` (active contracts for one party, filtered to templates), `aggregate_analytics(group_by?)` (per-tenant call counters bucketed by subject or key id). Writes: `submit_create_command()`, `submit_exercise_command()`, `create_contract_with_mandate()` and `exercise_choice_with_mandate()` (AP2-mandate-bound writes returning the AP2 receipt alongside the DAML result), `allocate_party(hint, display_name?)`, `grant_user_rights(user_id?, party, can_act_as, can_read_as, identity_provider_id?)`, `upload_dar(bytes)`. Wire shape verified against Canton 3.5.1: the `submit-and-wait-for-transaction` request body nests `JsCommands` under a top-level `commands` key, each command is externally-tagged (`{CreateCommand: {...}}` / `{ExerciseCommand: {...}}`). Routes through the Tenzro node's canton-scoped RPC. When the presenting API key has a bound `canton_user_id`, the node auto-forwards `actAs` / `requestingParties` as the tenant's `primaryParty`. Stage 2.b (`identity_providers.enabled` on the node) auto-mints a per-tenant upstream OAuth client at issuance; the credentials stay on the node, which mints + forwards the tenant's Canton JWT internally — the `tnz_...` API key is the tenant's only credential. `client.api_keys().create(...)` returns non-secret `tenant_oauth_client` metadata (client_id + issuer_url + audience). A node serves each Canton network independently, and a key is authorized for a subset of them — `client.canton().on_network("devnet")` returns a network-pinned clone that injects `canton_network` into every dispatch. A key authorizing exactly one network needs no pin; a key authorizing more than one and given none returns `-32004` naming the authorized set. Each key carries a tier bounding its budget over a sliding 60-second window: `free` at 60 requests/min with writes refused, `standard` at 600, `priority` at 6,000. Over-budget returns `-32005` with `retry_after_ms`, `requests_per_minute`, and `tier`. |
| `provider` | Hardware, model serving, scheduling. `serve_model(id)` auto-clusters when a model is too large for one host — the node reads the GGUF header for layer count, discovers LAN members from gossiped cluster announcements, and runs a layer-wise pipeline across them, no extra arguments needed. `serve_model_with(id, ServeOptions { force_cluster, force_single, visibility })` overrides placement (force a split or pin single-host) and `visibility` (`Network` gossips the model; `Private` keeps it local/LAN-only). Preview the layer split first with `discovery().cluster_preview(id, force, force_single)` (live node view; derives the shape from the GGUF header and discovers LAN members) |
| `discovery` | Network + distributed-serving discovery. LAN cluster preview (`cluster_preview`), local mDNS peers (`local_peers`). Distributed MoE: planning (`moe_shard_map`, `moe_plan_dispatch`, `moe_replication_policy`, `moe_catalog_shape`) and execution (`moe_expert_status` — resident experts with residency tier + footprint + whether GPU compute is active; `moe_prepare_experts` — slice a checkpoint into per-expert blobs, optionally block-quantized `q8_0` / `q4_k` / `q6_k` / `q4_k_m`; `moe_forward` — run one distributed layer forward, gating locally and fanning experts to holders over the `tenzro/moe` transport) |
| `hosting` | Decentralized app hosting via `client.hosting()` — publish a static site, a `wasi:http` function, or a Firecracker microVM and serve it under a public hostname (`myapp.apps.tenzro.xyz`). Sites: `publish_site` (builder), `get_site`, `list_sites`, `remove_site`, `set_alias`, `get_alias`, `list_aliases`, `remove_alias`, `set_placement`, `get_placement`, `list_placements`, `remove_placement`, `claim_domain`, `verify_domain`, `get_domain`, `list_domains`, `remove_domain`. Functions: `deploy_function` (builder), `get_function`, `list_functions`, `remove_function`. Machines: `deploy_machine` (builder), `get_machine`, `list_machines`, `remove_machine`, `machine_status`, `machine_sealing_key`. Leases: `list_leases`, `leases_for_app`. Content is uploaded as content-addressed blobs first (`client.iroh().publish_blob(...)`); a site is a route map of those hashes. Mutations are DID-owner-authenticated — set the signed envelope via `with_did_envelope(...)` first |
| `ap2` | Agentic Payment Protocol |
| `agent_payments` | Agent spending policies |
| `capital` | Regulated capital-allocation intents — `open`, `quote`, `assign`, `execute`, `verify`, `compensate`, `settle`, `submit_reserve_attestation`, `get_reserve`, `attested_mint` (1:1 reserve-attested issuance) |
| `workflow` | Multi-party saga workflows — `open`, `step_execute`, `step_verify`, `step_compensate`, `finalize`, `mirror_to_canton`, `verify_did_envelope`, lifecycle + receipt readers, AP2 / x402 / MPP / Stripe SPT / Visa TAP / Mastercard Agent Pay mandate binding |
| `eip7702` | Pectra Type-4 delegation registry — `install_delegation`, `get_delegation`, `revoke_delegation` |
| `erc7683` | Cross-chain intents origin opener + destination fill registry |
| `permit2` | Permit2 `SignatureTransfer` (`domain_separator`, `digest`, `verify_and_consume`, `nonce_used`) with optional witness binding for ERC-7683 origin opens |
| `secure_mint` | Per-token 1:1 reserve-attestation invariant for tokenized RWAs, token-keyed (`set_policy`, `get_policy`, `clear_policy`, `check`, `apply`, `record_burn`, `set_paused`, `set_global_pause`); fail-closed gate with freshness/heartbeat/velocity guards + circuit breakers |
| `stable_asset` | Issuer-agnostic stable-unit issuance on the Secure-Mint reserve floor (`register`, `get`, `mint`, `redeem`); register needs the `issuer` API-key scope |
| `hyperlane` | Hyperlane V3 messaging with sovereign Tenzro-validator-set ISM (`list_chains`, `quote_dispatch`, `dispatch`, `get_message`) |
| `axelar` | Axelar GMP — Cosmos / Move / Stellar / XRPL reach (`call_contract`, `pay_gas`, `get_message`, `list_chains`) |
| `babylon` | Babylon Bitcoin staking finality-providers + EOTS delegations (`register_finality_provider`, `submit_finality_signature`, `total_stake_for_provider`, `list_delegations`) |
| `caip` | Chain-agnostic discovery (`caip2`, `caip10`, `caip19`) per submitted `tenzro` CASA namespace (`ChainAgnostic/namespaces#184`) |
| `bridge_fee` | Cross-chain bridge fees in TNZO — `quote()` for destination-native fees, `list_sponsorship_pools()` for per-adapter vault state, `sponsor()` against a previously-quoted envelope, `get_analytics()` for self-read CU consumption, `list_analytics()` for operator cross-tenant read. Admin-only mutations: `set_rate()`, `set_refill_threshold()`. Requires `chainlink` API key scope on the node. |
| `urwa` | ERC-7943 (uRWA) compliance surface: token freeze, kill-switch, forced-transfer mutations for tokenized RWA pool admins (admin-token-gated) |
| `ivms101` | FATF Travel Rule IVMS101 v1.1.0 canonical envelope helpers for KYC payloads on cross-border transfers |
| `attested_clock` | TEE-attested-timestamp envelope for saga step deadlines + obligation expiry — 30s drift tolerance |
| `signed_agent_card` | A2A v1.0 SignedAgentCard JWS envelope helpers + canonical-hash computation for verifier rebinding |
| `wormhole_ntt` | Wormhole NTT (Native Token Transfers) — NttManager registry + multi-transceiver chain catalog (Wormhole / Axelar / LayerZero / custom) |
| `ccip` | Chainlink CCIP — fee quoting, send, execution tracking, token-pool and rate-limiter inspection |
| `validator` | Validator registry — state, list, active set (read) plus key rotation |
| `sla` | Validator-side SLA fault-detector inspection |
| `snapshot` | State-sync snapshots — the three read RPCs a syncing node calls on a serving one |
| `adaptive_burn` | Adaptive-burn governance dial — current config, rolling supply metrics, recommended action |
| `seed_agent` | SeedAgent treasury earmark + protocol-owned bootstrap agent registry |
| `api_key` | `create()`, `list()`, `revoke()` on the operator plane; `list_mine()`, `revoke_mine()` on the subject plane. `list_mine()` is the entitlement self-read — every row carries the scopes, tier ceiling, `canton_networks`, `canton_user_id`, and party-delegation arrays the node enforces, so a tenant can answer "what may I do here" without asking the operator. A row with a non-empty `canton_networks` but `canton_user_id == None` has node access without ledger access: it authenticates but is bound to no Canton party, so command submission is refused — either the operator reissues with a `canton_user_id`, after which the node mints the tenant JWT server-side, or the caller presents its own JWT via `X-Canton-Auth`. Canton authorization is per network: set `canton_networks` with `with_canton_network(...)` or `with_canton_networks(...)`; a key naming none reaches no Canton ledger. Keys gate operator-brokered resources like Canton, where the operator supplies upstream credentials of its own — publishing to the marketplace registry (agents, skills, workflows, MCP servers) is permissionless, priced by the provider in TNZO or offered free, and needs no operator approval |
| `circuit_breaker` | Provider health management |
| `nanopayment` | Micropayment channels |
| `erc7802` | Cross-chain token mint/burn |
| `svm_cross_vm` | Tenzro Cross-VM SVM-native program: program ID + 4 instruction encoders (`bridge_to_evm`, `bridge_from_evm`, `register_token_pointer`, `transfer_cross_vm`) |
| `types` | Core types (Address, ModelInfo, etc.) |
| `config` | SDK configuration |
| `rpc` | JSON-RPC client |
| `error` | Error types |

## Auth (OAuth 2.1 + DPoP Onboarding)

Onboarding uses OAuth 2.1 (RFC 6749 successor) + DPoP-bound JWTs (RFC 9449)
+ Rich Authorization Requests (RFC 9396). Participants — humans, delegated
agents under a human controller, and fully autonomous agents — onboard via
three RPCs that each provision a TDIP identity + MPC wallet and return a
JWT bound to a holder-supplied DPoP `jkt` (RFC 7638 thumbprint of the
holder's Ed25519 public key).

```rust
use tenzro_sdk::TenzroClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = TenzroClient::new("https://rpc.tenzro.xyz").await?;
    let auth = client.auth();

    // Onboard a new human — returns identity, MPC wallet, and access token
    let session = auth.onboard_human("Alice", None).await?;
    println!("DID:    {}", session.identity["did"]);
    println!("Wallet: {}", session.wallet["address"]);
    println!("Token:  {}…", &session.access_token[..32]);

    // Subsequent privileged calls authenticate ambiently — the SDK forwards
    // these env vars as `Authorization: DPoP <jwt>` and `DPoP: <proof>` on
    // every JSON-RPC request.
    std::env::set_var("TENZRO_BEARER_JWT", &session.access_token);
    std::env::set_var("TENZRO_DPOP_PROOF", "<freshly minted DPoP proof>");

    // Onboard a delegated agent under Alice's act-chain
    let did = session.identity["did"].as_str().unwrap_or_default().to_string();
    let _agent = auth.onboard_delegated_agent(
        &did,
        vec!["inference".into(), "settlement".into()],
        serde_json::json!({
            "max_transaction_value": "1000000000000000000",
            "allowed_chains": ["tenzro"],
        }),
        None,
    ).await?;

    // Revoke (cascades through act-chain by DID)
    auth.revoke_did(&did, &did_envelope, Some("lost device")).await?;

    Ok(())
}
```

Holder-side DPoP proof generation is left to the caller — sign a per-request
JWT with your Ed25519 holder key (whose RFC 7638 thumbprint matches `dpop_jkt`)
and the JWS-compact form lands in `TENZRO_DPOP_PROOF`. See RFC 9449 §4.

## Transaction signing

The Tenzro node canonicalises the transaction hash over `Transaction::hash()`,
which includes the server-supplied `timestamp` field. Every transaction is
synchronously verified against its Ed25519 signature before acceptance; an
invalid or missing signature returns JSON-RPC error `-32003`.

All signing is **ambient and server-side**. `tenzro_signAndSendTransaction`
resolves the signer from the DPoP-bound bearer JWT (`TENZRO_BEARER_JWT`)
and signs against the holder's MPC wallet. Two supported flows:

1. **Atomic server-side sign + send (recommended).** With ambient auth
   configured, the SDK forwards the bearer + DPoP proof; the node looks up
   the live nonce and gas price, assembles, hashes, signs against the MPC
   wallet bound to the JWT, verifies, and submits — all in one call. `nonce`,
   `chain_id`, and `gas_price` are optional; `value` accepts the alias
   `amount` for parity with the desktop and CLI clients. Self-sends
   (`from == to`) return a `cannot transfer to self` validation error.

   ```rust
   let tx_hash: String = client
       .rpc()
       .call("tenzro_signAndSendTransaction", serde_json::json!([{
           "from": "0x...",
           "to": "0x...",
           "value": "0x..."
           // nonce, chain_id, gas_price all optional — looked up live
       }]))
       .await?;
   ```

2. **Pre-signed submission.** For holders who want to control signing
   client-side, call `eth_sendRawTransaction` directly with `signature`,
   `public_key`, and explicit `timestamp` matching a client-computed
   `Transaction::hash()`. The signer must still match a holder identity
   visible to the node.

## Wallet model

`client.wallet().create_wallet()` provisions a chain-agnostic 2-of-3 Ed25519
MPC wallet. Tenzro wallets are not per-chain — a single wallet projects into
EVM, SVM, and Canton via the pointer-token model, so there is no `chain`
parameter. VM-specific operations are exposed through `client.token()`
(`cross_vm_transfer`, `wrap_tnzo`); transfers to external chains use
`client.bridge()` (LayerZero V2, Chainlink CCIP), `client.debridge()`,
`client.wormhole()`, or `client.lifi()`.

`client.get_transaction(hash)` resolves from finalized storage first, then
falls back to the consensus mempool — `status` is `"pending"` while the
transaction is in-mempool and `"finalized"` once block-included, so callers
polling immediately after broadcast can distinguish "not yet finalized" from
"unknown hash" (the call returns `null` only when the hash is unknown to
both storage and mempool).

## Durable state

The node persists AI infrastructure to RocksDB and restores it on restart —
SDK consumers see consistent state across node upgrades and reboots:

- **Model catalog** — `ModelRegistry` writes `ModelInfo` records under
  `info:<model_id>` in `CF_MODELS`; models survive restart without
  re-registration.
- **Agent runtime** — `AgentRuntime` persists `RegisteredAgent`,
  `AgentLifecycleInfo`, and parent→children spawn trees under
  `agent:`/`lifecycle:`/`children:` prefixes in `CF_AGENTS`. Terminated
  agents are retained for audit of `state_history`, `registration_fee`,
  and `tenzro_did`.
- **Swarms** — `SwarmManager` persists `SwarmState` under `swarm:<swarm_id>`
  in `CF_AGENTS` with write-through on create, status transitions, and
  termination.

## AppClient (Developer Pattern)

You charge fiat on your own payment provider and settle the corresponding TNZO
from your own app wallet — the network never holds custody of your processor
keys or your funds. See [Developer payments](https://tenzro.com/docs/developer-payments).

```rust
use std::sync::Arc;
use tenzro_sdk::app::{AppClient, AppSigningKeySpec, SettlementAuthorization};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = AppClient::new("https://rpc.tenzro.xyz").await?;

    // Register the app in the on-chain registry (developer-signed DID envelope).
    // The app wallet is your own TNZO treasury; margin is a pricing input, capped at 20%.
    app.register_app(
        &envelope_signer,                 // Arc<dyn EnvelopeSigner>
        "my-app",
        "did:tenzro:machine:...",         // developer DID that owns the app
        "0x<app-wallet-hex>",
        vec![AppSigningKeySpec {
            key_id: "key-1".into(),
            public_key: enrolled_ed25519_pubkey.to_vec(),
            daily_limit_tnzo: None,
        }],
        500,                              // margin_bps
        0,                                // min_balance
        true,                             // active
    )
    .await?;

    // After your processor confirms the charge, sign a settlement authorization
    // with one of your enrolled keys. Idempotent per (app_id, external_ref).
    let auth = SettlementAuthorization {
        app_id: "my-app".into(),
        chain_id: 1337,
        payer_did: "did:tenzro:human:...".into(),
        amount_tnzo: 10_000_000_000_000_000_000, // 10 TNZO, base units
        external_ref: charge_id,                 // your PSP charge id
        nonce: rand::random(),
        expiry: now_ms + 60_000,
        key_id: "key-1".into(),
    };
    let outcome = app.settle_authorized(&settlement_signer, &auth).await?;
    println!("duplicate = {}", outcome.duplicate);

    Ok(())
}
```

## Examples

```bash
cargo run --example basic_usage
cargo run --example wallet_operations
cargo run --example ai_inference
cargo run --example intent_orchestration
cargo run --example agents
cargo run --example app_developer
cargo run --example task_marketplace
cargo run --example agent_marketplace
cargo run --example governance
cargo run --example settlement
cargo run --example complete_example
cargo run --example auth_session
cargo run --example canton_api_key_lifecycle
cargo run --example capital_intent
cargo run --example multi_party_workflow
cargo run --example multivm_settlement
cargo run --example passkey_sign_smoke
cargo run --example passkey_userop_smoke
cargo run --example passkey_e2e_smoke
cargo run --example cortex_reasoning
cargo run --example agent_kit_inference
cargo run --example agent_kit_mpp
cargo run --example agent_kit_yield
cargo run --example agent_kit_bridge
cargo run --example agent_kit_canton
cargo run --example defi_solana_swap
cargo run --example defi_base_yield
cargo run --example defi_canton_dvp
```

See the [examples/](examples/) directory and [Tenzro Cookbook](https://github.com/tenzro/tenzro-cookbook).

## Live Testnet

| Endpoint | URL |
|----------|-----|
| JSON-RPC | `https://rpc.tenzro.xyz` |
| Web API | `https://api.tenzro.xyz` |
| MCP Server | `https://mcp.tenzro.xyz/mcp` |
| A2A Server | `https://a2a.tenzro.xyz` |

## Documentation

- [Rust SDK Reference](https://tenzro.com/docs/rust-sdk)
- [Tutorials](https://tenzro.com/tutorials)
- [Cookbook](https://github.com/tenzro/tenzro-cookbook)
- [API Reference](https://tenzro.com/docs/api-reference)

## Contact

- Website: [tenzro.com](https://tenzro.com)
- Engineering: [eng@tenzro.com](mailto:eng@tenzro.com)
- GitHub: [github.com/tenzro](https://github.com/tenzro)

## Owner-proof on resource mutations

Several methods that previously took only an identifier now also require a
signed DID envelope proving control of the resource. An identifier is not a
credential: a `jti` travels in every audit row, a `webhook_id` comes back from
every list call, and a `session_id` is a handle the node hands back.

| Method | Proof required |
| --- | --- |
| `revoke_jwt` | envelope from the token's bearer **or** the controller that authorized it |
| `revoke_did` | operator admin token **and** an envelope from the DID (or a machine's controller) |
| `register_webhook` | `owner_did` plus an envelope over the URL |
| `list_webhooks` / `delete_webhook` | envelope from the recorded `owner_did` |
| `authorize_session` / `revoke_session` | envelope from the DID that owns the wallet |

Each envelope is bound to the method name and to that call's parameters, so one
produced for a given action cannot be replayed as another.

## Removed from the JSON-RPC surface

`submit_block`, `offer_snapshot`, and `apply_snapshot_chunk` are gone. They were
peer traffic reachable over the user-facing port: `submit_block` pushed a
caller-supplied block onto the *finalized* path, which by contract has already
been through consensus and therefore verifies nothing, and the snapshot write
half committed arbitrary key/value pairs to the live store on the strength of a
manifest that attested only to itself.

Blocks arrive over the peer-authenticated gossip and block-sync paths; the
inbound half of state-sync is driven in-process by the node's bootstrap path.
The read half — `list_snapshots`, `get_snapshot_manifest`, `get_snapshot_chunk` — is
unchanged and is what a syncing node calls on a serving one.

## License

Apache 2.0. See [LICENSE](LICENSE).
