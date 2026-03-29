# prediction-market-cli

Rust-first prediction market CLI with a deterministic core, provider-backed market data, and agent-friendly JSON output.

The current CLI binary is `pmx`.

## Status

This project is under active development. The current focus is functionality first:

- provider-backed market reads
- config-managed credentials
- local trade preview
- guarded trade placement flow

TUI work is intentionally deferred until the CLI surface is stronger.

## Current Features

- `venues list`
- `markets list`
- `markets get <market-id>`
- `orderbook get <market-id>`
- `config init`
- `config show`
- `config set <field> <value>`
- `config-path`
- `trade account show`
- `trade account create-user [--save]`
- `trade balance`
- `trade positions`
- `trade orders list`
- `trade orders cancel <order_id>`
- `trade orders cancel-all`
- `trade preview ...`
- `trade place ... --dry-run`
- `trade place ... --yes`

## What Is Implemented Today

Read-side functionality is currently backed by `Predexon`:

- market discovery
- market detail lookup
- orderbook snapshot lookup

There is now also native `Polymarket` read support:

- Gamma markets API for market discovery and detail lookup
- CLOB order book API for native orderbook reads

Trading support is partially wired:

- local order validation
- local preview against the latest fetched orderbook snapshot
- guarded placement flow
- explicit `--dry-run` and `--yes` separation
- config-backed per-order notional and share limits
- config-backed per-market exposure limits
- config-backed per-market share limits
- execution venue allowlisting
- account state surfaces for balances and positions
- order management for listing and canceling open orders

Live order submission is intentionally protected by prerequisites:

- configured trading API key
- persisted trading `user_id`
- explicit `--yes`
- configured per-order risk caps

## Project Layout

```text
.
├── Cargo.toml
├── PLAN.md
├── CONTEXT.md
├── README.md
└── crates
    ├── pmx
    └── pmx-core
```

- `crates/pmx`: CLI entrypoint
- `crates/pmx-core`: domain models, config, providers, output, errors, trading logic

## Configuration

Credentials are managed through a config file, not `.env`.

Default config path:

```text
~/.config/pmx/config.toml
```

Supported config fields right now:

- `default_data_provider`
- `default_execution_venue`
- `predexon_api_key`
- `predexon_trading_api_key`
- `predexon_user_id`
- `max_order_notional_usdc`
- `max_order_shares`
- `max_market_exposure_usdc`
- `max_market_shares`
- `allowed_execution_venues`

Initialize config interactively:

```bash
cargo run -p pmx -- config init
```

Show current config:

```bash
cargo run -p pmx -- config show
```

Set a field directly:

```bash
cargo run -p pmx -- config set predexon_api_key <your_key>
```

Switch to native Polymarket reads:

```bash
cargo run -p pmx -- config set default_data_provider polymarket
```

Risk caps can also be configured directly:

```bash
cargo run -p pmx -- config set max_order_notional_usdc 25
cargo run -p pmx -- config set max_order_shares 100
cargo run -p pmx -- config set max_market_exposure_usdc 100
cargo run -p pmx -- config set max_market_shares 100
cargo run -p pmx -- config set allowed_execution_venues polymarket
```

For local testing, you can override the config directory:

```bash
PMX_CONFIG_DIR=/tmp/pmx-config cargo run -p pmx -- config show
```

## Build

```bash
cargo check
```

Run the CLI:

```bash
cargo run -p pmx -- --help
```

## Usage Examples

List venues:

```bash
cargo run -p pmx -- venues list
```

List markets:

```bash
cargo run -p pmx -- markets list --limit 10
```

The same command surface works with either:

- `default_data_provider=predexon`
- `default_data_provider=polymarket`

Get one market:

```bash
cargo run -p pmx -- markets get <market_id>
```

Fetch an orderbook snapshot:

```bash
cargo run -p pmx -- orderbook get <market_id> --outcome Yes --lookback-hours 24
```

Preview a trade:

```bash
cargo run -p pmx -- trade preview <market_id> --outcome Yes --side buy --type market --amount 2
```

Prepare a placement without submitting:

```bash
cargo run -p pmx -- trade place <market_id> --outcome Yes --side buy --type market --amount 2 --dry-run
```

Create a trading user and save it:

```bash
cargo run -p pmx -- trade account create-user --save
```

Get balances:

```bash
cargo run -p pmx -- trade balance
```

Get positions:

```bash
cargo run -p pmx -- trade positions
```

List open orders:

```bash
cargo run -p pmx -- trade orders list
```

Cancel one order:

```bash
cargo run -p pmx -- trade orders cancel <order_id>
```

Cancel all open orders:

```bash
cargo run -p pmx -- trade orders cancel-all
```

## Output Modes

The CLI supports both human-readable table output and structured JSON output.

Example:

```bash
cargo run -p pmx -- -o json markets list --limit 2
```

This is a core design requirement so the CLI can also be used by scripts and other agents.

## Current Architecture Direction

- Rust is the execution language
- business logic stays deterministic in Rust
- providers are adapter-based
- JSON output is first-class
- data and execution are kept separate
- LLMs or agent runtimes are optional orchestration layers, not part of the critical path

## Known Limits Right Now

- read-side support currently covers Predexon plus native Polymarket, but execution is still Predexon-first
- no TUI yet
- no streaming/watch mode yet
- no native Polymarket or Kalshi execution adapter yet
- risk controls are still early-stage and currently limited to venue allowlisting, per-order caps, per-market USDC/share caps, and confirmation gating

## Roadmap

Near-term priorities:

1. Strengthen live trading safeguards
2. Expand execution support beyond the current Predexon trading path
3. Add more providers and native venue adapters
4. Add richer account, order, and position commands
5. Add TUI only after the CLI flow is stable

See [PLAN.md](/home/pranay_haldiya/Downloads/prediction-market-cli/PLAN.md) for the implementation plan and [CONTEXT.md](/home/pranay_haldiya/Downloads/prediction-market-cli/CONTEXT.md) for the running project state.
