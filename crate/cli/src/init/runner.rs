use super::command_line::program_name;

const END_OF_OPTION: &str = "--";
const NIX_FLAG_LIST: &[&str] = &["--command", "-c"];
const NODE_VALUE_LIST: &[&str] = &[
	"--cwd",
	"--dir",
	"--package",
	"--workspace",
	"-C",
	"-p",
	"-w",
];
const PYTHON_VALUE_LIST: &[&str] = &["--check-hash-based-pycs", "-W", "-X"];
const UV_VALUE_LIST: &[&str] = &[
	"--allow-insecure-host",
	"--cache-dir",
	"--color",
	"--config-file",
	"--config-setting",
	"--default-index",
	"--directory",
	"--env-file",
	"--exclude-newer",
	"--extra",
	"--extra-index-url",
	"--find-links",
	"--from",
	"--group",
	"--index",
	"--index-strategy",
	"--index-url",
	"--keyring-provider",
	"--link-mode",
	"--no-extra",
	"--no-group",
	"--only-group",
	"--package",
	"--prerelease",
	"--project",
	"--python",
	"--python-platform",
	"--refresh-package",
	"--reinstall-package",
	"--resolution",
	"--upgrade-package",
	"--with",
	"--with-editable",
	"--with-requirements",
	"-C",
	"-P",
	"-f",
	"-i",
	"-p",
];
const RUNNER_LIST: [Runner; 24] = [
	Runner::of(&["bunx"], NODE_VALUE_LIST),
	Runner::of(&["fvm", "exec"], &[]),
	Runner::of(&["fvm"], &[]),
	Runner::of(&["hatch", "run"], &["--env", "--project", "-e", "-p"]),
	Runner::of(
		&["mise", "exec"],
		&["--cd", "--env", "--jobs", "-C", "-E", "-j"],
	),
	Runner::of(
		&["mise", "x"],
		&["--cd", "--env", "--jobs", "-C", "-E", "-j"],
	),
	Runner {
		command_flag_list: NIX_FLAG_LIST,
		..Runner::of(&["nix"], &[])
	},
	Runner::of(&["npm", "exec"], NODE_VALUE_LIST),
	Runner::of(&["npx"], NODE_VALUE_LIST),
	Runner::of(&["pdm", "run"], &["--project", "--venv", "-p"]),
	Runner::of(&["pipenv", "run"], &["--python", "--pypi-mirror"]),
	Runner::of(
		&["pixi", "run"],
		&["--environment", "--manifest-path", "-e"],
	),
	Runner::of(&["pnpm", "dlx"], NODE_VALUE_LIST),
	Runner::of(&["pnpm", "exec"], NODE_VALUE_LIST),
	Runner::of(&["pnpm"], NODE_VALUE_LIST),
	Runner::of(
		&["poetry", "run"],
		&["--directory", "--project", "-C", "-P"],
	),
	Runner::of(&["python", "-m"], PYTHON_VALUE_LIST),
	Runner::of(&["rye", "run"], &["--pyproject"]),
	Runner::of(&["uv", "run"], UV_VALUE_LIST),
	Runner::of(&["uv", "tool", "run"], UV_VALUE_LIST),
	Runner::of(&["uvx"], UV_VALUE_LIST),
	Runner::of(&["yarn", "dlx"], NODE_VALUE_LIST),
	Runner::of(&["yarn", "run"], NODE_VALUE_LIST),
	Runner::of(&["yarn"], NODE_VALUE_LIST),
];

#[derive(Clone, Copy, Debug)]
struct Runner {
	command_flag_list: &'static [&'static str],
	start: &'static [&'static str],
	value_list: &'static [&'static str],
}

impl Runner {
	const fn of(start: &'static [&'static str], value_list: &'static [&'static str]) -> Self {
		Self {
			command_flag_list: &[],
			start,
			value_list,
		}
	}

	fn size(&self, argv: &[String]) -> Option<usize> {
		let (program, own_list) = self.start.split_first()?;
		let name = program_name(argv.first()?);
		if name != *program && name.trim_end_matches(is_version) != *program {
			return None;
		}
		let mut size = 1_usize;
		for own in own_list {
			size = self.without_option(argv, size, own);
			if argv.get(size).is_none_or(|word| word != own) {
				return None;
			}
			size = size.saturating_add(1);
		}
		if self.command_flag_list.is_empty() {
			return Some(self.without_option(argv, size, END_OF_OPTION))
				.map(|found| found.saturating_add(usize::from(is_end(argv, found))));
		}
		argv.iter()
			.position(|word| self.command_flag_list.contains(&word.as_str()))
			.map(|position| position.saturating_add(1))
	}

	fn without_option(&self, argv: &[String], start: usize, stop: &str) -> usize {
		let mut size = start;
		while let Some(word) = argv
			.get(size)
			.filter(|word| word.starts_with('-') && *word != stop)
		{
			let takes_value = self.value_list.contains(&word.as_str());
			size = size.saturating_add(if takes_value { 2 } else { 1 });
		}
		size
	}
}

pub(super) fn runner_size(argv: &[String]) -> usize {
	let mut size = 0_usize;
	while let Some(found) = RUNNER_LIST
		.iter()
		.find_map(|runner| runner.size(argv.get(size..).unwrap_or_default()))
	{
		size = size.saturating_add(found);
	}
	size.min(argv.len())
}

fn is_end(argv: &[String], position: usize) -> bool {
	argv.get(position).is_some_and(|word| word == END_OF_OPTION)
}

const fn is_version(letter: char) -> bool {
	letter.is_ascii_digit() || letter == '.'
}
