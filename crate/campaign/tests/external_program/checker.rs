use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use assert_cmd::Command;
use serde_json::Value;
use tempfile::TempDir;

const EXECUTABLE: u32 = 0o755;
const HONEST: &str = include_str!("honest_checker.sh");
const PLAN: &str = "\
folder = \"project\"
image = \"none\"
source = [\"part/*.sh\"]
limit = LIMIT
count = [\"sort\"]
setting = \"unused\"

[[ignored]]
path = \".env\"
text = \"mode=plain\\n\"

[check.suite]
command = [\"bash\", \"suite.sh\"]
reader = \"bats\"
";
const PROJECT: [(&str, &str); 4] = [
	(".gitignore", ".env\n"),
	(
		"part/sum.sh",
		"sum() {\n\techo $(($1 + $2))\n}\nlarger() {\n\tif (($1 > $2)); then echo \"$1\"; else echo \"$2\"; fi\n}\n",
	),
	("part/text.sh", "greeting=\"hello\"\ncount=3\n"),
	("suite.sh", include_str!("suite.sh")),
];

#[derive(Debug)]
pub(crate) struct Bench {
	folder: TempDir,
}

#[derive(Debug)]
pub(crate) struct Walked {
	pub code: Option<i32>,
	pub error: String,
	pub output: String,
}

impl Bench {
	pub(crate) fn campaign(&self, argument_list: &[&str]) -> Walked {
		let output = Command::cargo_bin("campaign")
			.expect("no binary")
			.current_dir(self.folder.path())
			.args(argument_list)
			.output()
			.expect("not started");
		Walked {
			code: output.status.code(),
			error: String::from_utf8_lossy(&output.stderr).into_owned(),
			output: String::from_utf8_lossy(&output.stdout).into_owned(),
		}
	}

	pub(crate) fn new(trick: &str) -> Self {
		Self::with_limit(trick, 60)
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn record_list(&self, work: &str) -> Vec<Value> {
		fs::read_to_string(self.path(work).join("step.jsonl"))
			.expect("no walk")
			.lines()
			.map(|line| serde_json::from_str(line).expect("no record"))
			.collect()
	}

	pub(crate) fn walk(&self, work: &str, step: u8, more: &[&str]) -> Walked {
		let step_text = step.to_string();
		let argument_list = [
			"run",
			"plan.toml",
			"--check",
			"check",
			"--folder",
			work,
			"--step",
			&step_text,
		];
		self.campaign(&[argument_list.as_slice(), more].concat())
	}

	pub(crate) fn with_limit(trick: &str, limit: u32) -> Self {
		let bench = Self {
			folder: tempfile::tempdir().expect("no folder"),
		};
		for (name, text) in PROJECT {
			bench.write(&format!("project/{name}"), text);
		}
		bench.write("plan.toml", &PLAN.replace("LIMIT", &limit.to_string()));
		let shell = program_on_path("bash");
		bench.write(
			"check",
			&HONEST
				.replace("#!bash", &format!("#!{shell}", shell = shell.display()))
				.replace(": trick", trick),
		);
		fs::set_permissions(bench.path("check"), fs::Permissions::from_mode(EXECUTABLE))
			.expect("not executable");
		bench
	}

	fn write(&self, name: &str, text: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().expect("no parent")).expect("no folder");
		fs::write(path, text).expect("not written");
	}
}

fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").expect("PATH is unset"))
		.map(|folder| folder.join(name))
		.find(|path| path.is_file())
		.unwrap_or_else(|| panic!("{name} is not on PATH"))
}
