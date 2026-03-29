mod cli;

use std::io::{self, Write};

use anyhow::{Context, Result};
use clap::Parser;
use pmx_core::config::AppConfig;
use pmx_core::domain::{
    CancelOrdersResult, Market, MarketQuery, MarketStatus, Orderbook, OrderbookQuery,
    TradeOrderType, TradePlacement, TradePreview, TradePreviewRequest, TradeSide, TradingBalance,
    TradingOrder, TradingPosition, TradingUser,
};
use pmx_core::error::AppError;
use pmx_core::output::{OutputEnvelope, OutputMode};
use pmx_core::providers::{
    DataProvider, MarketDataProvider, OrderbookProvider, PredexonTradingClient, ProviderCatalog,
    ProviderDescriptor,
};
use pmx_core::trading::{
    enforce_execution_venue_policy, enforce_risk_limits, estimate_market_exposure,
    estimate_market_shares, preview_trade, validate_trade_request,
};

use crate::cli::{
    Cli, CliTradeOrderType, CliTradeSide, Commands, ConfigCommands, MarketCommands,
    OrderbookCommands, TradeAccountCommands, TradeCommands, TradeOrdersCommands, VenueCommands,
};

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut config = AppConfig::load()?;
    let catalog = ProviderCatalog::default();

    match cli.command {
        Commands::Config { command } => match command {
            ConfigCommands::Init => {
                run_config_init(&mut config)?;
                config.save()?;
                render(
                    cli.output,
                    OutputEnvelope::message(format!("config saved to {}", config.path.display())),
                )
            }
            ConfigCommands::Show => render(
                cli.output,
                OutputEnvelope::new("current config", config.data),
            ),
            ConfigCommands::Set { field, value } => {
                set_config_field(&mut config, &field, value)?;
                config.save()?;
                render(
                    cli.output,
                    OutputEnvelope::message(format!(
                        "updated '{field}' in {}",
                        config.path.display()
                    )),
                )
            }
        },
        Commands::Venues { command } => match command {
            VenueCommands::List => render(
                cli.output,
                OutputEnvelope::new("available prediction market integrations", catalog.list()),
            ),
        },
        Commands::Markets { command } => match command {
            MarketCommands::List { limit, search } => {
                let provider = DataProvider::from_config(&config.data)?;
                let query = MarketQuery { limit, search };
                let markets = provider.list_markets(&query)?;
                render(cli.output, OutputEnvelope::new("open markets", markets))
            }
            MarketCommands::Get { market_id } => {
                let provider = DataProvider::from_config(&config.data)?;
                let market = provider.get_market(&market_id)?;
                render(cli.output, OutputEnvelope::new("market detail", market))
            }
        },
        Commands::Orderbook { command } => match command {
            OrderbookCommands::Get {
                market_id,
                outcome,
                lookback_hours,
            } => {
                let provider = DataProvider::from_config(&config.data)?;
                let query = OrderbookQuery {
                    outcome,
                    lookback_hours,
                };
                let orderbook = provider.get_orderbook(&market_id, &query)?;
                render(
                    cli.output,
                    OutputEnvelope::new("latest orderbook snapshot", orderbook),
                )
            }
        },
        Commands::Trade { command } => match command {
            TradeCommands::Account { command } => match command {
                TradeAccountCommands::Show => render(
                    cli.output,
                    OutputEnvelope::new(
                        "configured trading user",
                        TradingUser {
                            provider: "predexon".to_string(),
                            user_id: config
                                .data
                                .predexon_user_id
                                .clone()
                                .unwrap_or_else(|| "-".to_string()),
                        },
                    ),
                ),
                TradeAccountCommands::CreateUser { save } => {
                    let client = PredexonTradingClient::from_config(&config.data)?;
                    let trading_user = client.create_user()?;
                    if save {
                        config.data.predexon_user_id = Some(trading_user.user_id.clone());
                        config.save()?;
                    }

                    let description = if save {
                        format!(
                            "created Predexon trading user and saved it to {}",
                            config.path.display()
                        )
                    } else {
                        "created Predexon trading user; rerun with --save to persist it".to_string()
                    };

                    render(cli.output, OutputEnvelope::new(description, trading_user))
                }
            },
            TradeCommands::Balance { venue } => {
                let client = PredexonTradingClient::from_config(&config.data)?;
                let user_id = require_trading_user_id(&config)?;
                let balances = client.get_balance(&user_id, venue.as_deref())?;
                render(
                    cli.output,
                    OutputEnvelope::new("trading balances", balances),
                )
            }
            TradeCommands::Positions { venue } => {
                let client = PredexonTradingClient::from_config(&config.data)?;
                let user_id = require_trading_user_id(&config)?;
                let positions = client.get_positions(&user_id, venue.as_deref())?;
                render(
                    cli.output,
                    OutputEnvelope::new("trading positions", positions),
                )
            }
            TradeCommands::Orders { command } => {
                let client = PredexonTradingClient::from_config(&config.data)?;
                let user_id = require_trading_user_id(&config)?;

                match command {
                    TradeOrdersCommands::List { venue } => {
                        let orders = client.list_orders(&user_id, venue.as_deref())?;
                        render(
                            cli.output,
                            OutputEnvelope::new("open trading orders", orders),
                        )
                    }
                    TradeOrdersCommands::Cancel { order_id } => {
                        let result = client.cancel_order(&user_id, &order_id)?;
                        render(
                            cli.output,
                            OutputEnvelope::new("trading order cancelled", result),
                        )
                    }
                    TradeOrdersCommands::CancelAll { venue } => {
                        let result = client.cancel_all_orders(&user_id, venue.as_deref())?;
                        render(
                            cli.output,
                            OutputEnvelope::new("open trading orders cancelled", result),
                        )
                    }
                }
            }
            TradeCommands::Preview {
                market_id,
                outcome,
                side,
                order_type,
                size,
                amount,
                price,
                lookback_hours,
            } => {
                let provider = DataProvider::from_config(&config.data)?;
                let market = provider.get_market(&market_id)?;
                let orderbook = provider.get_orderbook(
                    &market_id,
                    &OrderbookQuery {
                        outcome: outcome.clone(),
                        lookback_hours,
                    },
                )?;
                let preview = preview_trade(
                    &TradePreviewRequest {
                        market_id,
                        outcome,
                        side: map_trade_side(side),
                        order_type: map_trade_order_type(order_type),
                        size,
                        amount,
                        price,
                        lookback_hours,
                    },
                    &market,
                    &orderbook,
                );
                render(
                    cli.output,
                    OutputEnvelope::new("trade preview from local pricing logic", preview),
                )
            }
            TradeCommands::Place {
                market_id,
                outcome,
                side,
                order_type,
                size,
                amount,
                price,
                lookback_hours,
                dry_run,
                yes,
            } => {
                let provider = DataProvider::from_config(&config.data)?;
                let market = provider.get_market(&market_id)?;
                let orderbook = provider.get_orderbook(
                    &market_id,
                    &OrderbookQuery {
                        outcome: outcome.clone(),
                        lookback_hours,
                    },
                )?;
                let request = TradePreviewRequest {
                    market_id,
                    outcome,
                    side: map_trade_side(side),
                    order_type: map_trade_order_type(order_type),
                    size,
                    amount,
                    price,
                    lookback_hours,
                };
                let preview = preview_trade(&request, &market, &orderbook);
                let mut validation_errors = preview.validation_errors.clone();
                validate_trade_request(&request, &mut validation_errors);
                let mut placement_notes = vec![
                    "placement uses Predexon trading with venue=polymarket".to_string(),
                    format!("orderbook snapshot timestamp_ms={}", orderbook.timestamp_ms),
                ];
                enforce_execution_venue_policy(
                    &config.data,
                    "polymarket",
                    &mut validation_errors,
                    &mut placement_notes,
                );
                enforce_risk_limits(
                    &config.data,
                    &request,
                    &preview,
                    &mut validation_errors,
                    &mut placement_notes,
                );

                let configured_user_id = config.data.predexon_user_id.clone();
                let current_positions = if let Some(user_id) = configured_user_id.as_deref() {
                    match PredexonTradingClient::from_config(&config.data)
                        .and_then(|client| client.get_positions(user_id, Some("polymarket")))
                    {
                        Ok(positions) => Some(positions),
                        Err(error) => {
                            if config.data.max_market_exposure_usdc.is_some() && !dry_run {
                                validation_errors.push(format!(
                                    "unable to evaluate market exposure before live placement: {error}"
                                ));
                            }
                            placement_notes.push(format!(
                                "market exposure check could not load current positions: {error}"
                            ));
                            None
                        }
                    }
                } else {
                    None
                };
                let (current_market_exposure_usdc, projected_market_exposure_usdc) =
                    estimate_market_exposure(
                        &config.data,
                        &request,
                        &preview,
                        &orderbook.token_id,
                        current_positions.as_deref(),
                        &mut validation_errors,
                        &mut placement_notes,
                    );
                let (current_market_shares, projected_market_shares) = estimate_market_shares(
                    &config.data,
                    &request,
                    &preview,
                    &orderbook.token_id,
                    current_positions.as_deref(),
                    &mut validation_errors,
                    &mut placement_notes,
                );

                if !dry_run && !yes {
                    validation_errors.push(
                        "live order placement requires --yes; use --dry-run to inspect the payload without submitting"
                            .to_string(),
                    );
                }
                if !dry_run && configured_user_id.is_none() {
                    validation_errors.push(
                        "missing config.predexon_user_id; run `pmx trade account create-user --save` first"
                            .to_string(),
                    );
                }

                let user_id = configured_user_id.unwrap_or_else(|| "-".to_string());

                let mut placement = TradePlacement {
                    provider: "predexon".to_string(),
                    venue: "polymarket".to_string(),
                    user_id: user_id.clone(),
                    market_id: market.id.clone(),
                    title: market.title.clone(),
                    outcome: orderbook.outcome_label.clone(),
                    token_id: orderbook.token_id.clone(),
                    side: request.side,
                    order_type: request.order_type,
                    size: request.size,
                    amount: request.amount,
                    price: request.price,
                    current_market_exposure_usdc,
                    projected_market_exposure_usdc,
                    current_market_shares,
                    projected_market_shares,
                    dry_run,
                    submitted: false,
                    validation_errors,
                    notes: placement_notes,
                    provider_order_id: None,
                    raw_response: None,
                };

                if placement.validation_errors.is_empty() && !dry_run {
                    let client = PredexonTradingClient::from_config(&config.data)?;
                    let response = client.place_order(&user_id, &placement.token_id, &request)?;
                    placement.provider_order_id = extract_provider_order_id(&response);
                    placement.raw_response = Some(response);
                    placement.submitted = true;
                    placement
                        .notes
                        .push("live order was submitted to the provider".to_string());
                } else if dry_run {
                    placement
                        .notes
                        .push("dry run only; no order was submitted".to_string());
                }

                let description = if placement.submitted {
                    "trade order submitted"
                } else {
                    "trade placement prepared"
                };
                render(cli.output, OutputEnvelope::new(description, placement))
            }
        },
        Commands::ConfigPath => render(
            cli.output,
            OutputEnvelope::message(config.path.display().to_string()),
        ),
    }
}

