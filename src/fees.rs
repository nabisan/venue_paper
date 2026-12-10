use fixed::Rounding;
use venue::{Amount, Instrument, Liquidity, Px, Qty, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    pub buy: Amount,
    pub sell: Amount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fees {
    pub maker: Rates,
    pub taker: Rates,
}

impl Fees {
    pub const ZERO: Fees = Fees {
        maker: Rates {
            buy: Amount::ZERO,
            sell: Amount::ZERO,
        },
        taker: Rates {
            buy: Amount::ZERO,
            sell: Amount::ZERO,
        },
    };

    pub fn rate(&self, side: Side, liquidity: Liquidity) -> Amount {
        let rates = match liquidity {
            Liquidity::Maker => self.maker,
            Liquidity::Taker => self.taker,
        };
        match side {
            Side::Buy => rates.buy,
            Side::Sell => rates.sell,
        }
    }

    pub fn fee(
        &self,
        instrument: &Instrument,
        side: Side,
        liquidity: Liquidity,
        px: Px,
        qty: Qty,
    ) -> Option<Amount> {
        let rate = self.rate(side, liquidity);
        if rate.is_zero() {
            return Some(Amount::ZERO);
        }
        instrument
            .value
            .value(qty, px)?
            .checked_abs()?
            .mul::<9, 9>(rate, Rounding::Bankers)
    }
}
