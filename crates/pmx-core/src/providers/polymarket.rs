use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;

use crate::domain::{
    Market, MarketQuery, MarketStatus, Orderbook, OrderbookLevel, OrderbookQuery, Outcome, VenueId,
};
use crate::error::AppError;

use super::{MarketDataProvider, OrderbookProvider};

const GAMMA_URL: &str = "https://gamma-api.polymarket.com";
const CLOB_URL: &str = "https://clob.polymarket.com";

#[derive(Debug, Clone)]
pub struct PolymarketProvider {
    client: Client,
}

impl PolymarketProvider {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .user_agent("pmx/0.1.0")
                .build()
                .context("failed to build Polymarket HTTP client")?,
        })
    }

    fn list_markets_inner(&self, params: &[(&str, String)]) -> Result<Vec<PolymarketMarket>> {
        let response = self
            .client
            .get(format!("{GAMMA_URL}/markets"))
            .query(params)
            .send()
            .context("failed to reach Polymarket Gamma markets endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Polymarket Gamma markets endpoint returned {status}: {body}"
            ))
            .into());
        }

        response
            .json()
            .context("failed to decode Polymarket Gamma markets response")
    }

    fn get_market_by_numeric_id(&self, market_id: &str) -> Result<PolymarketMarket> {
        let response = self
            .client
            .get(format!("{GAMMA_URL}/markets/{market_id}"))
            .send()
            .context("failed to reach Polymarket Gamma get-market-by-id endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Polymarket Gamma get-market-by-id endpoint returned {status}: {body}"
            ))
            .into());
        }

        response
            .json()
            .context("failed to decode Polymarket Gamma get-market-by-id response")
    }

    fn get_market_by_slug(&self, slug: &str) -> Result<PolymarketMarket> {
        let response = self
            .client
            .get(format!("{GAMMA_URL}/markets/slug/{slug}"))
            .send()
            .context("failed to reach Polymarket Gamma get-market-by-slug endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Polymarket Gamma get-market-by-slug endpoint returned {status}: {body}"
            ))
            .into());
        }

        response
            .json()
            .context("failed to decode Polymarket Gamma get-market-by-slug response")
    }

    fn get_market_by_condition_id(&self, condition_id: &str) -> Result<PolymarketMarket> {
        let mut markets = self.list_markets_inner(&[
            ("condition_ids", condition_id.to_string()),
            ("limit", "1".to_string()),
        ])?;
        markets
            .pop()
            .ok_or_else(|| AppError::MarketNotFound(condition_id.to_string()).into())
    }

    fn get_book(&self, token_id: &str) -> Result<PolymarketBook> {
        let response = self
            .client
            .get(format!("{CLOB_URL}/book"))
            .query(&[("token_id", token_id)])
            .send()
            .context("failed to reach Polymarket CLOB book endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Polymarket CLOB book endpoint returned {status}: {body}"
            ))
            .into());
        }

        response
            .json()
            .context("failed to decode Polymarket CLOB book response")
    }
}

impl MarketDataProvider for PolymarketProvider {
    fn list_markets(&self, query: &MarketQuery) -> Result<Vec<Market>> {
        let mut params = vec![
            ("active", "true".to_string()),
            ("closed", "false".to_string()),
            ("limit", query.limit.max(1).min(100).to_string()),
        ];
        if let Some(search) = &query.search {
            params.push(("slug", search.clone()));
        }

        let mut markets: Vec<Market> = self
            .list_markets_inner(&params)?
            .into_iter()
            .map(Into::into)
            .collect();

        if let Some(search) = &query.search {
            let search = search.to_ascii_lowercase();
            markets.retain(|market| {
                market.title.to_ascii_lowercase().contains(&search)
                    || market
                        .slug
                        .as_deref()
                        .map(|slug| slug.eq_ignore_ascii_case(&search))
                        .unwrap_or(false)
                    || market.id.eq_ignore_ascii_case(&search)
                    || market
                        .condition_id
                        .as_deref()
                        .map(|id| id.eq_ignore_ascii_case(&search))
                        .unwrap_or(false)
            });
        }

        Ok(markets)
    }

    fn get_market(&self, market_id: &str) -> Result<Market> {
        let market = if market_id.chars().all(|ch| ch.is_ascii_digit()) {
            self.get_market_by_numeric_id(market_id)?
        } else if market_id.starts_with("0x") {
            self.get_market_by_condition_id(market_id)?
        } else {
            self.get_market_by_slug(market_id)?
        };

        Ok(market.into())
    }
}

