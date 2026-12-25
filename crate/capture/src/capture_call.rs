use std::io;

use crate::{Call, Captured};

pub trait Capture: Sync {
	fn run(&self, call: &Call) -> io::Result<Captured>;

	fn run_long(&self, call: &Call) -> io::Result<Captured> {
		self.run(call)
	}
}
