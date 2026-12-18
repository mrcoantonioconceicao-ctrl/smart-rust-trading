use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy)]
pub struct RiskInput {
    pub peak_equity: Decimal,
    pub current_equity: Decimal,
    /// Percentual alocado em BTC (ex.: 55.0 para 55%).
    pub exposure_btc_pct: Decimal,
    /// Percentual alocado em ETH (ex.: 45.0 para 45%).
    pub exposure_eth_pct: Decimal,
    pub api_latency_ms: Option<u64>,
    pub max_latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskMetrics {
    /// Drawdown percentual (negativo quando abaixo do pico, ex.: -15.00 para -15%).
    pub max_drawdown_pct: Decimal,
    pub current_exposure_btc_pct: Decimal,
    pub current_exposure_eth_pct: Decimal,
    pub api_latency_ms: Option<u64>,
    pub risk_status: &'static str,
}

impl RiskMetrics {
    pub fn evaluate(input: RiskInput) -> Self {
        let max_drawdown_pct = if input.peak_equity > Decimal::ZERO {
            ((input.current_equity - input.peak_equity) / input.peak_equity) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };

        let critical_dd = Decimal::from(-15);
        let risk_status = match input.api_latency_ms {
            None => "SEM TELEMETRIA DE LATÊNCIA",
            Some(ms) if ms > input.max_latency_ms => "LATÊNCIA ELEVADA",
            Some(_) if max_drawdown_pct <= critical_dd => "DRAWDOWN CRÍTICO",
            Some(_) => "RISCO CONTROLADO",
        };

        Self {
            max_drawdown_pct,
            current_exposure_btc_pct: input.exposure_btc_pct,
            current_exposure_eth_pct: input.exposure_eth_pct,
            api_latency_ms: input.api_latency_ms,
            risk_status,
        }
    }
}
