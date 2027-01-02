use crate::file_state::FileState;
use crate::violation::Violation;

pub(crate) fn judge(state: &FileState) -> Vec<Violation> {
	if let Some(target) = &state.lost_target {
		return vec![Violation::on_file(format!(
			"link to `{target}`, which is not there",
			target = target.display()
		))];
	}
	if state.was_link {
		return vec![Violation::on_file(
			"was a link, now it is a file that holds the path of its target",
		)];
	}
	Vec::new()
}
