use matcher::{Entry, LaneState, Mem, Slot};

#[derive(Debug)]
pub struct Store {
    slots: Vec<Slot>,
    index: Vec<Entry>,
    lanes: Vec<LaneState>,
}

impl Store {
    pub fn new(orders: usize, listings: usize) -> Store {
        Store {
            slots: vec![Slot::EMPTY; orders],
            index: vec![Entry::EMPTY; orders.saturating_mul(2).next_power_of_two()],
            lanes: vec![LaneState::EMPTY; listings],
        }
    }

    pub(crate) fn mem(&mut self) -> Mem<'_> {
        Mem {
            slots: &mut self.slots,
            index: &mut self.index,
            lanes: &mut self.lanes,
        }
    }
}
