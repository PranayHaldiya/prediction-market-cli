use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Market {
    pub id: String,
    pub venue: VenueId,
    pub title: String,
    pub status: MarketStatus,
    pub condition_id: Option<String>,
    pub slug: Option<String>,
    pub open_interest_usd: Option<f64>,
    pub volume_usd: Option<f64>,
    pub liquidity_usd: Option<f64>,
    pub outcomes: Vec<Outcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub id: String,
    pub label: String,
    pub price: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Orderbook {
    pub market_id: String,
    pub venue: VenueId,
    pub token_id: String,
    pub outcome_label: String,
    pub timestamp_ms: i64,
    pub bids: Vec<OrderbookLevel>,
    pub asks: Vec<OrderbookLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderbookLevel {
    pub price: f64,
    pub size: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MarketQuery {
    pub limit: usize,
    pub search: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OrderbookQuery {
    pub outcome: String,
    pub lookback_hours: u64,
}

#[derive(Debug, Clone)]
pub struct TradePreviewRequest {
    pub market_id: String,
    pub outcome: String,
    pub side: TradeSide,
    pub order_type: TradeOrderType,
    pub size: Option<f64>,
    pub amount: Option<f64>,
    pub price: Option<f64>,
    pub lookback_hours: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradePreview {
    pub market_id: String,
    pub title: String,
    pub venue: VenueId,
    pub outcome: String,
    pub token_id: String,
    pub side: TradeSide,
    pub order_type: TradeOrderType,
    pub input_size: Option<f64>,
    pub input_amount: Option<f64>,
    pub input_price: Option<f64>,
    pub best_bid: Option<f64>,
    pub best_ask: Option<f64>,
    pub estimated_avg_price: Option<f64>,
    pub estimated_shares: Option<f64>,
    pub estimated_usdc: Option<f64>,
    pub immediate_fill_shares: f64,
    pub remaining_shares: Option<f64>,
    pub validation_errors: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingUser {
    pub provider: String,
    pub user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradePlacement {
    pub provider: String,
    pub venue: String,
    pub user_id: String,
    pub market_id: String,
    pub title: String,
    pub outcome: String,
    pub token_id: String,
    pub side: TradeSide,
    pub order_type: TradeOrderType,
    pub size: Option<f64>,
    pub amount: Option<f64>,
    pub price: Option<f64>,
    pub current_market_exposure_usdc: Option<f64>,
    pub projected_market_exposure_usdc: Option<f64>,
    pub current_market_shares: Option<f64>,
    pub projected_market_shares: Option<f64>,
    pub dry_run: bool,
    pub submitted: bool,
    pub validation_errors: Vec<String>,
    pub notes: Vec<String>,
    pub provider_order_id: Option<String>,
    pub raw_response: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingOrder {
    pub order_id: String,
    pub venue: String,
    pub token_id: String,
    pub side: String,
    pub outcome: Option<String>,
    pub amount: Option<String>,
    pub price: Option<String>,
    pub status: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelOrdersResult {
    pub provider: String,
    pub user_id: String,
    pub venue: Option<String>,
    pub cancelled: Option<u64>,
    pub order_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingBalance {
    pub venue: String,
    pub available: String,
    pub locked: String,
    pub total: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingPosition {
    pub venue: String,
    pub token_id: Option<String>,
    pub ticker: Option<String>,
    pub title: String,
    pub outcome: String,
    pub size: String,
    pub status: String,
    pub result: Option<String>,
    pub average_price: Option<String>,
    pub current_price: Option<String>,
    pub current_value: Option<String>,
    pub pnl: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeOrderType {
    Limit,
    Market,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketStatus {
    Open,
    Closed,
    Resolved,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VenueId {
    Polymarket,
    Kalshi,
    Manifold,
    Predexon,
    Bitquery,
}
