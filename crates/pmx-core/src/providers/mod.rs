mod catalog;
mod predexon;
mod predexon_trading;
mod traits;

use anyhow::Result;

use crate::config::ConfigFile;
use crate::domain::{Market, MarketQuery, Orderbook, OrderbookQuery};
use crate::error::AppError;

pub use catalog::{ProviderCatalog, ProviderDescriptor};
pub use predexon::PredexonProvider;
pub use predexon_trading::PredexonTradingClient;
pub use traits::{MarketDataProvider, OrderbookProvider};

#[derive(Debug, Clone)]
pub enum DataProvider {
    Predexon(PredexonProvider),
}

impl DataProvider {
    pub fn from_config(config: &ConfigFile) -> Result<Self> {
        match config
            .default_data_provider
            .as_deref()
            .unwrap_or("predexon")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "predexon" => Ok(Self::Predexon(PredexonProvider::from_config(config)?)),
            other => Err(AppError::ProviderUnavailable(other.to_string()).into()),
        }
    }
}

impl MarketDataProvider for DataProvider {
    fn list_markets(&self, query: &MarketQuery) -> Result<Vec<Market>> {
        match self {
            Self::Predexon(provider) => provider.list_markets(query),
        }
    }

    fn get_market(&self, market_id: &str) -> Result<Market> {
        match self {
            Self::Predexon(provider) => provider.get_market(market_id),
        }
    }
}

impl OrderbookProvider for DataProvider {
    fn get_orderbook(&self, market_id: &str, query: &OrderbookQuery) -> Result<Orderbook> {
        match self {
            Self::Predexon(provider) => provider.get_orderbook(market_id, query),
        }
    }
}
