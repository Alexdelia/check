use crate::failure::Failure;
use crate::failure_document::failure_document;
use crate::main_entry::THEME;

pub(crate) fn failure_help(failure: &Failure) -> String {
	failure_document(failure, THEME)["error"]["help"]
		.as_str()
		.expect("no help")
		.to_owned()
}
