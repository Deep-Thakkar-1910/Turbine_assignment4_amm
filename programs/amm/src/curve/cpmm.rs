use std::{error::Error, fmt::Display};

use anchor_spl::token_2022::spl_token_2022::extension::transfer_fee::MAX_FEE_BASIS_POINTS;

macro_rules! assert_non_zero {
    ($array:expr) => {
        if $array.contains(&0u64) {
            return Err(CurveError::InvalidAmount);
        }
    };
}

macro_rules! swap_slippage {
    ($x: expr,$min_x: expr) => {
        if $x < $min_x {
            return Err(CurveError::SlippageLimitExceeded);
        }
    };
}

#[allow(non_snake_case)]
#[derive(Debug)]
pub struct XYAmounts {
    pub X: u64,
    pub Y: u64,
}

pub struct SwapResult {
    pub in_amount: u64,
    pub out_amount: u64,
    pub fees: u64,
}

#[derive(Debug)]
pub enum LiquidityPair {
    X,
    Y,
}

#[derive(Debug)]
pub enum CurveError {
    InvalidAmount,
    SlippageLimitExceeded,
    InvalidPrecision,
    Overflow,
    Underflow,
    InvalidFeeAmount,
    ZeroBalance,
    InsufficientBalance,
}

impl Error for CurveError {}

impl Display for CurveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Debug)]
pub struct Curve {
    pub x: u64,
    pub y: u64,
    pub l: u64,
    pub fee: u16,
    pub precision: u32,
}

impl Curve {
    pub fn init(
        x: u64,
        y: u64,
        l: u64,
        fee: u16,
        precision: Option<u8>,
    ) -> Result<Self, CurveError> {
        assert_non_zero!([x, y]);

        // Checking if precision is viable
        let precision = match precision {
            Some(p) => 10u32
                .checked_pow(p as u32)
                .ok_or(CurveError::InvalidPrecision)?,
            None => 1_000_000, // Default to six decimal places if no precision is provided
        };

        // Casting to 128 to avoid overflow
        let product = (x as u128) * (y as u128);

        let l = match l > 0 {
            true => l,
            false => product.isqrt() as u64, // Initial LPs
        };

        if fee > MAX_FEE_BASIS_POINTS {
            return Err(CurveError::InvalidFeeAmount);
        };

        Ok(Self {
            x,
            y,
            l,
            fee,
            precision,
        })
    }

    pub fn k_from_xy(x: u64, y: u64) -> Result<u128, CurveError> {
        Ok((x as u128).checked_mul(y as u128).unwrap())
    }

    fn get_opposite(in_reserve: u64, out_reserve: u64, in_amount: u64) -> Result<u64, CurveError> {
        let k = Self::k_from_xy(in_reserve, out_reserve)?;

        let new_in_reserve = (in_reserve as u128)
            .checked_add(in_amount as u128)
            .ok_or(CurveError::Overflow)?;

        Ok(k.checked_div(new_in_reserve).ok_or(CurveError::Overflow)? as u64)
    }

    pub fn deposit(
        x: u64,
        y: u64,
        l: u64,
        amount: u64,
        precision: u32,
    ) -> Result<XYAmounts, CurveError> {
        if l == 0 {
            return Err(CurveError::ZeroBalance);
        }
        let ratio = (l as u128)
            .checked_add(amount as u128)
            .ok_or(CurveError::Overflow)?
            .checked_mul(precision as u128)
            .ok_or(CurveError::Overflow)?
            .checked_div(l as u128)
            .ok_or(CurveError::Overflow)?;

        let deposit_x = (x as u128)
            .checked_mul(ratio)
            .ok_or(CurveError::Overflow)?
            .checked_div(precision as u128)
            .ok_or(CurveError::Overflow)?
            .checked_sub(x as u128)
            .ok_or(CurveError::Overflow)? as u64;

        let deposit_y = (y as u128)
            .checked_mul(ratio)
            .ok_or(CurveError::Overflow)?
            .checked_div(precision as u128)
            .ok_or(CurveError::Overflow)?
            .checked_sub(y as u128)
            .ok_or(CurveError::Overflow)? as u64;

        Ok(XYAmounts {
            X: deposit_x,
            Y: deposit_y,
        })
    }

    pub fn withdraw(
        x: u64,
        y: u64,
        l: u64,
        amount: u64,
        precision: u32,
    ) -> Result<XYAmounts, CurveError> {
        if l == 0 {
            return Err(CurveError::ZeroBalance);
        }
        let ratio = (l as u128)
            .checked_sub(amount as u128)
            .ok_or(CurveError::InsufficientBalance)?
            .checked_mul(precision as u128)
            .ok_or(CurveError::Overflow)?
            .checked_div(l as u128)
            .ok_or(CurveError::Overflow)?;

        let withdraw_x = (x as u128)
            .checked_sub(
                (x as u128)
                    .checked_mul(ratio)
                    .ok_or(CurveError::Overflow)?
                    .checked_div(precision as u128)
                    .ok_or(CurveError::Overflow)?,
            )
            .ok_or(CurveError::Underflow)? as u64;

        let withdraw_y = (y as u128)
            .checked_sub(
                (y as u128)
                    .checked_mul(ratio)
                    .ok_or(CurveError::Overflow)?
                    .checked_div(precision as u128)
                    .ok_or(CurveError::Overflow)?,
            )
            .ok_or(CurveError::Underflow)? as u64;

        Ok(XYAmounts {
            X: withdraw_x,
            Y: withdraw_y,
        })
    }

    pub fn swap(
        &mut self,
        x: u64,
        min_x: u64,
        pair: LiquidityPair,
    ) -> Result<SwapResult, CurveError> {
        assert_non_zero!([x]);

        let fees = (x as u128)
            .checked_mul(self.fee as u128)
            .ok_or(CurveError::Overflow)?
            .checked_div(MAX_FEE_BASIS_POINTS as u128)
            .ok_or(CurveError::Overflow)? as u64;

        let in_amount_after_fee = x.checked_sub(fees).ok_or(CurveError::Underflow)?;

        let (in_reserve, out_reserve) = match pair {
            LiquidityPair::X => (self.x, self.y),
            LiquidityPair::Y => (self.y, self.x),
        };

        let new_out_reserve = Self::get_opposite(in_reserve, out_reserve, in_amount_after_fee)?;

        let out_amount = out_reserve
            .checked_sub(new_out_reserve)
            .ok_or(CurveError::Underflow)?;

        swap_slippage!(out_amount, min_x);

        match pair {
            LiquidityPair::X => {
                self.x = self.x.checked_add(x).ok_or(CurveError::Overflow)?;
                self.y = self
                    .y
                    .checked_sub(out_amount)
                    .ok_or(CurveError::Underflow)?;
            }
            LiquidityPair::Y => {
                self.y = self.y.checked_add(x).ok_or(CurveError::Overflow)?;
                self.x = self
                    .x
                    .checked_sub(out_amount)
                    .ok_or(CurveError::Underflow)?;
            }
        }

        Ok(SwapResult {
            in_amount: x,
            out_amount,
            fees,
        })
    }
}
