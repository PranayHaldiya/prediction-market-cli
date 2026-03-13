use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;

use crate::config::ConfigFile;
use crate::domain::{TradeOrderType, TradePreviewRequest, TradeSide, TradingUser};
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
