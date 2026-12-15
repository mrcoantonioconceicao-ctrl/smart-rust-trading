use thiserror::Error;

pub const AMOUNT_SCALE: i128 = 100_000_000; // 10^8

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExecutionError {
    #[error("Ativo de negociação vazio ou inválido")]
    InvalidAsset,
    #[error("Quantidade inválida ou não positiva")]
    InvalidAmount,
    #[error("Valor numérico fora do intervalo ou não finito")]
    InvalidNumericValue,
    #[error("Execução real ainda não configurada com credenciais e conexão válidas")]
    LiveExecutionNotConfigured,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRequest {
    pub asset: String,
    pub side: String,
    pub quantity_scaled: i128,
}

impl OrderRequest {
    pub fn new(asset: &str, side: &str, amount_f64: f64) -> Result<Self, ExecutionError> {
        if asset.trim().is_empty() || side.trim().is_empty() {
            return Err(ExecutionError::InvalidAsset);
        }
        if !amount_f64.is_finite() {
            return Err(ExecutionError::InvalidNumericValue);
        }
        let scaled = (amount_f64 * (AMOUNT_SCALE as f64)).round();
        if !scaled.is_finite() || scaled <= 0.0 {
            return Err(ExecutionError::InvalidAmount);
        }
        Ok(Self {
            asset: asset.trim().to_string(),
            side: side.trim().to_string(),
            quantity_scaled: scaled as i128,
        })
    }
}

pub struct ExecutionManager {
    live_enabled: bool,
}

impl Default for ExecutionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionManager {
    pub fn new() -> Self {
        Self {
            live_enabled: false,
        }
    }

    pub fn is_live_enabled(&self) -> bool {
        self.live_enabled
    }

    /// Valida a ordem de forma estrita e recusa execução real simulada quando não há execução real ativa.
    pub fn execute_order(&self, asset: &str, amount: f64) -> Result<(), ExecutionError> {
        let req = OrderRequest::new(asset, "MARKET", amount)?;
        if req.quantity_scaled <= 0 {
            return Err(ExecutionError::InvalidAmount);
        }
        if !self.live_enabled {
            return Err(ExecutionError::LiveExecutionNotConfigured);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_positive_or_invalid_amounts() {
        let exec = ExecutionManager::new();
        assert_eq!(
            exec.execute_order("SOL", 0.0),
            Err(ExecutionError::InvalidAmount)
        );
        assert_eq!(
            exec.execute_order("SOL", -1.5),
            Err(ExecutionError::InvalidAmount)
        );
        assert_eq!(
            exec.execute_order("SOL", f64::NAN),
            Err(ExecutionError::InvalidNumericValue)
        );
    }

    #[test]
    fn rejects_empty_asset() {
        let exec = ExecutionManager::new();
        assert_eq!(
            exec.execute_order("   ", 1.0),
            Err(ExecutionError::InvalidAsset)
        );
    }

    #[test]
    fn refuses_unconfigured_live_execution_instead_of_faking_success() {
        let exec = ExecutionManager::new();
        assert_eq!(
            exec.execute_order("SOL", 0.5),
            Err(ExecutionError::LiveExecutionNotConfigured)
        );
    }
}
