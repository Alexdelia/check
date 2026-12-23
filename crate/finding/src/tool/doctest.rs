use crate::Parsed;
use crate::tool::{Output, cargo};

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	cargo::parse(output)
}
