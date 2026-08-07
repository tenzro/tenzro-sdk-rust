//! Adaptive-burn governance dial SDK for Tenzro Network.
//!
//! Surfaces the current `BurnRateConfig`, rolling `SupplyMetricsSnapshot`,
//! the recommended action computed from the targets and metrics, and the
//! list of in-flight adaptive-burn governance proposals.
//!
//! All endpoints are read-only. The auto-proposal generator and the
//! EIP-1559 fee-market consumer run inside the node alongside the
//! governance executor; this client only reads their output.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde_json::Value;
use std::sync::Arc;

/// Adaptive-burn governance dial client.
#[derive(Clone)]
pub struct AdaptiveBurnClient {
    rpc: Arc<RpcClient>,
}

impl AdaptiveBurnClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Returns the current `BurnRateConfig` (base / local / paymaster burn bps).
    pub async fn get_burn_rate_config(&self) -> SdkResult<Value> {
        self.rpc
            .call("tenzro_getBurnRateConfig", serde_json::json!({}))
            .await
    }

    /// Returns the economic policy this node applies to every settlement —
    /// how a payment divides, the marketplace commission, the network's
    /// default settlement asset, and the micro-settlement floor.
    ///
    /// Read this before paying rather than inferring the split from a receipt
    /// afterwards. The response also reports, per capability, which economic
    /// mode the node is in: a **private** capability keeps the whole payment, a
    /// **public validating** one shares with the treasury, and a **public
    /// delegated** one also pays the RPC provider validating on its behalf.
    ///
    /// Every rate is governance-set; see `docs/ECONOMICS.md`.
    pub async fn get_economic_policy(&self) -> SdkResult<Value> {
        self.rpc
            .call("tenzro_getEconomicPolicy", serde_json::json!({}))
            .await
    }

    /// Returns the latest rolling supply metrics snapshot — circulating
    /// supply, epoch delta, burn breakdown, emission breakdown.
    pub async fn get_supply_metrics(&self) -> SdkResult<Value> {
        self.rpc
            .call("tenzro_getSupplyMetrics", serde_json::json!({}))
            .await
    }

    /// Computes the recommended adaptive-burn action from the current
    /// metrics and configured supply targets. May return `NoChange`,
    /// `IncreaseBurnPct`, `DecreaseBurnPct`, or alarm variants.
    pub async fn get_burn_rate_recommendation(&self) -> SdkResult<Value> {
        self.rpc
            .call("tenzro_getBurnRateRecommendation", serde_json::json!({}))
            .await
    }

    /// List in-flight adaptive-burn governance proposals.
    pub async fn list_adaptive_burn_proposals(&self) -> SdkResult<Vec<Value>> {
        self.rpc
            .call("tenzro_listAdaptiveBurnProposals", serde_json::json!({}))
            .await
    }
}