fn render<T>(mode: OutputMode, envelope: OutputEnvelope<T>) -> Result<()>
where
    T: serde::Serialize + std::fmt::Debug + RenderTable,
{
    match mode {
        OutputMode::Json => {
            println!("{}", serde_json::to_string_pretty(&envelope)?);
        }
        OutputMode::Table => {
            if let Some(description) = envelope.description {
                println!("{description}");
            }
            envelope.data.render_table();
        }
    }
    Ok(())
}

trait RenderTable {
    fn render_table(&self);
}

impl RenderTable for String {
    fn render_table(&self) {
        println!("{self}");
    }
}

impl RenderTable for pmx_core::config::ConfigFile {
    fn render_table(&self) {
        println!(
            "default_data_provider: {}",
            self.default_data_provider.as_deref().unwrap_or("-")
        );
        println!(
            "default_execution_venue: {}",
            self.default_execution_venue.as_deref().unwrap_or("-")
        );
        println!(
            "predexon_api_key: {}",
            redact_secret(self.predexon_api_key.as_deref())
        );
        println!(
            "predexon_trading_api_key: {}",
            redact_secret(self.predexon_trading_api_key.as_deref())
        );
        println!(
            "predexon_user_id: {}",
            self.predexon_user_id.as_deref().unwrap_or("-")
        );
        println!(
            "max_order_notional_usdc: {}",
            self.max_order_notional_usdc
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "-".to_string())
        );
        println!(
            "max_order_shares: {}",
            self.max_order_shares
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "-".to_string())
        );
        println!(
            "max_market_exposure_usdc: {}",
            self.max_market_exposure_usdc
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "-".to_string())
        );
        println!(
            "max_market_shares: {}",
            self.max_market_shares
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "-".to_string())
        );
        println!(
            "allowed_execution_venues: {}",
            self.allowed_execution_venues
                .as_ref()
                .map(|venues| venues.join(","))
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "-".to_string())
        );
    }
}

