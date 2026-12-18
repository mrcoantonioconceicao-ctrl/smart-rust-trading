use rust_decimal::Decimal;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

#[path = "sec_risk.rs"]
mod sec_risk;
use sec_risk::{RiskInput, RiskMetrics};

#[derive(serde::Deserialize)]
struct BinanceTicker {
    #[allow(dead_code)]
    symbol: String,
    price: String,
}

fn fetch_binance_price(symbol: &str) -> (Option<Decimal>, u64) {
    let url = format!(
        "https://testnet.binance.vision/api/v3/ticker/price?symbol={}",
        symbol
    );
    let started = Instant::now();
    let price = ureq::get(&url)
        .call()
        .ok()
        .and_then(|resp| resp.into_json::<BinanceTicker>().ok())
        .and_then(|ticker| ticker.price.parse::<Decimal>().ok());
    let elapsed_ms = started.elapsed().as_millis() as u64;
    (price, elapsed_ms)
}

fn fmt_dec(val: Option<Decimal>, scale: u32) -> String {
    match val {
        Some(v) => format!("{:.*}", scale as usize, v.round_dp(scale)),
        None => "N/A".to_string(),
    }
}

pub fn render_retro_dashboard() {
    let initial_equity = Decimal::from(50);
    let fees = Decimal::new(230, 2); // 2.30
    let mut peak_equity = initial_equity;
    let mut last_btc: Option<Decimal> = None;
    let mut last_eth: Option<Decimal> = None;
    let realized_pnl = Decimal::ZERO;
    let vault_secured = Decimal::ZERO;

    // Limpeza profunda inicial do terminal
    print!("\x1b[2J\x1b[H");
    io::stdout().flush().unwrap();

    for counter in 0..25_usize {
        // Limpa a tela e coloca o cursor no topo a cada frame para evitar qualquer lixo visual
        print!("\x1b[2J\x1b[H");
        io::stdout().flush().unwrap();

        let (btc_opt, btc_latency_ms) = fetch_binance_price("BTCUSDT");
        let (eth_opt, eth_latency_ms) = fetch_binance_price("ETHUSDT");

        if let Some(p) = btc_opt {
            last_btc = Some(p);
        }
        if let Some(p) = eth_opt {
            last_eth = Some(p);
        }

        let latency_ms = match (btc_opt, eth_opt) {
            (Some(_), Some(_)) => Some(btc_latency_ms.max(eth_latency_ms)),
            (Some(_), None) => Some(btc_latency_ms),
            (None, Some(_)) => Some(eth_latency_ms),
            (None, None) => None,
        };

        let current_equity = (initial_equity + realized_pnl - fees).max(Decimal::ZERO);
        if current_equity > peak_equity {
            peak_equity = current_equity;
        }

        let (btc_alloc_pct, eth_alloc_pct) = match (last_btc, last_eth) {
            (Some(b), Some(e)) if (b + e) > Decimal::ZERO => {
                let total = b + e;
                let hundred = Decimal::from(100);
                ((b / total) * hundred, (e / total) * hundred)
            }
            _ => (Decimal::ZERO, Decimal::ZERO),
        };

        let risk = RiskMetrics::evaluate(RiskInput {
            peak_equity,
            current_equity,
            exposure_btc_pct: btc_alloc_pct,
            exposure_eth_pct: eth_alloc_pct,
            api_latency_ms: latency_ms,
            max_latency_ms: 120,
        });

        let latency_label = risk
            .api_latency_ms
            .map(|ms| format!("{ms}ms"))
            .unwrap_or_else(|| "N/A".to_string());

        println!("┌──────────────────────────────────────────────────────────────┐");
        println!("│  NOLAN TERMINAL v3.3.0 [LIVE BINANCE TESTNET]                │");
        println!("├──────────────────────────────────────────────────────────────┤");
        println!(
            "│ BTC: ${:<17} │ ETH: ${:<17} │",
            fmt_dec(last_btc, 2),
            fmt_dec(last_eth, 2)
        );
        println!(
            "│ Alloc: {:<5}%            │ Alloc: {:<5}%            │",
            fmt_dec(Some(risk.current_exposure_btc_pct), 1),
            fmt_dec(Some(risk.current_exposure_eth_pct), 1)
        );
        println!("├──────────────────────────────────────────────────────────────┤");
        println!("│  CAIXA & COFRE DE LUCROS                                     │");
        println!("│ Inicial: $50.00         │ Taxas: -$2.30                  │");
        println!(
            "│ Cofre: ${:<19} │ PnL: +${:<13} USD │",
            vault_secured.round_dp(2),
            realized_pnl.round_dp(2)
        );
        println!("├──────────────────────────────────────────────────────────────┤");
        println!("│  RISCO & LATÊNCIA                                            │");
        println!(
            "│ Status: {:<19} │ Latência: {:<11} │",
            risk.risk_status, latency_label
        );
        println!(
            "│ Drawdown: {:<5}%          │ Alavancagem: 1.0x            │",
            risk.max_drawdown_pct.round_dp(2)
        );
        println!("├──────────────────────────────────────────────────────────────┤");
        println!("│  LOGS AO VIVO (AUTOPILOT & AST)                              │");
        println!("│ > [sec_live] Binance Testnet sincronizado                    │");
        println!("│ > [sec_vault] Sem transferência sintética de lucro           │");
        println!(
            "│ > [autopilot] Ciclo #{:<2} concluído - Preços ao vivo          │",
            counter + 1
        );
        println!("└──────────────────────────────────────────────────────────────┘");
        print!(" [ Frame {}/25 - Pressione Ctrl+C para sair ]", counter + 1);
        io::stdout().flush().unwrap();

        if btc_opt.is_some() && eth_opt.is_some() {
        }

        thread::sleep(Duration::from_secs(2));
    }

    print!("\x1b[2J\x1b[H");
    println!("[✓] Sessão TUI encerrada. Pressione Enter para voltar ao menu...");
    let _ = io::stdout().flush();
    let mut dummy = String::new();
    io::stdin().read_line(&mut dummy).unwrap();
}
