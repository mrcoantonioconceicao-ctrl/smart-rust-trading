use serde::{Deserialize, Serialize};

pub const PRICE_SCALE: i128 = 100_000_000; // 10^8

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScaledDecimal(pub i128);

impl ScaledDecimal {
    pub const ZERO: Self = Self(0);

    pub fn from_scaled_i128(raw: i128) -> Self {
        Self(raw)
    }

    pub fn from_f64(val: f64) -> Result<Self, String> {
        if !val.is_finite() {
            return Err("valor numérico não finito".to_string());
        }
        let scaled = (val * (PRICE_SCALE as f64)).round();
        if !scaled.is_finite() || scaled < (i64::MIN as f64) || scaled > (i64::MAX as f64) {
            return Err("valor fora do intervalo suportado".to_string());
        }
        Ok(Self(scaled as i128))
    }

    pub fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub fn is_non_negative(self) -> bool {
        self.0 >= 0
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ComparisonOp {
    GreaterThan,
    LessThan,
    Equals,
    GreaterOrEqual,
    LessOrEqual,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum TradeAction {
    Buy,
    Sell,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum LogicalOp {
    And,
    Or,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(tag = "type", content = "data")]
pub enum AstNode {
    /// Condição de limiar de preço (ex: Preço SOL > 90.0)
    PriceThreshold {
        asset: String,
        op: ComparisonOp,
        value: f64,
    },
    /// Ação de execução direta (ex: Comprar 0.2 SOL)
    ExecutionAction {
        action: TradeAction,
        amount: f64,
        asset: String,
    },
    /// Regras de gestão de risco e proteção (Stop Loss / Take Profit)
    RiskCheck {
        stop_loss_pct: f64,
        take_profit_pct: f64,
    },
    /// Condição lógica composta (ex: Condição A AND Condição B)
    Composite {
        op: LogicalOp,
        left: Box<AstNode>,
        right: Box<AstNode>,
    },
}

pub struct AstEvaluator;

impl AstEvaluator {
    /// Avalia o nó AST de forma determinística usando inteiros escalados (sem `f64::EPSILON`).
    pub fn evaluate(node: &AstNode, current_price: f64) -> Result<bool, String> {
        let current = ScaledDecimal::from_f64(current_price)
            .map_err(|_| "current_price inválido (não finito ou fora do limite)".to_string())?;

        match node {
            AstNode::PriceThreshold { asset, op, value } => {
                if asset.trim().is_empty() {
                    return Err("ativo vazio em PriceThreshold".to_string());
                }
                let target = ScaledDecimal::from_f64(*value)
                    .map_err(|_| format!("threshold inválido para o ativo {}", asset))?;

                let matched = match op {
                    ComparisonOp::GreaterThan => current > target,
                    ComparisonOp::LessThan => current < target,
                    ComparisonOp::Equals => current == target,
                    ComparisonOp::GreaterOrEqual => current >= target,
                    ComparisonOp::LessOrEqual => current <= target,
                };

                Ok(matched)
            }
            AstNode::ExecutionAction { amount, asset, .. } => {
                if asset.trim().is_empty() {
                    return Err("ativo vazio em ExecutionAction".to_string());
                }
                let qty = ScaledDecimal::from_f64(*amount)
                    .map_err(|_| "quantidade inválida em ExecutionAction".to_string())?;
                if !qty.is_positive() {
                    return Err("quantidade deve ser estritamente positiva".to_string());
                }
                Ok(true)
            }
            AstNode::RiskCheck {
                stop_loss_pct,
                take_profit_pct,
            } => {
                let sl = ScaledDecimal::from_f64(*stop_loss_pct)
                    .map_err(|_| "stop_loss_pct inválido em RiskCheck".to_string())?;
                let tp = ScaledDecimal::from_f64(*take_profit_pct)
                    .map_err(|_| "take_profit_pct inválido em RiskCheck".to_string())?;
                if !sl.is_non_negative() || !tp.is_non_negative() {
                    return Err("percentuais de risco inválidos em RiskCheck".to_string());
                }
                Ok(true)
            }
            AstNode::Composite { op, left, right } => {
                let left_res = Self::evaluate(left, current_price)?;
                let right_res = Self::evaluate(right, current_price)?;
                let final_res = match op {
                    LogicalOp::And => left_res && right_res,
                    LogicalOp::Or => left_res || right_res,
                };
                Ok(final_res)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_tagged_ast_node() {
        let json =
            r#"{"type":"PriceThreshold","data":{"asset":"SOL","op":"GreaterThan","value":90.0}}"#;
        let parsed: AstNode = serde_json::from_str(json).unwrap();
        assert_eq!(
            parsed,
            AstNode::PriceThreshold {
                asset: "SOL".to_string(),
                op: ComparisonOp::GreaterThan,
                value: 90.0,
            }
        );
    }

    #[test]
    fn evaluates_high_price_equality_and_composite_logic() {
        let node = AstNode::Composite {
            op: LogicalOp::And,
            left: Box::new(AstNode::PriceThreshold {
                asset: "BTC".to_string(),
                op: ComparisonOp::Equals,
                value: 70500.0,
            }),
            right: Box::new(AstNode::RiskCheck {
                stop_loss_pct: 2.5,
                take_profit_pct: 5.0,
            }),
        };

        assert!(AstEvaluator::evaluate(&node, 70500.0).unwrap());
    }

    #[test]
    fn rejects_invalid_action_amount() {
        let node = AstNode::ExecutionAction {
            action: TradeAction::Buy,
            amount: 0.0,
            asset: "SOL".to_string(),
        };
        assert!(AstEvaluator::evaluate(&node, 100.0).is_err());
    }

    #[test]
    fn scaled_decimal_exact_arithmetic_and_ordering() {
        let a = ScaledDecimal::from_f64(12.345678).unwrap();
        let b = ScaledDecimal::from_f64(0.000002).unwrap();
        assert_eq!(
            ScaledDecimal::from_scaled_i128(a.0 + b.0),
            ScaledDecimal::from_f64(12.345680).unwrap()
        );
    }
}
