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
- Implemented live Predexon-backed commands:
  - `markets list`
  - `markets get`
  - `orderbook get`
- Implemented local `trade preview` using the latest available orderbook snapshot.
- Added an authenticated trading account surface:
  - `trade account show`
  - `trade account create-user [--save]`
- Added guarded `trade place` support:
  - `--dry-run` for payload inspection without submission
  - `--yes` gate for live submission
  - validation for missing `predexon_user_id`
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
2. Improve provider and venue selection
   - keep config-driven defaults
   - add native venue adapters beyond Predexon
3. Keep building command functionality before TUI

## Verified Live Behavior

- Predexon `GET /v2/polymarket/markets`
- Predexon `GET /v2/polymarket/orderbooks` with:
  - `token_id`
  - `start_time`
  - `end_time`
- `trade preview` compiles and is wired through the CLI, but still depends on configured credentials for live market/orderbook fetches.
- `trade place --dry-run` was verified against live Predexon market and orderbook data on March 13, 2026, and did not submit an order.
- `trade place` without `--yes` and without `predexon_user_id` was verified to stop before submission and return explicit validation errors.

## Verified CLI Behavior

- `cargo check`
- `pmx config init` creates `config.toml` without relying on `.env`
- `pmx config show` redacts secrets and shows defaults
- `pmx markets list` now respects `default_data_provider`
- unsupported configured providers fail explicitly
- `pmx trade account show` reports the persisted Predexon user id if present
- `pmx trade account create-user` fails fast when `predexon_trading_api_key` is not configured
- `pmx trade place --dry-run ...` returns a prepared placement envelope without external side effects
- `pmx trade place ...` blocks live submission until confirmation and trading user prerequisites are satisfied

## Notes

- `orderbook get` currently resolves a market first, then chooses an outcome token and fetches the latest historical snapshot in a recent lookback window.
- `default_data_provider` now drives the data-provider instance used by `markets`, `orderbook`, `trade preview`, and the read-side validation path for `trade place`.
- `default_execution_venue` defaults to `polymarket`; `predexon` is being treated as an aggregator/data source rather than the target execution venue.
- Current rendering is CLI-first. TUI is intentionally deferred until the functional surface is stronger.
