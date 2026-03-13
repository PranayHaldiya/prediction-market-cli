use crate::domain::{
    Market, Orderbook, TradeOrderType, TradePreview, TradePreviewRequest, TradeSide,
};

const MIN_MARKET_BUY_USDC: f64 = 1.0;
const MIN_LIMIT_SHARES: f64 = 5.0;
const MIN_PRICE: f64 = 0.01;
const MAX_PRICE: f64 = 0.99;
const TICK_SIZE: f64 = 0.01;

pub fn preview_trade(
    request: &TradePreviewRequest,
    market: &Market,
    orderbook: &Orderbook,
) -> TradePreview {
    let best_bid = orderbook.bids.first().map(|level| level.price);
    let best_ask = orderbook.asks.first().map(|level| level.price);

    let mut validation_errors = Vec::new();
    let mut notes = vec![
        "preview uses the latest historical orderbook snapshot, not a live matching engine quote"
            .to_string(),
        format!("orderbook snapshot timestamp_ms={}", orderbook.timestamp_ms),
    ];

    validate_trade_request(request, &mut validation_errors);

    let mut estimated_avg_price = None;
    let mut estimated_shares = None;
    let mut estimated_usdc = None;
    let mut immediate_fill_shares = 0.0;
    let mut remaining_shares = None;

    match (request.side, request.order_type) {
        (TradeSide::Buy, TradeOrderType::Market) => {
            if let Some(amount) = request.amount {
                let (shares, cost, filled) = simulate_buy_market(amount, &orderbook.asks);
                estimated_shares = Some(shares);
                estimated_usdc = Some(cost);
                immediate_fill_shares = filled;
                estimated_avg_price = if shares > 0.0 {
                    Some(cost / shares)
                } else {
                    None
                };
                if cost < amount {
                    notes.push(
                        "insufficient ask liquidity to spend the full amount in the preview window"
                            .to_string(),
                    );
                }
            }
        }
        (TradeSide::Sell, TradeOrderType::Market) => {
            if let Some(size) = request.size {
                let (shares, proceeds) = simulate_sell_market(size, &orderbook.bids);
                estimated_shares = Some(shares);
                estimated_usdc = Some(proceeds);
                immediate_fill_shares = shares;
                remaining_shares = Some((size - shares).max(0.0));
                estimated_avg_price = if shares > 0.0 {
                    Some(proceeds / shares)
                } else {
                    None
                };
                if shares < size {
                    notes.push("insufficient bid liquidity to fill the full sell size in the preview window".to_string());
                }
            }
        }
        (TradeSide::Buy, TradeOrderType::Limit) => {
            if let (Some(size), Some(price)) = (request.size, request.price) {
                estimated_shares = Some(size);
                estimated_usdc = Some(size * price);
                estimated_avg_price = Some(price);
                if crosses_buy_book(price, &orderbook.asks) {
                    let (shares, cost, _) = simulate_buy_limit(size, price, &orderbook.asks);
                    immediate_fill_shares = shares;
                    remaining_shares = Some((size - shares).max(0.0));
                    notes.push(
                        "limit buy crosses the current ask book and may execute immediately"
                            .to_string(),
                    );
                    if shares > 0.0 {
                        estimated_avg_price = Some(cost / shares);
                    }
                } else {
                    remaining_shares = Some(size);
                    notes.push("limit buy does not cross current asks; preview assumes it rests on the book".to_string());
                }
            }
        }
        (TradeSide::Sell, TradeOrderType::Limit) => {
            if let (Some(size), Some(price)) = (request.size, request.price) {
                estimated_shares = Some(size);
                estimated_usdc = Some(size * price);
                estimated_avg_price = Some(price);
                if crosses_sell_book(price, &orderbook.bids) {
                    let (shares, proceeds) = simulate_sell_limit(size, price, &orderbook.bids);
                    immediate_fill_shares = shares;
                    remaining_shares = Some((size - shares).max(0.0));
                    notes.push(
                        "limit sell crosses the current bid book and may execute immediately"
                            .to_string(),
                    );
                    if shares > 0.0 {
                        estimated_avg_price = Some(proceeds / shares);
                    }
                } else {
                    remaining_shares = Some(size);
                    notes.push("limit sell does not cross current bids; preview assumes it rests on the book".to_string());
                }
            }
        }
    }

    TradePreview {
        market_id: market.id.clone(),
        title: market.title.clone(),
        venue: market.venue,
        outcome: orderbook.outcome_label.clone(),
        token_id: orderbook.token_id.clone(),
        side: request.side,
        order_type: request.order_type,
        input_size: request.size,
        input_amount: request.amount,
        input_price: request.price,
        best_bid,
        best_ask,
        estimated_avg_price,
        estimated_shares,
        estimated_usdc,
        immediate_fill_shares,
        remaining_shares,
        validation_errors,
        notes,
    }
}

