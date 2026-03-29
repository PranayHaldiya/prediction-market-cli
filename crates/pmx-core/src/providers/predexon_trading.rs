use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;

use crate::config::ConfigFile;
use crate::domain::{
    CancelOrdersResult, TradeOrderType, TradePreviewRequest, TradeSide, TradingBalance,
    TradingOrder, TradingPosition, TradingUser,
};
use crate::error::AppError;

const BASE_URL: &str = "https://trade.predexon.com";

#[derive(Debug, Clone)]
pub struct PredexonTradingClient {
    client: Client,
    api_key: String,
}

impl PredexonTradingClient {
    pub fn from_config(config: &ConfigFile) -> Result<Self> {
        let api_key = config
            .predexon_trading_api_key
            .clone()
            .filter(|value| !value.trim().is_empty())
            .ok_or(AppError::MissingApiKey {
                provider: "predexon_trading",
                accepted_envs: "config.predexon_trading_api_key",
            })?;

        Ok(Self {
            client: Client::builder()
                .user_agent("pmx/0.1.0")
                .build()
                .context("failed to build Predexon trading HTTP client")?,
            api_key,
        })
    }

    pub fn create_user(&self) -> Result<TradingUser> {
        let response = self
            .client
            .post(format!("{BASE_URL}/api/users/create"))
            .header("x-api-key", &self.api_key)
            .send()
            .context("failed to reach Predexon trading create-user endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading create-user endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: CreateUserResponse = response
            .json()
            .context("failed to decode Predexon trading create-user response")?;
        let user_id = payload
            .user_id()
            .ok_or_else(|| {
                AppError::ProviderRequest(
                    "Predexon trading create-user response did not include a user id".to_string(),
                )
            })?
            .to_string();

        Ok(TradingUser {
            provider: "predexon".to_string(),
            user_id,
        })
    }

    pub fn place_order(
        &self,
        user_id: &str,
        token_id: &str,
        request: &TradePreviewRequest,
    ) -> Result<Value> {
        let response = self
            .client
            .post(format!("{BASE_URL}/api/users/{user_id}/orders"))
            .header("x-api-key", &self.api_key)
            .json(&PlaceOrderBody::from_request(token_id, request))
            .send()
            .context("failed to reach Predexon trading place-order endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading place-order endpoint returned {status}: {body}"
            ))
            .into());
        }

        response
            .json()
            .context("failed to decode Predexon trading place-order response")
    }

    pub fn list_orders(&self, user_id: &str, venue: Option<&str>) -> Result<Vec<TradingOrder>> {
        let mut request = self
            .client
            .get(format!("{BASE_URL}/api/users/{user_id}/orders"))
            .header("x-api-key", &self.api_key);
        if let Some(venue) = venue {
            request = request.query(&[("venue", venue)]);
        }

        let response = request
            .send()
            .context("failed to reach Predexon trading get-orders endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading get-orders endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: GetOrdersResponse = response
            .json()
            .context("failed to decode Predexon trading get-orders response")?;
        Ok(payload.orders.into_iter().map(Into::into).collect())
    }

    pub fn get_balance(&self, user_id: &str, venue: Option<&str>) -> Result<Vec<TradingBalance>> {
        let mut request = self
            .client
            .get(format!("{BASE_URL}/api/users/{user_id}/balance"))
            .header("x-api-key", &self.api_key);
        if let Some(venue) = venue {
            request = request.query(&[("venue", venue)]);
        }

        let response = request
            .send()
            .context("failed to reach Predexon trading get-balance endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading get-balance endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: GetBalanceResponse = response
            .json()
            .context("failed to decode Predexon trading get-balance response")?;
        Ok(payload.balances.into_iter().map(Into::into).collect())
    }

    pub fn get_positions(
        &self,
        user_id: &str,
        venue: Option<&str>,
    ) -> Result<Vec<TradingPosition>> {
        let mut request = self
            .client
            .get(format!("{BASE_URL}/api/users/{user_id}/positions"))
            .header("x-api-key", &self.api_key);
        if let Some(venue) = venue {
            request = request.query(&[("venue", venue)]);
        }

        let response = request
            .send()
            .context("failed to reach Predexon trading get-positions endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading get-positions endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: GetPositionsResponse = response
            .json()
            .context("failed to decode Predexon trading get-positions response")?;
        Ok(payload.positions.into_iter().map(Into::into).collect())
    }

    pub fn cancel_order(&self, user_id: &str, order_id: &str) -> Result<CancelOrdersResult> {
        let response = self
            .client
            .delete(format!("{BASE_URL}/api/users/{user_id}/orders/{order_id}"))
            .header("x-api-key", &self.api_key)
            .send()
            .context("failed to reach Predexon trading cancel-order endpoint")?;

        if response.status() != reqwest::StatusCode::NO_CONTENT {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading cancel-order endpoint returned {status}: {body}"
            ))
            .into());
        }

        Ok(CancelOrdersResult {
            provider: "predexon".to_string(),
            user_id: user_id.to_string(),
            venue: Some("polymarket".to_string()),
            cancelled: Some(1),
            order_id: Some(order_id.to_string()),
        })
    }

    pub fn cancel_all_orders(
        &self,
        user_id: &str,
        venue: Option<&str>,
    ) -> Result<CancelOrdersResult> {
        let mut request = self
            .client
            .delete(format!("{BASE_URL}/api/users/{user_id}/orders"))
            .header("x-api-key", &self.api_key);
        if let Some(venue) = venue {
            request = request.query(&[("venue", venue)]);
        }

        let response = request
            .send()
            .context("failed to reach Predexon trading cancel-all-orders endpoint")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(AppError::ProviderRequest(format!(
                "Predexon trading cancel-all-orders endpoint returned {status}: {body}"
            ))
            .into());
        }

        let payload: CancelAllOrdersResponse = response
            .json()
            .context("failed to decode Predexon trading cancel-all-orders response")?;
        Ok(CancelOrdersResult {
            provider: "predexon".to_string(),
            user_id: user_id.to_string(),
            venue: venue.map(ToString::to_string),
            cancelled: payload.cancelled,
            order_id: None,
        })
    }
}

