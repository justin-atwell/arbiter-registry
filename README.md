# RWA Schema Registry

An on-chain schema registry for real-world asset (RWA) tokenization, written in Rust using [Arbitrum Stylus](https://docs.arbitrum.io/stylus/stylus-gentle-introduction).

**Deployed on Arbitrum Sepolia:** `0x0cf51568c5e5cc98fb7d5a63fc7ca8a3bedacbb8`

---

## What it does

This contract lets you register and manage schemas that define the structure of tokenized real-world assets. Each schema is a versioned, owner-controlled definition of attributes — fields like `asset_issuer`, `asset_value`, or `maturity_date` — stored and validated entirely on-chain.

Schemas are composable. A bond schema can inherit from a base asset schema. Every update is fingerprinted with a Merkle root so the full version history is auditable on-chain.

---

## Features

**Schema registration**
- Any address can register a schema
- The registering address becomes the owner
- Schema IDs are generated deterministically from a global nonce
- An initial Merkle root fingerprints the schema definition at registration time

**Versioning**
- Owners can update a schema by submitting a new Merkle root
- Each update increments the version number
- Every historical Merkle root is preserved and queryable by version number

**Attribute management**
- Attributes are stored on-chain with a human-readable name
- Each attribute has a type, a required/optional flag, and an active/deprecated flag
- Supported attribute types:

| Constant | Value | Type |
|---|---|---|
| `ATTR_TYPE_STRING` | 0 | String |
| `ATTR_TYPE_UINT` | 1 | Uint |
| `ATTR_TYPE_BOOL` | 2 | Bool |
| `ATTR_TYPE_ADDRESS` | 3 | Address |
| `ATTR_TYPE_BYTES` | 4 | Bytes |

- Invalid types (anything above 4) are rejected at the contract level
- Attributes can be deprecated without being deleted — historical data integrity is preserved

**Schema inheritance**
- A schema can declare a parent schema by ID
- The `has_parent` flag is stored explicitly to avoid ambiguity with uninitialized storage slots

**Access control**
- Only the schema owner can update a schema, add attributes, or deprecate attributes
- Ownership is enforced on every write operation

---

## Contract interface

```rust
// Register a new schema
fn register_schema(merkle_root: [u8; 32], parent_id: u32, has_parent: bool) -> Result<U256>

// Update a schema's Merkle root (owner only)
fn update_schema(schema_id: U256, merkle_root: [u8; 32]) -> Result<()>

// Add an attribute to a schema (owner only)
fn add_attribute(schema_id: U256, name: String, attr_type: u8, required: bool) -> Result<()>

// Deprecate an attribute without deleting it (owner only)
fn deprecate_attribute(schema_id: U256, index: U256) -> Result<()>

// Read methods
fn get_schema_owner(schema_id: U256) -> Result<Address>
fn get_schema_version(schema_id: U256) -> Result<u32>
fn get_schema_root_at_version(schema_id: U256, version: u32) -> Result<U256>
fn get_schema_has_parent(schema_id: U256) -> Result<bool>
fn get_schema_parent(schema_id: U256) -> Result<U256>
fn get_attribute(schema_id: U256, index: U256) -> Result<(String, u8, bool, bool)>
fn get_attribute_count(schema_id: U256) -> Result<U256>
```

---

## Getting started

### Prerequisites

- Rust 1.81+
- `wasm32-unknown-unknown` target
- `cargo-stylus` CLI

```bash
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install --force cargo-stylus
```

### Run tests

```bash
cargo test
```

All 8 tests run locally against the Stylus `TestVM` — no node or RPC required.

### Check WASM

Validates that the contract compiles to valid WASM and meets Stylus size/safety requirements:

```bash
cargo stylus check --endpoint https://sepolia-rollup.arbitrum.io/rpc
```

### Deploy

```bash
cargo stylus deploy \
  --endpoint https://sepolia-rollup.arbitrum.io/rpc \
  --private-key YOUR_PRIVATE_KEY \
  --max-fee-per-gas-gwei 0.1
```

---

## Test coverage

| Test | What it proves |
|---|---|
| `test_register_schema_and_read_owner` | Schema registration sets caller as owner |
| `test_version_increments_and_history_saves` | Version bumps on update, old roots preserved |
| `test_child_schema_references_parent` | Parent/child relationships stored correctly |
| `test_add_attributes_and_read_back` | Attributes written and read back correctly |
| `test_non_owner_cannot_add_attribute` | Access control enforced on attribute writes |
| `test_invalid_attribute_type_rejected` | Type validation rejects out-of-range values |
| `test_deprecate_attribute` | Deprecation sets is_active to false |
| `test_non_owner_cannot_update_schema` | Access control enforced on schema updates |

---

## Why Stylus

Stylus lets you write Arbitrum smart contracts in Rust, compiled to WASM. For a schema registry specifically, this matters for two reasons.

First, the Rust borrow checker catches a class of storage consistency bugs at compile time that would be silent errors in Solidity. When the compiler rejects a temporary value being dropped while borrowed, it's enforcing that your storage writes are sequentially consistent before they ever touch the chain.

Second, WASM is significantly more gas-efficient than EVM bytecode for compute-heavy operations. Attribute validation, type checking, and Merkle root storage all benefit from the lower execution costs on the WASM VM.

Contract size: 21.9 KB. Activation cost: 0.000122 ETH.

---

## License

MIT