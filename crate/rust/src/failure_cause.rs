use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const REPORT_EXTENSION: &str = "xml";
const TEST_TAG: &str = "<testcase ";
const TEST_END_TAG: &str = "</testcase>";
const VERDICT_TAG_LIST: [&str; 2] = ["<failure", "<error"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum FailureCause {
	Exit,
	Other(String),
	TimeOut,
}

pub(crate) type FailureCauseMap = BTreeMap<(String, String), FailureCause>;

impl FailureCause {
	fn new(kind: &str, message: Option<String>) -> Self {
		match kind {
			"test timeout" => Self::TimeOut,
			"test abort" => {
				Self::Other(message.unwrap_or_else(|| "the process aborted".to_owned()))
			}
			"test failure with exit code 101" => Self::Exit,
			_ => Self::Other(kind.strip_prefix("test ").unwrap_or(kind).to_owned()),
		}
	}
}

pub(crate) fn failure_cause_map(store: &Path) -> FailureCauseMap {
	folder_entry_list(store)
		.iter()
		.flat_map(|profile| folder_entry_list(profile))
		.filter(|path| {
			path.extension()
				.is_some_and(|extension| extension == REPORT_EXTENSION)
		})
		.filter_map(|path| fs::read(path).ok())
		.flat_map(|content| cause_list(&String::from_utf8_lossy(&content)))
		.collect()
}

pub(crate) fn cause_list(report: &str) -> Vec<((String, String), FailureCause)> {
	report
		.split(TEST_TAG)
		.skip(1)
		.filter_map(|test| test.split(TEST_END_TAG).next())
		.filter_map(|test| {
			let (head, body) = test.split_once('>')?;
			let verdict = VERDICT_TAG_LIST
				.iter()
				.find_map(|tag| body.split_once(tag))?
				.1
				.split('>')
				.next()?;
			let cause =
				FailureCause::new(&attribute(verdict, "type")?, attribute(verdict, "message"));
			Some((
				(attribute(head, "classname")?, attribute(head, "name")?),
				cause,
			))
		})
		.collect()
}

fn attribute(tag: &str, name: &str) -> Option<String> {
	let value = tag
		.split_once(&format!(" {name}=\""))
		.or_else(|| {
			tag.split_once(&format!("{name}=\""))
				.filter(|found| found.0.is_empty())
		})?
		.1
		.split('"')
		.next()?;
	Some(
		value
			.replace("&lt;", "<")
			.replace("&gt;", ">")
			.replace("&quot;", "\"")
			.replace("&apos;", "'")
			.replace("&amp;", "&"),
	)
}

fn folder_entry_list(folder: &Path) -> Vec<PathBuf> {
	fs::read_dir(folder)
		.into_iter()
		.flatten()
		.filter_map(Result::ok)
		.map(|entry| entry.path())
		.collect()
}
