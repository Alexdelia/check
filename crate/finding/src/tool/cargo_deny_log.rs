use std::path::PathBuf;
use std::sync::LazyLock;

use crate::byte_text;
use crate::diagnostic_block::{Margin, block_list};
use crate::matcher::{Matcher, group};
use crate::report::Report;
use crate::tool::cargo_block;
use crate::tool::network_failure::is_network_failure;
use crate::{Finding, Severity};

const ERROR_LEVEL: &str = "ERROR";
const HEADER: &str = "error: ";

static CONFIG: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?s)^(?P<start>failed to \w+ config)(?:uration)?(?: from| file) ",
		r"(?:'(?P<quoted>[^']+)'|(?P<path>.+?\.toml))(?P<end>:.*)?$",
	))
});
static DOWNLOADED: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"/(?:registry/src|git/checkouts)/[^/]+-[0-9a-f]{16}/",
		r"|/advisory-dbs?/",
	))
});

pub(crate) fn config_path(message: &str) -> Option<PathBuf> {
	let captures = CONFIG.capture(message)?;
	group(&captures, "quoted")
		.or_else(|| group(&captures, "path"))
		.map(byte_text::path)
}

fn finding(message: &str) -> Finding {
	if let Some(captures) = CONFIG.capture(message) {
		let start = group(&captures, "start").unwrap_or_default();
		let end = group(&captures, "end").unwrap_or_default();
		return Finding {
			path: config_path(message),
			..Finding::error(format!("{start}{end}"))
		};
	}
	block_list(message, Margin::None)
		.iter()
		.find(|block| block.severity == Severity::Error)
		.map_or_else(|| inline_error(message), cargo_block::finding)
}

fn inline_error(message: &str) -> Finding {
	let error = message
		.find(HEADER)
		.and_then(|offset| message.get(offset..))
		.map(|error| error.trim_start_matches(HEADER))
		.map_or_else(String::new, |error| format!("{HEADER}{error}"));
	block_list(&error, Margin::None)
		.first()
		.map_or_else(|| Finding::error(message), cargo_block::finding)
}

fn names_project_file(finding: &Finding) -> bool {
	finding
		.path
		.as_ref()
		.is_some_and(|path| DOWNLOADED.capture(&path.to_string_lossy()).is_none())
}

pub(crate) fn read(level: &str, message: &str, report: &mut Report) {
	report.text(message);
	if !level.eq_ignore_ascii_case(ERROR_LEVEL) {
		return;
	}
	let found = finding(message);
	if names_project_file(&found) && !is_network_failure(&found) {
		report.add(found);
	} else {
		report.refuse(&found.message);
	}
}
