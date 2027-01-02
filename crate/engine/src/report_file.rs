use std::fs;

use proc::Session;

use crate::document::Document;
use crate::report_document::document_value;

const REPORT_NAME: &str = "report.json";

pub(crate) fn keep_report(session: &Session<'_>, document: &Document) {
	if !session.has_log() {
		return;
	}
	let text = format!("{document}\n", document = document_value(document));
	let path = session.run_dir().join(REPORT_NAME);
	let draft = path.with_extension("draft");
	if let Err(error) = fs::write(&draft, text).and_then(|()| fs::rename(draft, path)) {
		session.log_failed(error);
	}
}
