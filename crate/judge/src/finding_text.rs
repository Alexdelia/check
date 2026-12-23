use finding::Finding;

pub(crate) fn finding_list_text(finding_list: &[Finding]) -> String {
	finding_list
		.iter()
		.map(finding_text)
		.collect::<Vec<_>>()
		.join("\n")
}

fn finding_text(finding: &Finding) -> String {
	let place = finding.place();
	let separator = if place.is_empty() { "" } else { ": " };
	let code = finding
		.code
		.as_ref()
		.map_or_else(String::new, |code| format!(" [{code}]"));
	let detail = finding
		.detail
		.iter()
		.flat_map(|detail| detail.lines())
		.map(|line| format!("\n  {line}"))
		.collect::<String>();
	format!(
		"{place}{separator}{message}{code}{detail}",
		message = finding.message
	)
}
