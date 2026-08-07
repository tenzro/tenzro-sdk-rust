//! Devices bound to a Tenzro identity, and machine ownership.
//!
//! A Tenzro identity links devices the way a platform account does, except the
//! link is not a platform account. No Apple, Google or Microsoft sign-in is an
//! identity authority here: what the node trusts is a WebAuthn attestation it
//! verifies to a vendor root it pins, so "hardware-bound" is a fact the device
//! proved rather than a claim its cloud account made.
//!
//! A wallet cannot sit behind one device. [`DeviceClient::wallet_readiness`]
//! reports whether a second bound device exists yet, and names the remedy when
//! it does not.

use crate::error::SdkResult;
use crate::rpc::RpcClient;
use serde_json::Value;
use std::sync::Arc;

/// Device-binding and machine-ownership client.
#[derive(Clone)]
pub struct DeviceClient {
    rpc: Arc<RpcClient>,
}

impl DeviceClient {
    pub(crate) fn new(rpc: Arc<RpcClient>) -> Self {
        Self { rpc }
    }

    /// Bind a device to an identity from a WebAuthn registration.
    ///
    /// `attestation_object_b64` is the base64 attestation object from
    /// `navigator.credentials.create()`. The node parses and grades it against
    /// the vendor roots it pins — a device whose key is not in hardware, or
    /// whose credential can sync to a cloud account, is refused with the reason.
    pub async fn bind_device(
        &self,
        identity_did: &str,
        label: &str,
        attestation_object_b64: &str,
    ) -> SdkResult<Value> {
        self.rpc
            .call(
                "tenzro_bindDevice",
                serde_json::json!({
                    "identity_did": identity_did,
                    "label": label,
                    "attestation_object_b64": attestation_object_b64,
                }),
            )
            .await
    }

    /// The devices that can authenticate as an identity, with what each one
    /// proved about its hardware.
    pub async fn list_bound_devices(&self, identity_did: &str) -> SdkResult<Value> {
        self.rpc
            .call(
                "tenzro_listBoundDevices",
                serde_json::json!({ "identity_did": identity_did }),
            )
            .await
    }

    /// Unbind a device and end every session it authorised, in one action.
    pub async fn revoke_bound_device(
        &self,
        identity_did: &str,
        credential_id: &str,
    ) -> SdkResult<Value> {
        self.rpc
            .call(
                "tenzro_revokeBoundDevice",
                serde_json::json!({
                    "identity_did": identity_did,
                    "credential_id": credential_id,
                }),
            )
            .await
    }

    /// Whether a wallet may be created for this identity, and if not, why.
    ///
    /// Read before offering wallet creation so the user is told what to do —
    /// "scan the pairing QR with your phone" — rather than shown a button that
    /// fails. A wallet cannot sit behind a single device.
    pub async fn wallet_readiness(
        &self,
        identity_did: &str,
        this_device_credential_id: Option<&str>,
    ) -> SdkResult<Value> {
        self.rpc
            .call(
                "tenzro_walletReadiness",
                serde_json::json!({
                    "identity_did": identity_did,
                    "this_device_credential_id": this_device_credential_id,
                }),
            )
            .await
    }

    /// Move a machine to another identity.
    ///
    /// `authority` is `"controller"` (with `controller_did`) for a machine a
    /// party delegated, or `"hardware_root"` (with `hardware_root_hex`) for one
    /// nobody delegated. The two are not interchangeable: holding the hardware
    /// cannot take a machine that has an accountable party.
    pub async fn transfer_machine_ownership(
        &self,
        machine_did: &str,
        new_owner_did: &str,
        authority: &str,
        controller_did: Option<&str>,
        hardware_root_hex: Option<&str>,
    ) -> SdkResult<Value> {
        self.rpc
            .call(
                "tenzro_transferMachineOwnership",
                serde_json::json!({
                    "machine_did": machine_did,
                    "new_owner_did": new_owner_did,
                    "authority": authority,
                    "controller_did": controller_did,
                    "hardware_root_hex": hardware_root_hex,
                }),
            )
            .await
    }

}