impl RenderTable for Vec<ProviderDescriptor> {
    fn render_table(&self) {
        println!("{:<16} {:<12} {}", "NAME", "ROLE", "SUMMARY");
        for provider in self {
            println!(
                "{:<16} {:<12} {}",
                provider.name, provider.role, provider.summary
            );
        }
    }
}

impl RenderTable for Vec<Market> {
    fn render_table(&self) {
        println!(
            "{:<36} {:<8} {:<10} {:<10} TITLE",
            "MARKET ID", "STATUS", "PRICE", "VOLUME"
        );
        for market in self {
            let lead_price = market
                .outcomes
                .first()
                .and_then(|outcome| outcome.price)
                .map(|price| format!("{price:.2}"))
                .unwrap_or_else(|| "-".to_string());
            let volume = market
                .volume_usd
                .map(|value| format!("{value:.0}"))
                .unwrap_or_else(|| "-".to_string());
            println!(
                "{:<36} {:<8} {:<10} {:<10} {}",
                truncate(&market.id, 36),
                format_status(market.status),
                lead_price,
                volume,
                market.title
            );
        }
    }
}

impl RenderTable for Market {
    fn render_table(&self) {
        println!("ID: {}", self.id);
        println!("Venue: {:?}", self.venue);
        println!("Status: {}", format_status(self.status));
        if let Some(condition_id) = &self.condition_id {
            println!("Condition ID: {condition_id}");
        }
        if let Some(slug) = &self.slug {
            println!("Slug: {slug}");
        }
        if let Some(volume) = self.volume_usd {
            println!("Volume USD: {volume:.2}");
        }
        if let Some(liquidity) = self.liquidity_usd {
            println!("Liquidity USD: {liquidity:.2}");
        }
        if let Some(open_interest) = self.open_interest_usd {
            println!("Open Interest USD: {open_interest:.2}");
        }
        println!("Title: {}", self.title);
        println!("Outcomes:");
        for outcome in &self.outcomes {
            match outcome.price {
                Some(price) => println!("  - {} ({}) {:.4}", outcome.label, outcome.id, price),
                None => println!("  - {} ({})", outcome.label, outcome.id),
            }
        }
    }
}

