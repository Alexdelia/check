use std::borrow::Cow;

use granit_parser::{Event, Marker, Parser, options};

use crate::scalar::Scalar;
use crate::yaml_error::YamlError;

#[derive(Debug)]
pub(crate) enum Step<'text> {
	Alias(usize),
	End,
	List(usize),
	Map(usize),
	Scalar(usize, Scalar<'text>),
}

impl<'text> Step<'text> {
	fn of(event: &Event<'text>) -> Option<Self> {
		let anchor = event.anchor_id().unwrap_or_default();
		if let Some((text, style)) = event.scalar() {
			let scalar = Scalar::new(Cow::Owned(text.to_owned()), style, event.tag());
			return Some(Self::Scalar(anchor, scalar));
		}
		if matches!(
			event,
			Event::SequenceStart {
				style: _style,
				anchor_id: _anchor,
				tag: _tag,
				..
			}
		) {
			return Some(Self::List(anchor));
		}
		if matches!(
			event,
			Event::MappingStart {
				style: _style,
				anchor_id: _anchor,
				tag: _tag,
				..
			}
		) {
			return Some(Self::Map(anchor));
		}
		if matches!(event, Event::MappingEnd { .. } | Event::SequenceEnd { .. }) {
			return Some(Self::End);
		}
		event.alias_id().map(Self::Alias)
	}
}

pub(crate) fn step_stream(
	text: &str,
) -> impl Iterator<Item = Result<(Step<'_>, Marker), YamlError>> {
	let option = options! {
		block_scalar_eof_without_line_feed: true,
		emit_comments: false,
	};
	Parser::new_from_str_with_options(text, option).filter_map(|result| match result {
		Ok((event, span)) => Step::of(&event).map(|step| Ok((step, span.start))),
		Err(error) => Some(Err(YamlError::from(error))),
	})
}
