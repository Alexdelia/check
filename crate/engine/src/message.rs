use serde::{Deserialize, Serialize};
use ui::{Fragment, Leaf, Span, StyleKey};

pub(crate) const TEXT: StyleKey = StyleKey::new("message.text");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Message {
	pub text: String,
}

impl Leaf for Message {
	const PATH: &'static str = "message";

	fn span_list(&self) -> Vec<Span> {
		vec![Span::text(TEXT, self.text.clone())]
	}
}

#[must_use]
pub fn message(text: &str) -> Fragment {
	Fragment::from(Message {
		text: text
			.chars()
			.map(|letter| if letter.is_control() { ' ' } else { letter })
			.collect(),
	})
}
