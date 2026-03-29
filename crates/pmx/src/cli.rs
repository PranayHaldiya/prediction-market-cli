use clap::{Parser, Subcommand, ValueEnum};
use pmx_core::output::OutputMode;

#[derive(Debug, Parser)]
#[command(name = "pmx")]
#[command(about = "Prediction market CLI and automation runtime")]
pub struct Cli {
    #[arg(long, short = 'o', value_enum, default_value_t = OutputMode::Table)]
    pub output: OutputMode,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    Venues {
        #[command(subcommand)]
        command: VenueCommands,
    },
    Markets {
        #[command(subcommand)]
        command: MarketCommands,
    },
    Orderbook {
        #[command(subcommand)]
        command: OrderbookCommands,
    },
    Trade {
        #[command(subcommand)]
        command: TradeCommands,
    },
    ConfigPath,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommands {
    Init,
    Show,
    Set { field: String, value: String },
}

#[derive(Debug, Subcommand)]
pub enum VenueCommands {
    List,
}

#[derive(Debug, Subcommand)]
pub enum MarketCommands {
    List {
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[arg(long)]
        search: Option<String>,
    },
    Get {
        market_id: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum OrderbookCommands {
    Get {
        market_id: String,
        #[arg(long, default_value = "Yes")]
        outcome: String,
        #[arg(long, default_value_t = 24)]
        lookback_hours: u64,
    },
}

#[derive(Debug, Subcommand)]
pub enum TradeCommands {
    Account {
        #[command(subcommand)]
        command: TradeAccountCommands,
    },
    Balance {
        #[arg(long)]
        venue: Option<String>,
    },
    Positions {
        #[arg(long)]
        venue: Option<String>,
    },
    Orders {
        #[command(subcommand)]
        command: TradeOrdersCommands,
    },
    Preview {
        market_id: String,
        #[arg(long, default_value = "Yes")]
        outcome: String,
        #[arg(long, value_enum)]
        side: CliTradeSide,
        #[arg(long = "type", value_enum)]
        order_type: CliTradeOrderType,
        #[arg(long)]
        size: Option<f64>,
        #[arg(long)]
        amount: Option<f64>,
        #[arg(long)]
        price: Option<f64>,
        #[arg(long, default_value_t = 24)]
        lookback_hours: u64,
    },
    Place {
        market_id: String,
        #[arg(long, default_value = "Yes")]
        outcome: String,
        #[arg(long, value_enum)]
        side: CliTradeSide,
        #[arg(long = "type", value_enum)]
        order_type: CliTradeOrderType,
        #[arg(long)]
        size: Option<f64>,
        #[arg(long)]
        amount: Option<f64>,
        #[arg(long)]
        price: Option<f64>,
        #[arg(long, default_value_t = 24)]
        lookback_hours: u64,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum TradeAccountCommands {
    Show,
    CreateUser {
        #[arg(long)]
        save: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum TradeOrdersCommands {
    List {
        #[arg(long)]
        venue: Option<String>,
    },
    Cancel {
        order_id: String,
    },
    CancelAll {
        #[arg(long)]
        venue: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliTradeSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliTradeOrderType {
    Limit,
    Market,
}
