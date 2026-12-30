use super::command_line::program_name;
use super::repository_view::RepositoryView;
use super::runner::runner_size;
use super::shell_text::ShellText;
use super::writer_setting::WriterSetting;

pub(super) const CAUSE: &str = "it writes files and names none: write a check that only judges";
const CHECK: Option<&[&str]> = Some(&["--check"]);
const IN_PLACE: &[&str] = &["--in-place", "-i"];
const IN_PLACE_LETTER: char = 'i';
const JUDGE_FLAG_LIST: [&str; 4] = ["--check", "--check-only", "--diff", "-c"];
const LONG_START: &str = "--";
const OTHER: Writer = Writer {
	flag_list: &["--fix", "--in-place", "--inplace", "--write"],
	..Writer::always(&[], None)
};
const PERL_LETTER_LIST: &str = "0123456789CSTUWXacdlnpstuvw";
const SED_LETTER_LIST: &str = "Enrsuz";
const SWITCHED_OFF: &str = "false";
const VERSION_SIGN: char = '@';
const WRITER_LIST: [Writer; 19] = [
	Writer::always(&["alejandra"], CHECK),
	Writer {
		setting: Some(WriterSetting {
			key: "in-place",
			section_list: &["autoflake"],
		}),
		..Writer::by_flag(&["autoflake"], IN_PLACE, CHECK)
	},
	Writer {
		setting: Some(WriterSetting {
			key: "in-place",
			section_list: &["autopep8", "flake8", "pep8", "pycodestyle"],
		}),
		..Writer::by_flag(&["autopep8"], IN_PLACE, Some(&["--diff", "--exit-code"]))
	},
	Writer::always(&["black"], CHECK),
	Writer::by_flag(&["clang-format"], &["-i"], Some(&["--dry-run", "--Werror"])),
	Writer {
		setting: Some(WriterSetting {
			key: "write-changes",
			section_list: &["codespell"],
		}),
		..Writer::by_flag(&["codespell"], &["--write-changes", "-w"], Some(&[]))
	},
	Writer {
		is_by_folder: true,
		..Writer::by_flag(&["dart", "fix"], &["--apply"], None)
	},
	Writer {
		judge_flag_list: &["--output=json", "--output=none", "--output=show", "-o"],
		..Writer::always(
			&["dart", "format"],
			Some(&["--output=none", "--set-exit-if-changed"]),
		)
	},
	Writer::by_flag(&["gofmt"], &["-w"], None),
	Writer::by_flag(&["goimports"], &["-w"], None),
	Writer::always(&["isort"], Some(&["--check-only"])),
	Writer::always(&["nix", "fmt"], None),
	Writer::always(&["nixpkgs-fmt"], CHECK),
	Writer::always(&["ormolu"], None),
	Writer {
		letter_list: PERL_LETTER_LIST,
		..Writer::by_flag(&["perl"], &["-i"], None)
	},
	Writer::by_flag(&["prettier"], &["--write", "-w"], CHECK),
	Writer {
		quiet_list: &["--exit-zero-even-if-changed"],
		..Writer::always(&["pyupgrade"], None)
	},
	Writer {
		letter_list: SED_LETTER_LIST,
		..Writer::by_flag(&["sed"], IN_PLACE, None)
	},
	Writer::by_flag(&["yapf"], IN_PLACE, Some(&["--diff"])),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Writer {
	flag_list: &'static [&'static str],
	is_by_folder: bool,
	judge_flag_list: &'static [&'static str],
	judge_list: Option<&'static [&'static str]>,
	letter_list: &'static str,
	quiet_list: &'static [&'static str],
	setting: Option<WriterSetting>,
	word_list: &'static [&'static str],
}

