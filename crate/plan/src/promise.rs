use environment::CheckEnvironment;
use once::Key;
use setting::Check;

pub(crate) fn promise_text(
	check: &Check,
	environment: &CheckEnvironment,
	unit: Option<&Key>,
) -> Option<String> {
	let unseen = environment.unseen_text.as_ref()?;
	if check.counted.is_some() {
		return Some(unseen.clone());
	}
	unit.map(|key| format!("{unseen} {key}"))
}