#[derive(Debug, serde::Serialize)]
struct PlaceOrderBody {
    venue: &'static str,
    token_id: String,
    side: &'static str,
    #[serde(rename = "type")]
    order_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    price: Option<f64>,
}

impl PlaceOrderBody {
    fn from_request(token_id: &str, request: &TradePreviewRequest) -> Self {
        Self {
            venue: "polymarket",
            token_id: token_id.to_string(),
            side: match request.side {
                TradeSide::Buy => "buy",
                TradeSide::Sell => "sell",
            },
            order_type: match request.order_type {
                TradeOrderType::Limit => "limit",
                TradeOrderType::Market => "market",
            },
            size: request.size,
            amount: request.amount,
            price: request.price,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GetOrdersResponse {
    #[serde(default)]
    orders: Vec<PredexonOrder>,
}

#[derive(Debug, Deserialize)]
struct PredexonOrder {
    #[serde(default, rename = "orderId")]
    order_id: Option<String>,
    venue: String,
    #[serde(default, rename = "tokenId")]
    token_id: Option<String>,
    side: String,
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    amount: Option<String>,
    #[serde(default)]
    price: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default, rename = "createdAt")]
    created_at: Option<String>,
}

impl From<PredexonOrder> for TradingOrder {
    fn from(value: PredexonOrder) -> Self {
        Self {
            order_id: value.order_id.unwrap_or_else(|| "-".to_string()),
            venue: value.venue,
            token_id: value.token_id.unwrap_or_else(|| "-".to_string()),
            side: value.side,
            outcome: value.outcome,
            amount: value.amount,
            price: value.price,
            status: value.status,
            created_at: value.created_at,
        }
    }
}

#[derive(Debug, Deserialize)]
struct CancelAllOrdersResponse {
    #[serde(default)]
    cancelled: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GetBalanceResponse {
    #[serde(default)]
    balances: Vec<PredexonBalance>,
}

#[derive(Debug, Deserialize)]
struct PredexonBalance {
    venue: String,
    available: String,
    locked: String,
    total: String,
}

impl From<PredexonBalance> for TradingBalance {
    fn from(value: PredexonBalance) -> Self {
        Self {
            venue: value.venue,
            available: value.available,
            locked: value.locked,
            total: value.total,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GetPositionsResponse {
    #[serde(default)]
    positions: Vec<PredexonPosition>,
}

#[derive(Debug, Deserialize)]
struct PredexonPosition {
    venue: String,
    #[serde(default, rename = "tokenId")]
    token_id: Option<String>,
    #[serde(default)]
    ticker: Option<String>,
    title: String,
    outcome: String,
    size: String,
    status: String,
    #[serde(default)]
    result: Option<String>,
    #[serde(default, rename = "averagePrice")]
    average_price: Option<String>,
    #[serde(default, rename = "currentPrice")]
    current_price: Option<String>,
    #[serde(default, rename = "currentValue")]
    current_value: Option<String>,
    #[serde(default)]
    pnl: Option<String>,
}

impl From<PredexonPosition> for TradingPosition {
    fn from(value: PredexonPosition) -> Self {
        Self {
            venue: value.venue,
            token_id: value.token_id,
            ticker: value.ticker,
            title: value.title,
            outcome: value.outcome,
            size: value.size,
            status: value.status,
            result: value.result,
            average_price: value.average_price,
            current_price: value.current_price,
            current_value: value.current_value,
            pnl: value.pnl,
        }
    }
}

#[derive(Debug, Deserialize)]
struct CreateUserResponse {
    #[serde(default)]
    user_id: Option<String>,
    #[serde(default)]
    #[serde(rename = "userId")]
    user_id_camel: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    data: Option<Value>,
}

impl CreateUserResponse {
    fn user_id(&self) -> Option<&str> {
        self.user_id
            .as_deref()
            .or(self.user_id_camel.as_deref())
            .or(self.id.as_deref())
            .or_else(|| {
                self.data.as_ref().and_then(|value| {
                    value
                        .get("user_id")
                        .and_then(Value::as_str)
                        .or_else(|| value.get("userId").and_then(Value::as_str))
                        .or_else(|| value.get("id").and_then(Value::as_str))
                })
            })
    }
}
