use crate::sec_indicators::MarketMetrics;
use crate::sec_stream::BinanceStreamClient;
use rust_decimal::Decimal;

pub struct NolanEngine {
    symbol: String,
}

impl NolanEngine {
    pub fn new(symbol: &str) -> Self {
        Self {
            symbol: symbol.to_string(),
        }
    }

    pub fn run_live_loop(&self) {
        self.run();
    }

    pub fn run(&self) {
        let client = BinanceStreamClient::new(&self.symbol);
        let mut prices: Vec<Decimal> = Vec::new();
        let mut volumes: Vec<Decimal> = Vec::new();

        client.connect_and_listen(|price, volume| {
            let price_dec = match Decimal::try_from(price) {
                Ok(v) => v,
                Err(_) => return,
            };
            let volume_dec = match Decimal::try_from(volume) {
                Ok(v) => v,
                Err(_) => return,
            };

            prices.push(price_dec);
            volumes.push(volume_dec);

            let metrics = MarketMetrics::calculate(&prices, &volumes);
            let fmt_opt = |opt: Option<Decimal>| match opt {
                Some(v) => format!("{:.2}", v.round_dp(2)),
                None => "N/A".to_string(),
            };
            let fmt_rsi = match metrics.rsi {
                Some(v) => format!("{:.1}", v.round_dp(1)),
                None => "N/A".to_string(),
            };

            println!(
                "📊 [Event] Preço: ${:.2} | Vol: {:.2} | EMA: ${} | RSI: {} | MACD: {} | ATR: {} | VWAP: ${}",
                price_dec.round_dp(2),
                volume_dec.round_dp(2),
                fmt_opt(metrics.ema),
                fmt_rsi,
                fmt_opt(metrics.macd),
                fmt_opt(metrics.atr),
                fmt_opt(metrics.vwap),
            );
        });
    }
}