impl OrderbookProvider for PolymarketProvider {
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

        let book = self.get_book(&outcome.id)?;
        let mut bids: Vec<OrderbookLevel> = book
            .bids
            .into_iter()
            .map(|level| OrderbookLevel {
                price: parse_decimal(&level.price),
                size: parse_decimal(&level.size),
            })
            .collect();
        bids.sort_by(|left, right| right.price.total_cmp(&left.price));

        let mut asks: Vec<OrderbookLevel> = book
            .asks
            .into_iter()
            .map(|level| OrderbookLevel {
                price: parse_decimal(&level.price),
                size: parse_decimal(&level.size),
            })
            .collect();
        asks.sort_by(|left, right| left.price.total_cmp(&right.price));

        Ok(Orderbook {
            market_id: market.id,
            venue: VenueId::Polymarket,
            token_id: outcome.id,
            outcome_label: outcome.label,
            timestamp_ms: parse_timestamp_ms(book.timestamp.as_deref()),
            bids,
            asks,
        })
    }
}

#[derive(Debug, Deserialize)]
struct PolymarketMarket {
    id: serde_json::Value,
    #[serde(default)]
    question: Option<String>,
    #[serde(rename = "conditionId")]
    condition_id: String,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    #[serde(rename = "volumeNum")]
    volume_num: Option<f64>,
    #[serde(default)]
    #[serde(rename = "liquidityNum")]
    liquidity_num: Option<f64>,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    closed: Option<bool>,
    #[serde(default)]
    #[serde(rename = "acceptingOrders")]
    accepting_orders: Option<bool>,
    #[serde(default)]
    outcomes: Option<String>,
    #[serde(default)]
    #[serde(rename = "shortOutcomes")]
    short_outcomes: Option<String>,
    #[serde(default)]
    #[serde(rename = "outcomePrices")]
    outcome_prices: Option<String>,
    #[serde(default)]
    #[serde(rename = "clobTokenIds")]
    clob_token_ids: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PolymarketBook {
    #[serde(default)]
    timestamp: Option<String>,
    bids: Vec<PolymarketBookLevel>,
    asks: Vec<PolymarketBookLevel>,
}

#[derive(Debug, Deserialize)]
struct PolymarketBookLevel {
    price: String,
    size: String,
}

impl From<PolymarketMarket> for Market {
    fn from(value: PolymarketMarket) -> Self {
        let outcome_labels = parse_json_vec(value.outcomes.as_deref());
        let short_labels = parse_json_vec(value.short_outcomes.as_deref());
        let outcome_prices = parse_json_vec(value.outcome_prices.as_deref());
        let token_ids = parse_json_vec(value.clob_token_ids.as_deref());

        let labels = if !short_labels.is_empty() {
            short_labels
        } else {
            outcome_labels
        };

        let outcomes = labels
            .iter()
            .enumerate()
            .map(|(index, label)| Outcome {
                id: token_ids
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| label.to_string()),
                label: label.to_string(),
                price: outcome_prices
                    .get(index)
                    .and_then(|value| value.parse::<f64>().ok()),
            })
            .collect();

        let status = if value.closed.unwrap_or(false) {
            MarketStatus::Closed
        } else if value.active.unwrap_or(false) || value.accepting_orders.unwrap_or(false) {
            MarketStatus::Open
        } else {
            MarketStatus::Closed
        };

        Self {
            id: stringify_json_value(&value.id).unwrap_or_else(|| value.condition_id.clone()),
            venue: VenueId::Polymarket,
            title: value.question.unwrap_or_else(|| value.condition_id.clone()),
            status,
            condition_id: Some(value.condition_id),
            slug: value.slug,
            open_interest_usd: None,
            volume_usd: value.volume_num,
            liquidity_usd: value.liquidity_num,
            outcomes,
        }
    }
}

fn parse_json_vec(raw: Option<&str>) -> Vec<String> {
    raw.and_then(|value| serde_json::from_str::<Vec<String>>(value).ok())
        .unwrap_or_default()
}

fn parse_decimal(raw: &str) -> f64 {
    raw.parse::<f64>().unwrap_or(0.0)
}

fn parse_timestamp_ms(raw: Option<&str>) -> i64 {
    raw.and_then(|value| value.parse::<i64>().ok())
        .map(|value| {
            if value > 1_000_000_000_000 {
                value
            } else {
                value * 1000
            }
        })
        .unwrap_or(0)
}

fn stringify_json_value(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value.clone()),
        serde_json::Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}
