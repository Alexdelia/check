pub(crate) const ROLE_LIST: &[(&str, Role)] = &[
	("artifactlocation", Role::Place),
	("begin", Role::Place),
	("beginline", Role::Line),
	("character", Role::Character),
	("checkid", Role::Code),
	("checkname", Role::Code),
	("code", Role::Code),
	("col", Role::Column),
	("coloffset", Role::Column),
	("column", Role::Column),
	("columnnumber", Role::Column),
	("columnstart", Role::Column),
	("description", Role::Message(4)),
	("error", Role::Message(9)),
	("exception", Role::Message(7)),
	("file", Role::File),
	("filename", Role::File),
	("filepath", Role::File),
	("isprimary", Role::Primary),
	("issueseverity", Role::Severity),
	("issuetext", Role::Message(1)),
	("kind", Role::Severity),
	("level", Role::Severity),
	("line", Role::Line),
	("lineno", Role::Line),
	("linenumber", Role::Line),
	("lines", Role::Place),
	("linestart", Role::Line),
	("loc", Role::Place),
	("location", Role::PlaceOrName),
	("message", Role::Message(0)),
	("msg", Role::Message(3)),
	("name", Role::Name),
	("outcome", Role::State),
	("path", Role::File),
	("physicallocation", Role::Place),
	("position", Role::Place),
	("positions", Role::Place),
	("primarylabel", Role::Place),
	("problemmessage", Role::Message(2)),
	("range", Role::Place),
	("reason", Role::Message(6)),
	("region", Role::Place),
	("row", Role::Line),
	("rule", Role::Code),
	("ruleid", Role::Code),
	("severity", Role::Severity),
	("source", Role::Name),
	("span", Role::Place),
	("start", Role::Start),
	("startcolumn", Role::Column),
	("startline", Role::Line),
	("startlineno", Role::Line),
	("startlinepos", Role::Column),
	("status", Role::State),
	("symbol", Role::Code),
	("testid", Role::Code),
	("text", Role::Message(5)),
	("type", Role::Severity),
	("uri", Role::Name),
	("url", Role::Link),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Role {
	Character,
	Code,
	Column,
	File,
	Line,
	Link,
	Message(u8),
	Name,
	#[default]
	None,
	Place,
	PlaceOrName,
	Primary,
	Severity,
	Start,
	State,
}

impl Role {
	pub(crate) const fn is_place(self) -> bool {
		matches!(self, Self::Place | Self::PlaceOrName | Self::Start)
	}

	pub(crate) fn of(key: &str) -> Self {
		let plain = || {
			key.bytes()
				.filter(|byte| !matches!(byte, b'_' | b'-'))
				.map(|byte| byte.to_ascii_lowercase())
		};
		ROLE_LIST
			.binary_search_by(|(name, _)| name.bytes().cmp(plain()))
			.ok()
			.and_then(|position| ROLE_LIST.get(position))
			.map_or(Self::None, |(_, role)| *role)
	}
}