impl Writer {
	const fn always(
		word_list: &'static [&'static str],
		judge_list: Option<&'static [&'static str]>,
	) -> Self {
		Self {
			flag_list: &[],
			is_by_folder: false,
			judge_flag_list: &[],
			judge_list,
			letter_list: "",
			quiet_list: &[],
			setting: None,
			word_list,
		}
	}

	fn asking_setting(
		&self,
		argv: &[String],
		view: &RepositoryView,
	) -> Option<(WriterSetting, String)> {
		let setting = self.setting?;
		Some((setting, setting.file(argv, view)?))
	}

	const fn by_flag(
		word_list: &'static [&'static str],
		flag_list: &'static [&'static str],
		judge_list: Option<&'static [&'static str]>,
	) -> Self {
		Self {
			flag_list,
			..Self::always(word_list, judge_list)
		}
	}

	pub(super) fn find(argv: &[String], view: &RepositoryView) -> Option<Self> {
		let command = argv.get(runner_size(argv)..).unwrap_or_default();
		if let Some(shell) = ShellText::find(command) {
			return shell
				.command_list()
				.iter()
				.any(|inner| Self::of_command(inner, view).is_some())
				.then_some(Self {
					is_by_folder: !shell.takes_file(),
					..Self::always(&[], None)
				});
		}
		Self::of_command(command, view)
	}

	fn holds_in_place(&self, word: &str) -> bool {
		!self.letter_list.is_empty()
			&& word.strip_prefix('-').is_some_and(|rest| {
				rest.trim_start_matches(|letter| self.letter_list.contains(letter))
					.starts_with(IN_PLACE_LETTER)
			})
	}

	pub(super) const fn is_by_folder(&self) -> bool {
		self.is_by_folder
	}

	pub(super) fn judging(
		&self,
		argv: &[String],
		view: &RepositoryView,
	) -> Result<Vec<String>, String> {
		let judge_list = self.judge_list.ok_or(CAUSE)?;
		if judge_list.is_empty()
			&& let Some((setting, file)) = self.asking_setting(argv, view)
		{
			return Err(format!(
				"{file} makes it write files with `{key}`: take that line out, then write a check with `command`",
				key = setting.key
			));
		}
		let kept: Vec<String> = argv
			.iter()
			.filter(|word| !self.flag_list.contains(&word.as_str()))
			.cloned()
			.collect();
		Ok(self.with(judge_list, &kept))
	}

	fn of_command(argv: &[String], view: &RepositoryView) -> Option<Self> {
		let command = argv.get(runner_size(argv)..).unwrap_or_default();
		let known = WRITER_LIST
			.into_iter()
			.find(|writer| starts(command, writer.word_list))
			.unwrap_or(OTHER);
		let holds = |flag_list: &[&str]| {
			flag_list
				.iter()
				.any(|flag| command.iter().any(|word| is_flag(word, flag)))
		};
		let is_always = known.flag_list.is_empty();
		let writes = is_always
			|| holds(known.flag_list)
			|| command.iter().any(|word| known.holds_in_place(word))
			|| known.asking_setting(command, view).is_some();
		(writes && !holds(&JUDGE_FLAG_LIST) && !holds(known.judge_flag_list)).then_some(known)
	}

	pub(super) fn quiet(&self, argv: &[String]) -> Vec<String> {
		let added: Vec<&str> = self
			.quiet_list
			.iter()
			.copied()
			.filter(|added| argv.iter().all(|word| word != added))
			.collect();
		self.with(&added, argv)
	}

	fn with(&self, added: &[&str], argv: &[String]) -> Vec<String> {
		let size = runner_size(argv).saturating_add(self.word_list.len());
		let (start, end) = argv.split_at(size.min(argv.len()));
		let added_word = added.iter().map(|&word| word.to_owned());
		start
			.iter()
			.cloned()
			.chain(added_word)
			.chain(end.iter().cloned())
			.collect()
	}
}

fn is_flag(word: &str, flag: &str) -> bool {
	word.strip_prefix(flag).is_some_and(|rest| {
		rest.is_empty()
			|| (flag.starts_with(LONG_START)
				&& rest
					.strip_prefix('=')
					.is_some_and(|value| value != SWITCHED_OFF))
	})
}

fn starts(argv: &[String], word_list: &[&str]) -> bool {
	argv.len() >= word_list.len()
		&& argv
			.iter()
			.zip(word_list)
			.enumerate()
			.all(|(position, (word, wanted))| {
				if position == 0 {
					program_name(word).split(VERSION_SIGN).next() == Some(*wanted)
				} else {
					word == wanted
				}
			})
}