impl RenderTable for Orderbook {
    fn render_table(&self) {
        println!("Market ID: {}", self.market_id);
        println!("Venue: {:?}", self.venue);
        println!("Outcome: {}", self.outcome_label);
        println!("Token ID: {}", self.token_id);
        println!("Snapshot Time (ms): {}", self.timestamp_ms);
        println!("Bids:");
        for level in self.bids.iter().take(10) {
            println!("  - {:>8.4} x {:.2}", level.price, level.size);
        }
        println!("Asks:");
        for level in self.asks.iter().take(10) {
            println!("  - {:>8.4} x {:.2}", level.price, level.size);
        }
    }
}

impl RenderTable for TradePreview {
    fn render_table(&self) {
        println!("Market ID: {}", self.market_id);
        println!("Title: {}", self.title);
        println!("Outcome: {}", self.outcome);
        println!("Token ID: {}", self.token_id);
        println!("Side: {:?}", self.side);
        println!("Order Type: {:?}", self.order_type);
        if let Some(value) = self.input_size {
            println!("Input Size: {:.4}", value);
        }
        if let Some(value) = self.input_amount {
            println!("Input Amount: {:.4}", value);
        }
        if let Some(value) = self.input_price {
            println!("Input Price: {:.4}", value);
        }
        if let Some(value) = self.best_bid {
            println!("Best Bid: {:.4}", value);
        }
        if let Some(value) = self.best_ask {
            println!("Best Ask: {:.4}", value);
        }
        if let Some(value) = self.estimated_avg_price {
            println!("Estimated Avg Price: {:.4}", value);
        }
        if let Some(value) = self.estimated_shares {
            println!("Estimated Shares: {:.4}", value);
        }
        if let Some(value) = self.estimated_usdc {
            println!("Estimated USDC: {:.4}", value);
        }
        println!("Immediate Fill Shares: {:.4}", self.immediate_fill_shares);
        if let Some(value) = self.remaining_shares {
            println!("Remaining Shares: {:.4}", value);
        }
        if !self.validation_errors.is_empty() {
            println!("Validation Errors:");
            for error in &self.validation_errors {
                println!("  - {error}");
            }
        }
        if !self.notes.is_empty() {
            println!("Notes:");
            for note in &self.notes {
                println!("  - {note}");
            }
        }
    }
}

