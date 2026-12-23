use std::io;

use crate::{PlanRequest, PlannedCheck, Scope};

#[derive(Clone, Debug, Default)]
pub struct Plan {
	pub check_list: Vec<PlannedCheck>,
	pub scope: Scope,
	pub warning_list: Vec<String>,
}

pub fn plan(_request: &PlanRequest<'_>) -> io::Result<Plan> {
	unimplemented!()
}
