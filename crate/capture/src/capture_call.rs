use std::io;

use crate::{Call, Captured};

pub trait Capture: Sync {
	fn run(&self, call: &Call) -> io::Result<Captured>;
}