impl RenderTable for TradingUser {
    fn render_table(&self) {
        println!("Provider: {}", self.provider);
        println!("User ID: {}", self.user_id);
    }
}

impl RenderTable for Vec<TradingOrder> {
    fn render_table(&self) {
        println!(
            "{:<20} {:<12} {:<8} {:<8} {:<10} {:<26} TOKEN",
            "ORDER ID", "VENUE", "SIDE", "STATUS", "PRICE", "CREATED AT"
        );
        for order in self {
            println!(
                "{:<20} {:<12} {:<8} {:<8} {:<10} {:<26} {}",
                truncate(&order.order_id, 20),
                order.venue,
                order.side,
                order.status.as_deref().unwrap_or("-"),
                order.price.as_deref().unwrap_or("-"),
                order.created_at.as_deref().unwrap_or("-"),
                truncate(&order.token_id, 20),
            );
        }
    }
}

impl RenderTable for CancelOrdersResult {
    fn render_table(&self) {
        println!("Provider: {}", self.provider);
        println!("User ID: {}", self.user_id);
        println!("Venue: {}", self.venue.as_deref().unwrap_or("-"));
        if let Some(order_id) = &self.order_id {
            println!("Order ID: {order_id}");
        }
        if let Some(cancelled) = self.cancelled {
            println!("Cancelled: {cancelled}");
        }
    }
}

impl RenderTable for Vec<TradingBalance> {
    fn render_table(&self) {
        println!("{:<12} {:<12} {:<12} TOTAL", "VENUE", "AVAILABLE", "LOCKED");
        for balance in self {
            println!(
                "{:<12} {:<12} {:<12} {}",
                balance.venue, balance.available, balance.locked, balance.total
            );
        }
    }
}

impl RenderTable for Vec<TradingPosition> {
    fn render_table(&self) {
        println!(
            "{:<12} {:<10} {:<12} {:<10} {:<10} {:<10} TITLE",
            "VENUE", "OUTCOME", "SIZE", "STATUS", "VALUE", "PNL"
        );
        for position in self {
            println!(
                "{:<12} {:<10} {:<12} {:<10} {:<10} {:<10} {}",
                position.venue,
                position.outcome,
                position.size,
                position.status,
                position.current_value.as_deref().unwrap_or("-"),
                position.pnl.as_deref().unwrap_or("-"),
                truncate(&position.title, 64),
            );
        }
    }
}

impl RenderTable for TradePlacement {
    fn render_table(&self) {
        println!("Provider: {}", self.provider);
        println!("Venue: {}", self.venue);
        println!("User ID: {}", self.user_id);
        println!("Market ID: {}", self.market_id);
        println!("Title: {}", self.title);
        println!("Outcome: {}", self.outcome);
        println!("Token ID: {}", self.token_id);
        println!("Side: {:?}", self.side);
        println!("Order Type: {:?}", self.order_type);
        if let Some(value) = self.size {
            println!("Size: {:.4}", value);
        }
        if let Some(value) = self.amount {
            println!("Amount: {:.4}", value);
        }
        if let Some(value) = self.price {
            println!("Price: {:.4}", value);
        }
        if let Some(value) = self.current_market_exposure_usdc {
            println!("Current Market Exposure USDC: {:.4}", value);
        }
        if let Some(value) = self.projected_market_exposure_usdc {
            println!("Projected Market Exposure USDC: {:.4}", value);
        }
        if let Some(value) = self.current_market_shares {
            println!("Current Market Shares: {:.4}", value);
        }
        if let Some(value) = self.projected_market_shares {
            println!("Projected Market Shares: {:.4}", value);
        }
        println!("Dry Run: {}", self.dry_run);
        println!("Submitted: {}", self.submitted);
        if let Some(order_id) = &self.provider_order_id {
            println!("Provider Order ID: {order_id}");
        }
        if !self.validation_errors.is_empty() {
            println!("Validation Errors:");
            for error in &self.validation_errors {
                println!("  - {error}");
            }
        }
        if !self.notes.is_empty() {
            println!("Notes:");
            for note in &self.notes {
                println!("  - {note}");
            }
        }
    }
}

fn format_status(status: MarketStatus) -> &'static str {
    match status {
        MarketStatus::Open => "open",
        MarketStatus::Closed => "closed",
        MarketStatus::Resolved => "resolved",
    }
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }

    let truncated: String = value.chars().take(max.saturating_sub(1)).collect();
    format!("{truncated}...")
}

