# tenzro-sdk (Rust)

The Rust SDK is maintained in the Tenzro Network repository, beside the node it
is tested against. This repository held an earlier copy and no longer receives
changes.

- Source: [`sdk/tenzro-sdk`](https://github.com/tenzro/tenzro-network/tree/main/sdk/tenzro-sdk)
- Crate: `cargo add tenzro-sdk`
- Overview of the three SDKs (Rust, TypeScript, Python): [`sdk/README.md`](https://github.com/tenzro/tenzro-network/blob/main/sdk/README.md)

The current SDK is a thin core with capability features (payments, settlement,
agents, bridge, inference, chain). It signs only with hardware keys (passkeys,
TPM 2.0 or Secure Enclave), defaults to chain id 133801 and
`https://rpc.tenzro.com`, and fails rather than fall back when a value is
missing.

## Network

Tenzro is an open network for the machine economy: machines of every size sell
AI work through one identity model and one payment rail, and agents and apps buy
it. The network is in its preview phase. Endpoints and documentation are on
[tenzro.com](https://tenzro.com).

## License

Apache-2.0. The history of this repository stays readable for reference.
