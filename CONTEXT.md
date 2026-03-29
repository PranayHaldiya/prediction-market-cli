# Project Context

## Current Goal

Build a Rust-first prediction market CLI with clean command surfaces, provider-backed market functionality, and a configuration model that fits a real CLI/TUI rather than a local app-only environment.

## Completed

- Wrote the implementation plan in `PLAN.md`.
- Created a Rust workspace with:
  - `crates/pmx`
  - `crates/pmx-core`
- Added normalized core models for markets and orderbooks.
- Added normalized trade preview request and response models.
- Added provider traits and a Predexon adapter.
- Added config-driven provider selection for read paths.
- Added a native Polymarket read adapter using Gamma markets and CLOB orderbooks.
- Implemented live Predexon-backed commands:
  - `markets list`
  - `markets get`
  - `orderbook get`
- Implemented local `trade preview` using the latest available orderbook snapshot.
- Added an authenticated trading account surface:
  - `trade account show`
  - `trade account create-user [--save]`
- Added order-management commands:
  - `trade orders list`
  - `trade orders cancel <order_id>`
  - `trade orders cancel-all`
- Added account-state commands:
  - `trade balance`
  - `trade positions`
- Added guarded `trade place` support:
  - `--dry-run` for payload inspection without submission
  - `--yes` gate for live submission
  - validation for missing `predexon_user_id`
- Added config-backed per-order risk caps:
  - `max_order_notional_usdc`
  - `max_order_shares`
- Added config-backed per-market exposure caps:
  - `max_market_exposure_usdc`
- Added config-backed per-market share caps:
  - `max_market_shares`
- Added execution venue allowlisting:
  - `allowed_execution_venues`
- Verified live Predexon responses against current endpoints.
- Added a config file model at `~/.config/pmx/config.toml`.
- Added CLI-managed config commands:
  - `config init`
  - `config show`
  - `config set`

## Current Credential Strategy

- Primary path is CLI-managed config.
- `.env` is no longer the intended primary mechanism.
- Config should be set through CLI commands and later through a TUI setup flow.
- Predexon keys and user id now live in config fields:
  - `predexon_api_key`
  - `predexon_trading_api_key`
  - `predexon_user_id`

## Next Functional Priorities

1. Start authenticated trading surfaces
   - live order submission with saved Predexon `user_id`
   - basic execution safeguards beyond provider minimums
   - richer risk controls beyond current per-order and per-market caps
   - verify live balance and position reads with a saved trading user
2. Improve provider and venue selection
   - keep config-driven defaults
   - add native venue adapters beyond current Polymarket read support
3. Keep building command functionality before TUI

## Verified Live Behavior

- Predexon `GET /v2/polymarket/markets`
- Predexon `GET /v2/polymarket/orderbooks` with:
  - `token_id`
  - `start_time`
  - `end_time`
- Polymarket Gamma:
  - `GET /markets`
  - `GET /markets/{id}`
  - `GET /markets/slug/{slug}`
- Polymarket CLOB:
  - `GET /book`
- `trade preview` compiles and is wired through the CLI, but still depends on configured credentials for live market/orderbook fetches.
- `trade place --dry-run` was verified against live Predexon market and orderbook data on March 13, 2026, and did not submit an order.
- `trade place` without `--yes` and without `predexon_user_id` was verified to stop before submission and return explicit validation errors.
- `trade place --dry-run` was verified against live Predexon data on March 18, 2026, to stop when `max_order_notional_usdc` was set below the estimated order notional.
- `trade place --dry-run` was verified against live Predexon data on March 18, 2026, to stop when `max_market_exposure_usdc` was set below the projected exposure for the target market.
- `trade place --dry-run` was verified against live Predexon data on March 18, 2026, to stop when `max_market_shares` was set below the projected share count for the target market.
- `trade place --dry-run` was verified against live Predexon data on March 18, 2026, to stop when `allowed_execution_venues` excluded `polymarket`.

## Verified CLI Behavior

- `cargo check`
- `pmx config init` creates `config.toml` without relying on `.env`
- `pmx config show` redacts secrets and shows defaults
- `pmx markets list` now respects `default_data_provider`
- unsupported configured providers fail explicitly
- `default_data_provider=polymarket` was verified live on March 19, 2026 for `markets list`, `markets get`, and `orderbook get`
- `pmx trade account show` reports the persisted Predexon user id if present
- `pmx trade account create-user` fails fast when `predexon_trading_api_key` is not configured
- `pmx trade orders --help` exposes list, cancel, and cancel-all
- `pmx trade orders list` fails fast when `predexon_user_id` is not configured
- `pmx trade --help` now exposes balance and positions
- `pmx trade balance` fails fast when `predexon_user_id` is not configured
- `pmx trade positions` fails fast when `predexon_user_id` is not configured
- `pmx trade place --dry-run ...` returns a prepared placement envelope without external side effects
- `pmx trade place ...` blocks live submission until confirmation and trading user prerequisites are satisfied
- `pmx config show` now displays configured per-order risk caps
- `pmx config show` now displays configured per-market exposure caps
- `pmx config show` now displays configured per-market share caps
- `pmx config show` now displays configured execution venue allowlists

## Notes

- `orderbook get` currently resolves a market first, then chooses an outcome token and fetches the latest historical snapshot in a recent lookback window.
- `default_data_provider` now drives the data-provider instance used by `markets`, `orderbook`, `trade preview`, and the read-side validation path for `trade place`.
- Native Polymarket reads do not require a Predexon API key; only the aggregated Predexon path does.
- `default_execution_venue` defaults to `polymarket`; `predexon` is being treated as an aggregator/data source rather than the target execution venue.
- `config init` now seeds conservative defaults for `max_order_notional_usdc`, `max_order_shares`, `max_market_exposure_usdc`, `max_market_shares`, and `allowed_execution_venues`.
- Current rendering is CLI-first. TUI is intentionally deferred until the functional surface is stronger.
