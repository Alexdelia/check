use crate::Parsed;
use crate::tool::{Output, sarif};

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	sarif::parse(output)
}
