use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketMetrics {
    /// RSI entre 0 e 100 (`None` sem histórico suficiente).
    pub rsi: Option<Decimal>,
    /// EMA de 14 períodos (`None` sem histórico suficiente).
    pub ema: Option<Decimal>,
    /// MACD (EMA 12 - EMA 26).
    pub macd: Option<Decimal>,
    /// ATR aproximado pela amplitude absoluta média de 14 períodos.
    pub atr: Option<Decimal>,
    /// VWAP (`None` se volume total for zero ou séries desalinhadas).
    pub vwap: Option<Decimal>,
}

impl MarketMetrics {
    pub fn calculate(prices: &[Decimal], volumes: &[Decimal]) -> Self {
        let ema = Self::ema(prices, 14);
        let ema_fast = Self::ema(prices, 12);
        let ema_slow = Self::ema(prices, 26);
        let macd = match (ema_fast, ema_slow) {
            (Some(f), Some(s)) => Some(f - s),
            _ => None,
        };

        Self {
            rsi: Self::rsi(prices, 14),
            ema,
            macd,
            atr: Self::atr(prices, 14),
            vwap: Self::vwap(prices, volumes),
        }
    }

    fn ema(prices: &[Decimal], period: usize) -> Option<Decimal> {
        if prices.len() < period || period == 0 {
            return None;
        }
        let period_dec = Decimal::from(period);
        let k = Decimal::from(2) / Decimal::from(period + 1);
        let mut ema = prices[..period].iter().copied().sum::<Decimal>() / period_dec;

        for &p in &prices[period..] {
            ema = (p - ema) * k + ema;
        }
        Some(ema)
    }

    fn rsi(prices: &[Decimal], period: usize) -> Option<Decimal> {
        if prices.len() <= period || period == 0 {
            return None;
        }
        let period_dec = Decimal::from(period);
        let period_minus_one = Decimal::from(period - 1);
        let hundred = Decimal::from(100);

        let mut gains = Decimal::ZERO;
        let mut losses = Decimal::ZERO;
        for w in prices.windows(2).take(period) {
            let diff = w[1] - w[0];
            if diff > Decimal::ZERO {
                gains += diff;
            } else {
                losses += -diff;
            }
        }

        let mut avg_gain = gains / period_dec;
        let mut avg_loss = losses / period_dec;

        for w in prices.windows(2).skip(period) {
            let diff = w[1] - w[0];
            let (g, l) = if diff > Decimal::ZERO {
                (diff, Decimal::ZERO)
            } else {
                (Decimal::ZERO, -diff)
            };
            avg_gain = (avg_gain * period_minus_one + g) / period_dec;
            avg_loss = (avg_loss * period_minus_one + l) / period_dec;
        }

        if avg_loss.is_zero() {
            return Some(if avg_gain.is_zero() {
                Decimal::from(50)
            } else {
                hundred
            });
        }

        let rs = avg_gain / avg_loss;
        Some(hundred - (hundred / (Decimal::ONE + rs)))
    }

    fn atr(prices: &[Decimal], period: usize) -> Option<Decimal> {
        if prices.len() <= period || period == 0 {
            return None;
        }
        let start = prices.len() - period - 1;
        let sum_tr: Decimal = prices[start..]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum();
        Some(sum_tr / Decimal::from(period))
    }

    fn vwap(prices: &[Decimal], volumes: &[Decimal]) -> Option<Decimal> {
        if prices.is_empty() || prices.len() != volumes.len() {
            return None;
        }
        let total_vol: Decimal = volumes.iter().copied().sum();
        if total_vol <= Decimal::ZERO {
            return None;
        }
        let notional: Decimal = prices
            .iter()
            .zip(volumes.iter())
            .map(|(p, v)| *p * *v)
            .sum();
        Some(notional / total_vol)
    }
}
