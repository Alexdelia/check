use capture::LocalFuture;

use crate::repair_run::RepairRun;
use crate::{FileChange, RepairRequest, Unsettled};

const ROUND_LIMIT: usize = 5;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Repair {
	pub change_list: Vec<FileChange>,
	pub is_stopped: bool,
	pub unsettled_list: Vec<Unsettled>,
}

pub fn repair<'run>(request: &'run RepairRequest<'run>) -> LocalFuture<'run, Repair> {
	Box::pin(async move {
		let mut run = RepairRun::new(request);
		for _ in 0..ROUND_LIMIT {
			if run.round().await.is_none() {
				return Repair {
					is_stopped: true,
					..Repair::default()
				};
			}
			if run.is_settled() {
				break;
			}
		}
		run.finish()
	})
}