pub fn validate_trade_request(request: &TradePreviewRequest, errors: &mut Vec<String>) {
    match (request.side, request.order_type) {
        (TradeSide::Buy, TradeOrderType::Market) => {
            if request.amount.is_none() {
                errors.push("market buy requires --amount".to_string());
            }
            if request.size.is_some() {
                errors.push("market buy does not accept --size".to_string());
            }
            if request.price.is_some() {
                errors.push("market order does not accept --price".to_string());
            }
            if let Some(amount) = request.amount {
                if amount <= MIN_MARKET_BUY_USDC {
                    errors.push("market buy amount must be greater than 1 USDC".to_string());
                }
            }
        }
        (TradeSide::Sell, TradeOrderType::Market) => {
            if request.size.is_none() {
                errors.push("market sell requires --size".to_string());
            }
            if request.amount.is_some() {
                errors.push("market sell does not accept --amount".to_string());
            }
            if request.price.is_some() {
                errors.push("market order does not accept --price".to_string());
            }
        }
        (_, TradeOrderType::Limit) => {
            if request.size.is_none() {
                errors.push("limit order requires --size".to_string());
            }
            if request.price.is_none() {
                errors.push("limit order requires --price".to_string());
            }
            if request.amount.is_some() {
                errors.push("limit order does not accept --amount".to_string());
            }
            if let Some(size) = request.size {
                if size <= MIN_LIMIT_SHARES {
                    errors.push("limit order size must be greater than 5 shares".to_string());
                }
            }
            if let Some(price) = request.price {
                if !(MIN_PRICE..=MAX_PRICE).contains(&price) {
                    errors.push("limit price must be between 0.01 and 0.99".to_string());
                }
                if !is_tick_aligned(price) {
                    errors.push("limit price must align to tick size 0.01".to_string());
                }
            }
        }
    }
}

fn is_tick_aligned(price: f64) -> bool {
    let ticks = price / TICK_SIZE;
    (ticks.round() - ticks).abs() < 1e-9
}

fn simulate_buy_market(amount: f64, asks: &[crate::domain::OrderbookLevel]) -> (f64, f64, f64) {
    let mut remaining_amount = amount;
    let mut bought_shares = 0.0;
    let mut spent = 0.0;

    for level in asks {
        if remaining_amount <= 0.0 {
            break;
        }
        if level.price <= 0.0 {
            continue;
        }

        let max_cost = level.size * level.price;
        let take_cost = remaining_amount.min(max_cost);
        let take_shares = take_cost / level.price;

        bought_shares += take_shares;
        spent += take_cost;
        remaining_amount -= take_cost;
    }

    (bought_shares, spent, bought_shares)
}

fn simulate_sell_market(size: f64, bids: &[crate::domain::OrderbookLevel]) -> (f64, f64) {
    let mut remaining_size = size;
    let mut sold_shares = 0.0;
    let mut proceeds = 0.0;

    for level in bids {
        if remaining_size <= 0.0 {
            break;
        }

        let take_shares = remaining_size.min(level.size);
        sold_shares += take_shares;
        proceeds += take_shares * level.price;
        remaining_size -= take_shares;
    }

    (sold_shares, proceeds)
}

fn simulate_buy_limit(
    size: f64,
    limit_price: f64,
    asks: &[crate::domain::OrderbookLevel],
) -> (f64, f64, f64) {
    let mut remaining_size = size;
    let mut bought_shares = 0.0;
    let mut spent = 0.0;

    for level in asks {
        if remaining_size <= 0.0 || level.price > limit_price {
            break;
        }
        let take_shares = remaining_size.min(level.size);
        bought_shares += take_shares;
        spent += take_shares * level.price;
        remaining_size -= take_shares;
    }

    (bought_shares, spent, bought_shares)
}

fn simulate_sell_limit(
    size: f64,
    limit_price: f64,
    bids: &[crate::domain::OrderbookLevel],
) -> (f64, f64) {
    let mut remaining_size = size;
    let mut sold_shares = 0.0;
    let mut proceeds = 0.0;

    for level in bids {
        if remaining_size <= 0.0 || level.price < limit_price {
            break;
        }
        let take_shares = remaining_size.min(level.size);
        sold_shares += take_shares;
        proceeds += take_shares * level.price;
        remaining_size -= take_shares;
    }

    (sold_shares, proceeds)
}

fn crosses_buy_book(price: f64, asks: &[crate::domain::OrderbookLevel]) -> bool {
    asks.first().is_some_and(|best| price >= best.price)
}

fn crosses_sell_book(price: f64, bids: &[crate::domain::OrderbookLevel]) -> bool {
    bids.first().is_some_and(|best| price <= best.price)
}
