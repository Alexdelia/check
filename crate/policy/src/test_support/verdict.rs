use std::path::Path;

use crate::Policy;

pub(crate) fn report<C>(policy: &Policy, path: &str, content: C) -> Vec<String>
where
	C: AsRef<[u8]>,
{
	policy
		.judge(Path::new(path), content.as_ref())
		.into_iter()
		.map(|finding| {
			let line = finding.line.unwrap();
			let message = finding.message;
			finding.column.map_or_else(
				|| format!("{line}: {message}"),
				|column| format!("{line}:{column}: {message}"),
			)
		})
		.collect()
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
