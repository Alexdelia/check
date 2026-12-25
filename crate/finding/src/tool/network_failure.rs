use std::sync::LazyLock;

use crate::matcher::Matcher;
use crate::{Finding, Severity};

static NETWORK_FAILURE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?i)could ?n[o']t (?:connect|resolve)|failed to (?:connect|look ?up address|resolve)",
		r"|connection (?:refused|reset|timed out|was)|network (?:is )?unreachable",
		r"|(?:operation|request) timed out|timeout was reached|name resolution",
		r"|download of \S+ failed|spurious network error|failed to fetch advisory database",
		r"|got 5[0-9]{2}\b|returned error: 5[0-9]{2}\b|ssl connect error",
	))
});

pub(crate) fn is_network_failure(finding: &Finding) -> bool {
	finding.severity == Severity::Error
		&& finding.line.is_none()
		&& NETWORK_FAILURE.capture(&finding.message).is_some()
}
