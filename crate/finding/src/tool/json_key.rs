pub(crate) const ROLE_LIST: &[(&str, Role)] = &[
	("artifactlocation", Role::Place),
	("begin", Role::Place),
	("beginline", Role::Line),
	("character", Role::Character),
	("checkid", Role::Code),
	("checkname", Role::CheckName(7)),
	("checkresult", Role::State),
	("code", Role::Code),
	("col", Role::Column),
	("coloffset", Role::Column),
	("column", Role::Column),
	("columnnumber", Role::Column),
	("columnstart", Role::Column),
	("description", Role::Message(6)),
	("detail", Role::Message(6)),
	("diagnostics", Role::Reported),
	("error", Role::Message(12)),
	("errors", Role::Reported),
	("exception", Role::Message(10)),
	("failedchecks", Role::Reported),
	("failures", Role::Reported),
	("file", Role::File),
	("filelinerange", Role::Line),
	("filename", Role::File),
	("filepath", Role::File),
	("findings", Role::Reported),
	("id", Role::Id),
	("isprimary", Role::Primary),
	("issues", Role::Reported),
	("issueseverity", Role::Severity),
	("issuetext", Role::Message(1)),
	("kind", Role::Severity),
	("level", Role::Severity),
	("line", Role::Line),
	("lineno", Role::Line),
	("linenumber", Role::Line),
	("lines", Role::LineRange),
	("linestart", Role::Line),
	("loc", Role::Place),
	("location", Role::PlaceOrName),
	("message", Role::Message(0)),
	("misconfigurations", Role::Reported),
	("msg", Role::Message(3)),
	("name", Role::Name),
	("offenses", Role::Reported),
	("ok", Role::State),
	("outcome", Role::State),
	("passed", Role::State),
	("path", Role::File),
	("physicallocation", Role::Place),
	("position", Role::Place),
	("positions", Role::Place),
	("primarylabel", Role::Place),
	("problem", Role::Message(4)),
	("problemmessage", Role::Message(2)),
	("problems", Role::Reported),
	("range", Role::Place),
	("reason", Role::Message(9)),
	("region", Role::Place),
	("result", Role::State),
	("row", Role::Line),
	("rule", Role::Code),
	("ruleid", Role::Code),
	("rules", Role::Catalog),
	("severity", Role::Severity),
	("source", Role::Name),
	("span", Role::Place),
	("start", Role::Start),
	("startcolumn", Role::Column),
	("startline", Role::Line),
	("startlineno", Role::Line),
	("startlinepos", Role::Column),
	("status", Role::State),
	("success", Role::State),
	("summary", Role::Message(5)),
	("symbol", Role::Code),
	("target", Role::Target),
	("testid", Role::Code),
	("text", Role::Message(8)),
	("title", Role::Message(4)),
	("type", Role::Severity),
	("uri", Role::Name),
	("url", Role::Link),
	("useddeprecatedrules", Role::Catalog),
	("valid", Role::State),
	("violations", Role::Reported),
	("vulnerabilities", Role::Reported),
	("vulnerabilityid", Role::Code),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Role {
	Catalog,
	Character,
	CheckName(u8),
	Code,
	Column,
	File,
	Id,
	Keyed,
	Line,
	LineRange,
	Link,
	Message(u8),
	Name,
	#[default]
	None,
	Place,
	PlaceOrName,
	Primary,
	Reported,
	Severity,
	Start,
	State,
	Target,
}

impl Role {
	pub(crate) const fn is_place(self) -> bool {
		matches!(
			self,
			Self::LineRange | Self::Place | Self::PlaceOrName | Self::Start
		)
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