fn run_config_init(config: &mut AppConfig) -> Result<()> {
    if config.data.default_data_provider.is_none() {
        config.data.default_data_provider = Some("predexon".to_string());
    }
    if config.data.default_execution_venue.is_none() {
        config.data.default_execution_venue = Some("polymarket".to_string());
    }

    if config.data.predexon_api_key.is_none() {
        let value = prompt_secret("Predexon data API key (leave empty to skip)")?;
        if !value.is_empty() {
            config.data.predexon_api_key = Some(value);
        }
    }

    if config.data.predexon_trading_api_key.is_none() {
        let value = prompt_secret("Predexon trading API key (leave empty to skip)")?;
        if !value.is_empty() {
            config.data.predexon_trading_api_key = Some(value);
        }
    }

    if config.data.predexon_user_id.is_none() {
        let value = prompt_secret("Predexon trading user id (leave empty to skip)")?;
        if !value.is_empty() {
            config.data.predexon_user_id = Some(value);
        }
    }

    if config.data.max_order_notional_usdc.is_none() {
        config.data.max_order_notional_usdc = Some(25.0);
    }

    if config.data.max_order_shares.is_none() {
        config.data.max_order_shares = Some(100.0);
    }

    if config.data.max_market_exposure_usdc.is_none() {
        config.data.max_market_exposure_usdc = Some(100.0);
    }

    if config.data.max_market_shares.is_none() {
        config.data.max_market_shares = Some(100.0);
    }

    if config.data.allowed_execution_venues.is_none() {
        config.data.allowed_execution_venues = Some(vec!["polymarket".to_string()]);
    }

    Ok(())
}

fn set_config_field(config: &mut AppConfig, field: &str, value: String) -> Result<()> {
    match field {
        "default_data_provider" => config.data.default_data_provider = Some(value),
        "default_execution_venue" => config.data.default_execution_venue = Some(value),
        "predexon_api_key" => config.data.predexon_api_key = Some(value),
        "predexon_trading_api_key" => config.data.predexon_trading_api_key = Some(value),
        "predexon_user_id" => config.data.predexon_user_id = Some(value),
        "max_order_notional_usdc" => config.data.max_order_notional_usdc = Some(value.parse()?),
        "max_order_shares" => config.data.max_order_shares = Some(value.parse()?),
        "max_market_exposure_usdc" => config.data.max_market_exposure_usdc = Some(value.parse()?),
        "max_market_shares" => config.data.max_market_shares = Some(value.parse()?),
        "allowed_execution_venues" => {
            let venues = value
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
                .collect();
            config.data.allowed_execution_venues = Some(venues);
        }
        other => return Err(AppError::InvalidConfigField(other.to_string()).into()),
    }

    Ok(())
}

fn prompt_secret(prompt: &str) -> Result<String> {
    print!("{prompt}: ");
    io::stdout().flush().context("failed to flush stdout")?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .context("failed to read input")?;
    Ok(input.trim().to_string())
}

fn redact_secret(value: Option<&str>) -> String {
    match value {
        Some(secret) if !secret.is_empty() => {
            if secret.len() <= 8 {
                return "********".to_string();
            }
            format!("{}...{}", &secret[..4], &secret[secret.len() - 4..])
        }
        _ => "-".to_string(),
    }
}

fn map_trade_side(value: CliTradeSide) -> TradeSide {
    match value {
        CliTradeSide::Buy => TradeSide::Buy,
        CliTradeSide::Sell => TradeSide::Sell,
    }
}

fn map_trade_order_type(value: CliTradeOrderType) -> TradeOrderType {
    match value {
        CliTradeOrderType::Limit => TradeOrderType::Limit,
        CliTradeOrderType::Market => TradeOrderType::Market,
    }
}

fn extract_provider_order_id(value: &serde_json::Value) -> Option<String> {
    value
        .get("order_id")
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("orderId").and_then(serde_json::Value::as_str))
        .or_else(|| value.get("id").and_then(serde_json::Value::as_str))
        .or_else(|| {
            value.get("data").and_then(|inner| {
                inner
                    .get("order_id")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| inner.get("orderId").and_then(serde_json::Value::as_str))
                    .or_else(|| inner.get("id").and_then(serde_json::Value::as_str))
            })
        })
        .map(ToString::to_string)
}

fn require_trading_user_id(config: &AppConfig) -> Result<String> {
    config.data.predexon_user_id.clone().ok_or_else(|| {
        anyhow::anyhow!(
            "missing config.predexon_user_id; run `pmx trade account create-user --save` first"
        )
    })
}
