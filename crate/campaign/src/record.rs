use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::answer::Answer;
use crate::asked::OpenStep;
use crate::difference::Difference;
use crate::project::Project;
use crate::step::Step;
use crate::trouble::{Attempt, OnDisk as _, Trouble};
use crate::truth::PlainMap;

const HEAD_FILE: &str = "walk.json";
const LINE_END: u8 = b'\n';
const OPEN_FILE: &str = "open.json";
const STEP_FILE: &str = "step.jsonl";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct WalkHead {
	pub check: PathBuf,
	#[serde(default)]
	pub check_content: String,
	pub plan_name: String,
	pub plan_text: String,
	pub project: Project,
	pub seed: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct StepRecord {
	pub answer: Answer,
	pub damage: Vec<String>,
	pub difference: Vec<Difference>,
	pub disturbed: Vec<Answer>,
	#[serde(default)]
	pub flaky: Vec<String>,
	pub is_from_nothing: bool,
	#[serde(default)]
	pub is_hit: Option<bool>,
	pub step: Step,
	pub truth: PlainMap,
	#[serde(default)]
	pub unsteady: Vec<String>,
	pub without_truth: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct WalkFolder {
	pub root: PathBuf,
}

impl StepRecord {
	fn bare(&self) -> Self {
		Self {
			answer: self.answer.bare(),
			disturbed: self.disturbed.iter().map(Answer::bare).collect(),
			..self.clone()
		}
	}
}

impl WalkFolder {
	pub(crate) fn append(&self, record: &StepRecord) -> Attempt<()> {
		let path = self.root.join(STEP_FILE);
		let mut line = json_text(&record.bare())?.into_bytes();
		line.push(LINE_END);
		OpenOptions::new()
			.append(true)
			.create(true)
			.open(&path)
			.and_then(|mut file| file.write_all(&line))
			.at("write", &path)
	}

	pub(crate) fn head(&self) -> Attempt<Option<WalkHead>> {
		read_json(&self.root.join(HEAD_FILE))
	}

	pub(crate) fn kept_step_list(&self) -> Attempt<Vec<StepRecord>> {
		let path = self.root.join(STEP_FILE);
		let byte_list = self.step_byte_list()?;
		let whole = whole_line_list(&byte_list).len();
		if whole < byte_list.len() {
			OpenOptions::new()
				.write(true)
				.open(&path)
				.and_then(|file| file.set_len(u64::try_from(whole).unwrap_or(u64::MAX)))
				.at("cut", &path)?;
		}
		self.step_list()
	}

	pub(crate) fn known_head(&self) -> Attempt<WalkHead> {
		self.head()?.ok_or_else(|| {
			Trouble::Usage(format!(
				"no walk in {root}, start one with `campaign run`",
				root = self.root.display()
			))
		})
	}

	pub(crate) fn open_step(&self) -> Attempt<Option<OpenStep>> {
		read_json(&self.root.join(OPEN_FILE))
	}

	fn step_byte_list(&self) -> Attempt<Vec<u8>> {
		let path = self.root.join(STEP_FILE);
		match fs::read(&path) {
			Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
			read => read.at("read", &path),
		}
	}

	pub(crate) fn step_list(&self) -> Attempt<Vec<StepRecord>> {
		let path = self.root.join(STEP_FILE);
		whole_line_list(&self.step_byte_list()?)
			.split(|byte| *byte == LINE_END)
			.filter(|line| !line.is_empty())
			.map(|line| serde_json::from_slice(line).map_err(|error| unreadable(&path, &error)))
			.collect()
	}

	pub(crate) fn write_head(&self, head: &WalkHead) -> Attempt<()> {
		self.write_whole(HEAD_FILE, &json_text(head)?)
	}

	pub(crate) fn write_open(&self, open: &OpenStep) -> Attempt<()> {
		self.write_whole(OPEN_FILE, &json_text(open)?)
	}

	fn write_whole(&self, name: &str, text: &str) -> Attempt<()> {
		let draft = self.root.join(format!("{name}.draft"));
		let path = self.root.join(name);
		fs::write(&draft, text).at("write", &draft)?;
		fs::rename(&draft, &path).at("write", &path)
	}
}

pub(crate) fn json_text<T>(value: &T) -> Attempt<String>
where
	T: Serialize,
{
	serde_json::to_string(value)
		.map_err(|error| Trouble::Disk(format!("cannot write JSON: {error}")))
}

fn read_json<T>(path: &Path) -> Attempt<Option<T>>
where
	T: DeserializeOwned,
{
	let text = match fs::read_to_string(path) {
		Ok(text) => text,
		Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
		Err(error) => return Err(error).at("read", path),
	};
	serde_json::from_str(&text)
		.map(Some)
		.map_err(|error| unreadable(path, &error))
}

fn unreadable(path: &Path, error: &serde_json::Error) -> Trouble {
	Trouble::Disk(format!(
		"{path} is not readable: {error}",
		path = path.display()
	))
}

fn whole_line_list(byte_list: &[u8]) -> &[u8] {
	let whole = byte_list
		.iter()
		.rposition(|byte| *byte == LINE_END)
		.map_or(0, |at| at.saturating_add(1));
	byte_list.get(..whole).unwrap_or_default()
}
