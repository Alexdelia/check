use std::path::Path;

use crate::{FileState, Policy};

pub(crate) fn report<C>(policy: &Policy, path: &str, content: C) -> Vec<String>
where
	C: AsRef<[u8]>,
{
	stated_report(policy, path, content, &FileState::default())
}

pub(crate) fn stated_report<C>(
	policy: &Policy,
	path: &str,
	content: C,
	state: &FileState,
) -> Vec<String>
where
	C: AsRef<[u8]>,
{
	policy
		.judge(Path::new(path), content.as_ref(), state)
		.into_iter()
		.map(|finding| {
			let message = finding.message;
			match (finding.line, finding.column) {
				(Some(line), Some(column)) => format!("{line}:{column}: {message}"),
				(Some(line), None) => format!("{line}: {message}"),
				(None, _) => message,
			}
		})
		.collect()
}

pub(crate) fn repaired<C>(policy: &Policy, path: &str, content: C) -> Option<String>
where
	C: AsRef<[u8]>,
{
	policy
		.repair(Path::new(path), content.as_ref(), &FileState::default())
		.map(|found| found.escape_ascii().to_string())
}

pub(crate) fn assert_accepted<C>(policy: &Policy, path: &str, content_list: &[C])
where
	C: AsRef<[u8]>,
{
	for content in content_list {
		assert_eq!(
			report(policy, path, content),
			Vec::<String>::new(),
			"{path} {}",
			content.as_ref().escape_ascii()
		);
	}
}

pub(crate) fn assert_refused<C>(policy: &Policy, path: &str, content_list: &[C])
where
	C: AsRef<[u8]>,
{
	for content in content_list {
		assert_ne!(
			report(policy, path, content),
			Vec::<String>::new(),
			"{path} {}",
			content.as_ref().escape_ascii()
		);
	}
}
