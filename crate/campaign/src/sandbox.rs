use std::ffi::OsStr;

use crate::place::EnvironmentMap;
use crate::plan::Plan;
use crate::trouble::{Attempt, Trouble};

const NO_IMAGE: &str = "none";
const SANDBOX: &str = "CAMPAIGN_SANDBOX";

pub(crate) fn refused_outside(plan: &Plan, environment: &EnvironmentMap) -> Attempt<()> {
	let image = &plan.image;
	let inside = environment.get(OsStr::new(SANDBOX));
	if image == NO_IMAGE || inside.is_some_and(|known| known == image.as_str()) {
		return Ok(());
	}
	Err(Trouble::Usage(format!(
		"the plan runs code of somebody else: start it in a sandbox of the image `{image}`, with {SANDBOX}={image} set there"
	)))
}
