use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;

use crate::config::ConfigFile;
use crate::domain::{
    Market, MarketQuery, MarketStatus, Orderbook, OrderbookLevel, OrderbookQuery, Outcome, VenueId,
};
use crate::error::AppError;

use super::{MarketDataProvider, OrderbookProvider};

const BASE_URL: &str = "https://api.predexon.com";

#[derive(Debug, Clone)]
pub struct PredexonProvider {
    client: Client,
    api_key: String,
}

impl PredexonProvider {
    pub fn from_config(config: &ConfigFile) -> Result<Self> {
        let api_key = config
            .predexon_api_key
            .clone()
            .filter(|value| !value.trim().is_empty())
            .ok_or(AppError::MissingApiKey {
                provider: "predexon",
                accepted_envs: "config.predexon_api_key",
            })?;

        Ok(Self {
            client: Client::builder()
                .user_agent("pmx/0.1.0")
                .build()
                .context("failed to build Predexon HTTP client")?,
            api_key,
        })
    }

    fn list_markets_inner(&self, params: &[(&str, String)]) -> Result<Vec<PredexonMarket>> {
        let response = self
            .client
            .get(format!("{BASE_URL}/v2/polymarket/markets"))
            .header("x-api-key", &self.api_key)
            .query(params)
            .send()
            .context("failed to reach Predexon markets endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon markets endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: PredexonMarketsResponse = response
            .json()
            .context("failed to decode Predexon markets response")?;

        Ok(payload.markets)
    }

    fn latest_orderbook_snapshot(
        &self,
        token_id: &str,
        lookback_hours: u64,
    ) -> Result<PredexonOrderbookSnapshot> {
        let end_time_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .context("system time is before unix epoch")?
            .as_millis() as i64;
        let lookback_ms = (lookback_hours.max(1) as i64) * 60 * 60 * 1000;
        let start_time_ms = end_time_ms - lookback_ms;

        let response = self
            .client
            .get(format!("{BASE_URL}/v2/polymarket/orderbooks"))
            .header("x-api-key", &self.api_key)
            .query(&[
                ("token_id", token_id.to_string()),
                ("start_time", start_time_ms.to_string()),
                ("end_time", end_time_ms.to_string()),
                ("limit", "1".to_string()),
            ])
            .send()
            .context("failed to reach Predexon orderbooks endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon orderbooks endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: PredexonOrderbooksResponse = response
            .json()
            .context("failed to decode Predexon orderbooks response")?;

        payload
            .snapshots
            .into_iter()
            .next()
            .ok_or_else(|| AppError::ProviderRequest(format!(
                "no orderbook snapshots found for token '{token_id}' in the last {lookback_hours} hour(s)"
            )).into())
    }
}

impl MarketDataProvider for PredexonProvider {
    fn list_markets(&self, query: &MarketQuery) -> Result<Vec<Market>> {
        let mut params = vec![("status", "open".to_string())];
        params.push(("limit", query.limit.max(1).min(100).to_string()));
        if let Some(search) = &query.search {
            params.push(("search", search.clone()));
        }

        self.list_markets_inner(&params)
            .map(|markets| markets.into_iter().map(Into::into).collect())
    }

    fn get_market(&self, market_id: &str) -> Result<Market> {
        let candidates = [
            ("condition_id", market_id.to_string()),
            ("market_id", market_id.to_string()),
            ("market_slug", market_id.to_string()),
        ];

        for (key, value) in candidates {
            let params = vec![(key, value), ("limit", "1".to_string())];
            let mut markets = self.list_markets_inner(&params)?;
            if let Some(market) = markets.pop() {
                return Ok(market.into());
            }
        }

        Err(AppError::MarketNotFound(market_id.to_string()).into())
    }
}

impl OrderbookProvider for PredexonProvider {
    fn get_orderbook(&self, market_id: &str, query: &OrderbookQuery) -> Result<Orderbook> {
        let market = self.get_market(market_id)?;
        let outcome = market
            .outcomes
            .iter()
            .find(|outcome| outcome.label.eq_ignore_ascii_case(&query.outcome))
            .cloned()
            .ok_or_else(|| {
                AppError::ProviderRequest(format!(
                    "outcome '{}' was not found for market '{}'",
                    query.outcome, market_id
                ))
            })?;

        let snapshot = self.latest_orderbook_snapshot(&outcome.id, query.lookback_hours)?;

        Ok(Orderbook {
            market_id: market.id,
            venue: VenueId::Predexon,
            token_id: outcome.id,
            outcome_label: outcome.label,
            timestamp_ms: snapshot.timestamp,
            bids: snapshot
                .bids
                .into_iter()
                .map(|level| OrderbookLevel {
                    price: level.price,
                    size: level.size,
                })
                .collect(),
            asks: snapshot
                .asks
                .into_iter()
                .map(|level| OrderbookLevel {
                    price: level.price,
                    size: level.size,
                })
                .collect(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct PredexonMarketsResponse {
    markets: Vec<PredexonMarket>,
}

#[derive(Debug, Deserialize)]
struct PredexonMarket {
    #[serde(default)]
    market_id: Option<String>,
    #[serde(default)]
    condition_id: Option<String>,
    #[serde(default)]
    market_slug: Option<String>,
    title: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    total_volume_usd: Option<f64>,
    #[serde(default)]
    volume_usd: Option<f64>,
    #[serde(default)]
    liquidity_usd: Option<f64>,
    #[serde(default)]
    open_interest_usd: Option<f64>,
    #[serde(default)]
    outcomes: Vec<PredexonOutcome>,
}

#[derive(Debug, Deserialize)]
struct PredexonOutcome {
    #[serde(default)]
    token_id: Option<String>,
    label: String,
    #[serde(default)]
    price: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct PredexonOrderbooksResponse {
    snapshots: Vec<PredexonOrderbookSnapshot>,
}

#[derive(Debug, Deserialize)]
struct PredexonOrderbookSnapshot {
    bids: Vec<PredexonBookLevel>,
    asks: Vec<PredexonBookLevel>,
    timestamp: i64,
}

#[derive(Debug, Deserialize)]
struct PredexonBookLevel {
    price: f64,
    size: f64,
}

impl From<PredexonMarket> for Market {
    fn from(value: PredexonMarket) -> Self {
        let id = value
            .condition_id
            .clone()
            .or(value.market_id.clone())
            .or(value.market_slug.clone())
            .unwrap_or_else(|| value.title.clone());

        Self {
            id,
            venue: VenueId::Predexon,
            title: value.title,
            status: match value.status.as_deref() {
                Some("closed") => MarketStatus::Closed,
                Some("resolved") => MarketStatus::Resolved,
                _ => MarketStatus::Open,
            },
            condition_id: value.condition_id,
            slug: value.market_slug,
            open_interest_usd: value.open_interest_usd,
            volume_usd: value.total_volume_usd.or(value.volume_usd),
            liquidity_usd: value.liquidity_usd,
            outcomes: value
                .outcomes
                .into_iter()
                .map(|outcome| Outcome {
                    id: outcome.token_id.unwrap_or_else(|| outcome.label.clone()),
                    label: outcome.label,
                    price: outcome.price,
                })
                .collect(),
        }
    }
}
