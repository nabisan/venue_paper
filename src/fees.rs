use fixed::Rounding;
use venue::{Amount, Instrument, Liquidity, Px, Qty, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    pub buy: Amount,
    pub sell: Amount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capped {
    pub rate: Amount,
    pub cap: Amount,
}

impl Capped {
    pub const ZERO: Capped = Capped {
        rate: Amount::ZERO,
        cap: Amount::ZERO,
    };

    pub fn is_zero(&self) -> bool {
        self.rate.is_zero() || self.cap.is_zero()
    }

    pub fn charge(&self, value: Amount) -> Amount {
        value
            .mul::<9, 9>(self.rate, Rounding::Bankers)
            .map_or(self.cap, |c| c.min(self.cap))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fees {
    pub maker: Rates,
    pub taker: Rates,
    pub order: Capped,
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
        order: Capped::ZERO,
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
