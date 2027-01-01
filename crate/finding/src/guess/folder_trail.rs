use std::collections::BTreeSet;
use std::sync::LazyLock;

use crate::matcher::{Matcher, group};

static ARROW: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s*--> (?P<folder>[^/\s][^:]*)/[^/:]+:[0-9]+"));
static BUILT: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^\s*(?:Checking|Compiling|Documenting|Testing) \S+ v\S+ ",
		r"(?:\([^()]*\) )?\((?P<folder>/[^)]+)\)",
	))
});
static ENTERED: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r#"^\S*make(?:\[(?P<level>[0-9]+)\])?: (?P<move>Entering|Leaving) directory "#,
		r#"['"`](?P<folder>.+)['"`]$"#,
	))
});
static LEVEL: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\S*make\[(?P<level>[0-9]+)\]: "));

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FolderMove<'text> {
	Entered(&'text str),
	Left,
}

#[derive(Debug, Default)]
pub(crate) struct FolderTrail {
	built: BTreeSet<String>,
	entered: BTreeSet<(u32, String)>,
	pointed: BTreeSet<String>,
}

impl FolderTrail {
	pub(crate) fn builds(&self, folder: &str) -> bool {
		self.built.contains(folder)
	}

	pub(crate) fn folder_iter(&self) -> impl Iterator<Item = &str> {
		self.built
			.iter()
			.chain(self.entered.iter().map(|(_, folder)| folder))
			.map(String::as_str)
	}

	pub(crate) fn has_built(&self) -> bool {
		!self.built.is_empty()
	}

	pub(crate) fn of_level(&self, line: &str) -> Option<&str> {
		if !line.contains("make[") {
			return None;
		}
		let level: u32 = group(&LEVEL.capture(line)?, "level")?.parse().ok()?;
		let mut found = self.entered.iter().filter(|(known, _)| *known == level);
		let (_, folder) = found.next()?;
		found.next().is_none().then_some(folder)
	}

	pub(crate) fn points_into(&self, folder: &str) -> bool {
		self.pointed.iter().any(|pointed| {
			pointed
				.strip_prefix(folder)
				.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
		})
	}

	pub(crate) fn read(&mut self, text: &str) {
		for line in text.lines() {
			if let Some(folder) = pointed_folder(line) {
				let _: bool = self.pointed.insert(folder.to_owned());
			}
			if let Some(folder) = built_folder(line) {
				let _: bool = self.built.insert(folder.to_owned());
			}
			if let Some((level, FolderMove::Entered(folder))) = folder_move(line) {
				let _: bool = self.entered.insert((level, folder.to_owned()));
			}
		}
	}
}

pub(crate) fn folder_move(line: &str) -> Option<(u32, FolderMove<'_>)> {
	if !line.contains(" directory ") {
		return None;
	}
	let captures = ENTERED.capture(line)?;
	let level = group(&captures, "level")
		.and_then(|digits| digits.parse().ok())
		.unwrap_or_default();
	let moved = if group(&captures, "move") == Some("Leaving") {
		FolderMove::Left
	} else {
		FolderMove::Entered(group(&captures, "folder")?)
	};
	Some((level, moved))
}

fn built_folder(line: &str) -> Option<&str> {
	if !line.contains(" (/") {
		return None;
	}
	group(&BUILT.capture(line)?, "folder")
}

fn pointed_folder(line: &str) -> Option<&str> {
	if !line.contains("--> ") {
		return None;
	}
	group(&ARROW.capture(line)?, "folder")
}
