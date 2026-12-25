use crate::TestEnd;

pub(crate) fn broken_message(end: TestEnd) -> String {
	let shown = format!("{end:?}");
	let TestEnd::Broken { message, text } = end else {
		panic!("{shown}");
	};
	assert!(!message.is_empty(), "{text}");
	message
}
