use std::cell::Cell;

/// The analysis spent more work than its cap allows
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapReached;

pub type Work<T> = Result<T, CapReached>;

pub struct WorkMeter {
    cap: f64,
    spent: Cell<f64>,
}

impl WorkMeter {
    pub fn new(cap: f64) -> Self {
        Self {
            cap,
            spent: Cell::new(0.0),
        }
    }

    /// Charges steps of work to the meter, stopping the analysis once the total passes its cap
    #[inline]
    pub fn spend(&self, steps: usize) -> Work<()> {
        let spent = self.spent.get() + steps as f64;

        self.spent.set(spent);

        if spent > self.cap {
            return Err(CapReached);
        }

        Ok(())
    }

    /// Stops the analysis up front when the steps ahead would pass the cap
    pub fn ensure_affordable(&self, steps: f64) -> Work<()> {
        if self.spent.get() + steps > self.cap {
            return Err(CapReached);
        }

        Ok(())
    }
}
