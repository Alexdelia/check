use crate::Parsed;

pub(crate) fn view(parsed: &Parsed) -> Vec<String> {
	parsed
		.finding_list
		.iter()
		.map(|finding| {
			let severity = format!("{severity:?}", severity = finding.severity).to_lowercase();
			let code = finding.code.as_deref().unwrap_or("-");
			let detail = finding
				.detail
				.as_ref()
				.map_or_else(String::new, |detail| format!("\n{detail}"));
			format!(
				"{severity} {place} {message} [{code}]{detail}",
				place = finding.place(),
				message = finding.message,
			)
		})
		.collect()
}
