use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use assert_cmd::Command;
use serde_json::{Value, json};
use tempfile::TempDir;

pub(crate) const AWAIT_EDIT: &str = "cp -R part \"$work/old\"; echo >>\"$HOME/.cache/turn\"; edited() { ! diff -r part \"$work/old\" >/dev/null; }; case $(wc -l <\"$HOME/.cache/turn\") in 1) sleep 0.6 ;; 2) for _ in {1..100}; do edited && break; sleep 0.05; done ;; esac;";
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
const STEP_FILE: &str = "work/step.jsonl";
const VARIANT: &str = "
[[variant]]
setting = \"short\"
command = { suite = [\"bash\", \"suite.sh\", \"short\"] }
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
	pub(crate) fn add_step(&self, number: u8, more: &Value) {
		let mut record = self.record_list("work").remove(0);
		record["step"]["number"] = json!(number);
		for (name, value) in more.as_object().expect("no object") {
			record["step"][name] = value.clone();
		}
		self.append(&record);
	}

	fn append(&self, record: &Value) {
		let known = fs::read_to_string(self.path(STEP_FILE)).expect("no walk");
		self.write(STEP_FILE, &format!("{known}{record}\n"));
	}

	pub(crate) fn blamed(&self, seed: u8, step: u8, wanted: &str) {
		let walked = self.walk("work", step, &["--seed", &seed.to_string()]);
		assert_eq!(walked.code, Some(1_i32), "{walked:?}");
		assert!(walked.output.contains(wanted), "{wanted}: {walked:?}");
		let report = self.campaign(&["report", "work"]);
		assert!(report.output.contains(wanted), "{wanted}: {report:?}");
	}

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

	pub(crate) fn change_last_record(&self, name: &str, value: &Value) {
		let mut record_list = self.record_list("work");
		let mut last = record_list.pop().expect("no record");
		last[name] = value.clone();
		let line_list: Vec<String> = record_list
			.iter()
			.map(|record| format!("{record}\n"))
			.collect();
		self.write(STEP_FILE, &line_list.concat());
		self.append(&last);
	}

	pub(crate) fn changed(&self, name: &str, known: &str, new: &str) {
		let text = fs::read_to_string(self.path(name)).expect("not read");
		assert!(text.contains(known), "{known} is not in {name}");
		self.write(name, &text.replace(known, new));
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
			&format!(
				"#!{shell}\n{script}",
				script = HONEST.replace(": trick", trick),
				shell = shell.display()
			),
		);
		fs::set_permissions(bench.path("check"), fs::Permissions::from_mode(EXECUTABLE))
			.expect("not executable");
		bench
	}

	pub(crate) fn with_variant(trick: &str) -> Self {
		let bench = Self::new(trick);
		bench.write(
			"plan.toml",
			&[&PLAN.replace("LIMIT", "60"), VARIANT].concat(),
		);
		bench
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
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

pub(crate) fn written(path: &str, content: &str) -> Value {
	json!({ "write": {
		"content": content, "is_executable": false, "manner": "in_place", "path": path
	} })
}
