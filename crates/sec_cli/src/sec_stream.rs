use rust_decimal::Decimal;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketEvent {
    pub symbol: String,
    pub price: Decimal,
    pub volume: Decimal,
}

#[derive(Debug, Deserialize)]
struct BinanceTradePayload {
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "p")]
    price: String,
    #[serde(rename = "q")]
    quantity: String,
}

pub struct BinanceStreamClient {
    symbol: String,
}

impl BinanceStreamClient {
    pub fn new(symbol: &str) -> Self {
        Self {
            symbol: symbol.to_uppercase(),
        }
    }

    pub fn stream_url(&self) -> String {
        format!(
            "wss://stream.binance.com:9443/ws/{}@trade",
            self.symbol.to_lowercase()
        )
    }

    /// Faz o parse de um evento JSON real de trade/aggTrade da Binance sem fallback sintético.
    pub fn parse_trade_event(raw_json: &str) -> Result<MarketEvent, String> {
        let payload: BinanceTradePayload =
            serde_json::from_str(raw_json).map_err(|e| format!("JSON inválido: {e}"))?;

        let price = payload
            .price
            .parse::<Decimal>()
            .map_err(|e| format!("Preço decimal inválido: {e}"))?;
        let volume = payload
            .quantity
            .parse::<Decimal>()
            .map_err(|e| format!("Quantidade decimal inválida: {e}"))?;

        if price <= Decimal::ZERO || volume < Decimal::ZERO {
            return Err("Evento de mercado fora do domínio válido".to_string());
        }

        Ok(MarketEvent {
            symbol: payload.symbol,
            price,
            volume,
        })
    }

    /// Consome eventos reais fornecidos por um iterador/leitor externo de frames.
    pub fn consume_frames<I, F>(&self, frames: I, mut on_event: F)
    where
        I: IntoIterator<Item = String>,
        F: FnMut(MarketEvent),
    {
        for raw in frames {
            if let Ok(event) = Self::parse_trade_event(&raw) {
                if event.symbol.eq_ignore_ascii_case(&self.symbol) {
                    on_event(event);
                }
            }
        }
    }

    /// Compatibilidade com o motor: não gera ticks simulados; aguarda integração WebSocket real.
    pub fn connect_and_listen<F>(&self, _on_event: F)
    where
        F: FnMut(f64, f64),
    {
        eprintln!(
            "[sec_stream] Integração WebSocket pendente para {} ({}); nenhum tick simulado é emitido.",
            self.symbol,
            self.stream_url()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_trade_event_with_decimal() {
        let raw = r#"{"s":"BTCUSDT","p":"95000.50","q":"0.015"}"#;
        let ev = BinanceStreamClient::parse_trade_event(raw).unwrap();
        assert_eq!(ev.symbol, "BTCUSDT");
        assert_eq!(ev.price, Decimal::new(9500050, 2));
        assert_eq!(ev.volume, Decimal::new(15, 3));
    }

    #[test]
    fn consume_frames_filters_by_symbol() {
        let client = BinanceStreamClient::new("btcusdt");
        let frames = vec![
            r#"{"s":"ETHUSDT","p":"3200.00","q":"1.0"}"#.to_string(),
            r#"{"s":"BTCUSDT","p":"95100.00","q":"0.25"}"#.to_string(),
        ];
        let mut received = Vec::new();
        client.consume_frames(frames, |ev| received.push(ev.price));
        assert_eq!(received, vec![Decimal::new(9510000, 2)]);
    }
}
