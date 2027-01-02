use std::time::Duration;

use plan::{PlanState, PlannedCheck};
use setting::Kind;

use crate::check_end::{CheckEnd, Origin};

const PROCESS_COUNT: usize = 20;
const SLOW: Duration = Duration::from_secs(10);

pub(crate) fn process_hint(planned: &PlannedCheck, end: &CheckEnd) -> Option<String> {
	let (Kind::Command(command), PlanState::Ready(ready)) = (&planned.check.kind, &planned.state)
	else {
		return None;
	};
	let count = ready.run_list.len();
	let is_slow = end.origin == Origin::Run && end.duration >= SLOW && end.judged.is_none();
	(is_slow && command.file_limit == Some(1) && count >= PROCESS_COUNT).then(|| {
		format!(
			"{count} processes: [check.{name}] batch = true, if it takes several files",
			name = planned.check.name
		)
	})
}
