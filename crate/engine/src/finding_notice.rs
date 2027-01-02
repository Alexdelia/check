use finding::Finding;
use ui::{Fragment, Notice, Prose, prose, resource};

use crate::cut_line::cut_line;
use crate::message::message;

const DETAIL_LINE_LIMIT: usize = 6;

pub(crate) fn finding_head(finding: &Finding) -> Fragment {
	let place = finding.place();
	let path = (!place.is_empty()).then_some(place.as_str());
	resource::diagnostic(path, None, &coded(finding))
}

pub(crate) fn finding_notice(finding: &Finding, is_hidden: bool) -> Notice {
	finding_notice_with(finding, is_hidden, None)
}

pub(crate) fn finding_notice_with(
	finding: &Finding,
	is_hidden: bool,
	last_line: Option<&str>,
) -> Notice {
	let place = finding.place();
	let path = (!place.is_empty()).then_some(place.as_str());
	let head = if is_hidden {
		resource::diagnostic::untouched(path, None, &coded(finding))
	} else {
		finding_head(finding)
	};
	Notice::from(with_detail(
		head,
		&detail_list(finding.detail.as_deref().unwrap_or_default(), last_line),
	))
}

fn coded(finding: &Finding) -> String {
	let text = cut_line(finding.message.lines().next().unwrap_or_default());
	finding
		.code
		.as_ref()
		.filter(|code| !code.is_empty())
		.map_or_else(|| text.clone(), |code| format!("{text} [{code}]"))
}

fn detail_list(detail: &str, last_line: Option<&str>) -> Vec<Fragment> {
	let limit = DETAIL_LINE_LIMIT.saturating_sub(usize::from(last_line.is_some()));
	let line_list: Vec<&str> = detail
		.lines()
		.map(str::trim_end)
		.filter(|line| !line.is_empty())
		.collect();
	let kept = if line_list.len() > limit {
		limit.saturating_sub(1)
	} else {
		limit
	};
	let hidden = line_list.len().saturating_sub(kept);
	line_list
		.into_iter()
		.take(kept)
		.map(|line| message(&cut_line(line)))
		.chain((hidden > 0).then(|| message(&format!("+{hidden} more lines"))))
		.chain(last_line.map(message))
		.collect()
}

fn with_detail(head: Fragment, detail: &[Fragment]) -> Prose {
	let line = |position: usize| detail.get(position).cloned();
	match (line(0), line(1), line(2), line(3), line(4), line(5)) {
		(None, ..) => prose!("{}", head),
		(Some(first), None, ..) => prose!("{}\n  {}", head, first),
		(Some(first), Some(second), None, ..) => prose!("{}\n  {}\n  {}", head, first, second),
		(Some(first), Some(second), Some(third), None, ..) => {
			prose!("{}\n  {}\n  {}\n  {}", head, first, second, third)
		}
		(Some(first), Some(second), Some(third), Some(fourth), None, _) => {
			prose!(
				"{}\n  {}\n  {}\n  {}\n  {}",
				head,
				first,
				second,
				third,
				fourth
			)
		}
		(Some(first), Some(second), Some(third), Some(fourth), Some(fifth), None) => {
			prose!(
				"{}\n  {}\n  {}\n  {}\n  {}\n  {}",
				head,
				first,
				second,
				third,
				fourth,
				fifth
			)
		}
		(Some(first), Some(second), Some(third), Some(fourth), Some(fifth), Some(sixth)) => {
			prose!(
				"{}\n  {}\n  {}\n  {}\n  {}\n  {}\n  {}",
				head,
				first,
				second,
				third,
				fourth,
				fifth,
				sixth
			)
		}
	}
}
