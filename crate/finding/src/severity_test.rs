use crate::Severity;

#[test]
fn word_of_every_tool_is_known() {
	for (word, severity) in [
		("error", Some(Severity::Error)),
		("Fatal error", Some(Severity::Error)),
		("ERROR", Some(Severity::Error)),
		("Warn", Some(Severity::Warning)),
		("W", Some(Severity::Warning)),
		("Hint", Some(Severity::Info)),
		("style", Some(Severity::Info)),
		("note", Some(Severity::Info)),
		("nothing", None),
	] {
		assert_eq!(Severity::from_word(word), severity, "{word}");
	}
}
