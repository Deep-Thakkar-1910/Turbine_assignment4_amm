use anchor_lang::prelude::*;

use crate::curve::CurveError;

#[error_code]
pub enum AmmError {
    #[msg("Pool is locked")]
    PoolLocked,
    #[msg("Amount must be greater than zero")]
    InvalidAmount,
    #[msg("Fee can not be greater than 100%")]
    InvalidFee,
    #[msg("Signer is not the configured pool authority")]
    Unauthorized,
    #[msg("This pool has no authority and cannot be locked or unlocked")]
    NoAuthority,
    #[msg("Slippage tolerance exceeded: result is outside the requested min/max bounds")]
    SlippageExceeded,
    #[msg("The pool has no liquidity for this operation")]
    NoLiquidity,
    #[msg("Insufficient balance for the requested operation")]
    InsufficientBalance,
    #[msg("Curve precision is invalid")]
    InvalidPrecision,
    #[msg("Arithmetic overflow or underflow during curve calculation")]
    MathOverflow,
}

impl From<CurveError> for AmmError {
    fn from(err: CurveError) -> Self {
        match err {
            CurveError::InvalidPrecision => AmmError::InvalidPrecision,
            CurveError::Overflow => AmmError::MathOverflow,
            CurveError::Underflow => AmmError::MathOverflow,
            CurveError::InvalidFeeAmount => AmmError::InvalidFee,
            CurveError::InsufficientBalance => AmmError::InsufficientBalance,
            CurveError::ZeroBalance => AmmError::NoLiquidity,
            CurveError::SlippageLimitExceeded => AmmError::SlippageExceeded,
            CurveError::InvalidAmount => AmmError::InvalidAmount,
        }
    }
}
