use std::path::{Path, PathBuf};

use finding::Finding;

use crate::failure_cause::FailureCause;
use crate::panic_text::{PanicText, Place};
use crate::test_event::FailedTest;

const DETAIL_LINE_LIMIT: usize = 6;
const LINE_LIMIT: usize = 200;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectFolder<'run> {
	pub root: &'run Path,
	pub workspace: &'run Path,
}

impl ProjectFolder<'_> {
	pub(crate) fn inside(&self, path: &Path) -> Option<PathBuf> {
		let absolute = self.workspace.join(path);
		let relative = absolute.strip_prefix(self.root).ok()?;
		absolute.is_file().then(|| relative.to_path_buf())
	}

	fn place(&self, place: &Place) -> Option<Place> {
		Some(Place {
			path: self.inside(&place.path)?,
			..place.clone()
		})
	}
}

pub(crate) fn failure_finding(
	failed: &FailedTest,
	binary: &str,
	cause: Option<&FailureCause>,
	folder: ProjectFolder<'_>,
) -> Finding {
	let panic = PanicText::read(&failed.output, &failed.name);
	let message = [panic.message.clone(), cause_text(failed, cause, &panic)]
		.into_iter()
		.flatten()
		.map(|text| shortened(&text))
		.collect::<Vec<_>>()
		.join("; ");
	let named = Finding::error(format!("{name}: {message}", name = failed.name)).coded(binary);
	let detailed = match detail(&panic) {
		Some(detail) => named.detailed(detail),
		None => named,
	};
	let place = panic
		.place_list
		.iter()
		.find_map(|found| folder.place(found));
	match place {
		Some(inside) => located(detailed, inside),
		None => detailed,
	}
}

fn cause_text(
	failed: &FailedTest,
	cause: Option<&FailureCause>,
	panic: &PanicText,
) -> Option<String> {
	match cause.cloned() {
		Some(FailureCause::TimeOut) => Some(format!(
			"timed out after {second:.1} s",
			second = failed.second
		)),
		Some(FailureCause::Other(text)) => Some(text),
		Some(FailureCause::Exit) | None => failed
			.reason
			.clone()
			.or_else(|| panic.message.is_none().then(|| "failed".to_owned())),
	}
}

fn detail(panic: &PanicText) -> Option<String> {
	let written: Vec<String> = panic
		.detail_list
		.iter()
		.take(DETAIL_LINE_LIMIT)
		.map(|line| shortened(line.trim()))
		.collect();
	(!written.is_empty()).then(|| written.join("\n"))
}

fn located(finding: Finding, place: Place) -> Finding {
	let lined = finding.at(place.path).line(place.line);
	match place.column {
		Some(column) => lined.column(column),
		None => lined,
	}
}

fn shortened(line: &str) -> String {
	match line.char_indices().nth(LINE_LIMIT) {
		Some((at, _)) => format!("{head}...", head = line.get(..at).unwrap_or_default()),
		None => line.to_owned(),
	}
}
