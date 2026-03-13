use anyhow::Result;

use crate::domain::{Market, MarketQuery, Orderbook, OrderbookQuery};

pub trait MarketDataProvider {
    fn list_markets(&self, query: &MarketQuery) -> Result<Vec<Market>>;
    fn get_market(&self, market_id: &str) -> Result<Market>;
}

pub trait OrderbookProvider {
    fn get_orderbook(&self, market_id: &str, query: &OrderbookQuery) -> Result<Orderbook>;
}
