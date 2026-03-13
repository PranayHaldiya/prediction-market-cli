# Prediction Market CLI Plan

## Goal

Build a Rust-first prediction market CLI and automation engine that:

- works as a human-friendly terminal tool
- exposes strict JSON output for other agents and scripts
- supports multi-provider market data without locking execution to one vendor
- keeps trading, risk, and audit logic deterministic inside Rust

## Product Shape

The product will evolve in three layers:

1. `pmx` CLI
2. core Rust library for adapters, domain models, config, and policies
3. optional agent/server layer that calls the same core interfaces

LLMs and external agents are optional orchestration layers, not part of the execution-critical path.

## External Components

### Primary

- `Polymarket`
  - first full execution venue
  - official Rust SDK and official Rust CLI provide reference architecture
- `Predexon`
  - first aggregated read-side data source
  - useful for unified discovery and cross-platform matching
- `Kalshi`
  - second major venue with strong official API surface

### Secondary

- `Manifold`
  - read-only discovery and lighter public market integration
- `Bitquery`
  - analytics, lifecycle, settlement, and research data

### Deferred

- third-party prediction market aggregators without strong validation
- Rust agent frameworks as a foundational dependency

## Architecture

### Workspace layout

```text
.
├── Cargo.toml
├── PLAN.md
├── crates
│   ├── pmx
│   └── pmx-core
└── docs
```

### Core modules

- `config`
  - config file loading
  - environment overrides
  - API credential structs
- `domain`
  - normalized market, outcome, price, orderbook, trade, position models
- `output`
  - table and JSON rendering
- `providers`
  - traits and provider-specific adapters
- `error`
  - typed application errors

### Provider interfaces

Start with read-side traits:

- `MarketDataProvider`
- `MarketHistoryProvider`
- `OrderbookProvider`

Later add execution traits:

- `ExecutionVenue`
- `AccountProvider`

## Milestones

### M0: Foundation

- create Cargo workspace
- create `pmx` binary crate
- create `pmx-core` library crate
- add config loading, output mode, and top-level CLI
- add docs for architecture and commands

### M1: Read-only CLI

- `markets list`
- `markets get`
- `orderbook get`
- `history get`
- `venues list`
- output as `table` or `json`

Initial provider order:

1. Predexon
2. Manifold
3. native Polymarket read APIs if needed

### M2: Streaming and watch mode

- watch market prices
- watch orderbook deltas
- standard event stream output

### M3: Execution

First execution venue:

- Polymarket

Commands:

- `trade preview`
- `trade place`
- `orders list`
- `orders cancel`
- `positions list`

Risk gates:

- max order notional
- max market exposure
- dry-run mode
- explicit confirmation path

### M4: Agent mode

- `agent run`
- policy/rule engine
- local HTTP or MCP-style interface
- audit log and run history

## Initial Command Tree

```text
pmx
├── venues list
├── markets list
├── markets get <market-id>
├── orderbook get <market-id>
├── history get <market-id>
├── trade preview
├── trade place
├── orders list
├── orders cancel
└── agent run
```

## Immediate Execution Tasks

1. scaffold the Rust workspace
2. implement top-level CLI and output mode plumbing
3. define normalized domain types
4. define provider traits
5. stub Predexon adapter
6. wire `venues list` and placeholder `markets list`
7. run formatting and compile checks

## Decisions Locked For Now

- Rust is the implementation language
- JSON output is a first-class requirement
- core engine remains deterministic
- provider integration is adapter-based
- execution starts with one venue, not many
