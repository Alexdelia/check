use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct CoverageFloor {
	pub function: f64,
	pub line: f64,
	pub region: f64,
}
