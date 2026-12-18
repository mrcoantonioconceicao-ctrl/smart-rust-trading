use rust_decimal::Decimal;
use serde::Deserialize;
use std::time::Duration;

const BINANCE_BASE_URL: &str = "https://api.binance.com/api/v3/ticker/price";

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct BinanceTicker {
    symbol: String,
    price: String,
}

/// Símbolos de mercado válidos: alfanuméricos, opcionalmente com uma barra (ex: BTCUSDT, BTC/USDT).
/// Bloqueia injeção de parâmetros de consulta e path traversal na URL da API.
pub fn validate_symbol(symbol: &str) -> Result<(), String> {
    if symbol.is_empty() || symbol.len() > 20 {
        return Err(format!("Símbolo inválido: {}", symbol));
    }
    for ch in symbol.chars() {
        if !ch.is_ascii_alphanumeric() && ch != '/' {
            return Err(format!("Símbolo contém caracteres não permitidos: {}", symbol));
        }
    }
    Ok(())
}

/// Constrói a URL do stream WebSocket público de trades para o par validado.
pub fn build_trade_stream_url(symbol: &str) -> Result<String, String> {
    validate_symbol(symbol)?;
    let normalized = symbol.replace('/', "").to_lowercase();
    Ok(format!("wss://stream.binance.com:9443/ws/{}@trade", normalized))
}

/// Consulta o preço spot real na API pública da Binance com aritmética decimal exata.
pub async fn fetch_ticker_price(symbol: &str) -> Result<Decimal, Box<dyn std::error::Error + Send + Sync>> {
    validate_symbol(symbol)?;

    let url = format!("{}?symbol={}", BINANCE_BASE_URL, symbol);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;

    let response = client.get(&url).send().await?;
    if !response.status().is_success() {
        return Err(format!("Erro na API da Binance: Status {}", response.status()).into());
    }

    let ticker: BinanceTicker = response.json().await?;
    let price = ticker.price.parse::<Decimal>()?;
    if price <= Decimal::ZERO {
        return Err("Preço retornado pela Binance fora do domínio válido".into());
    }

    Ok(price)
}
