use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::Git;
use crate::place::removed;
use crate::plan::{Plan, PlanFile};
use crate::trouble::{Attempt, OnDisk as _, Trouble};

pub(crate) const SETTING_FILE: &str = "check.toml";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Project {
	pub commit_list: Vec<String>,
	pub setting: String,
}

impl Project {
	pub(crate) fn made(
		source: &Git<'_>,
		trial: &Git<'_>,
		file: &PlanFile,
		check: &Path,
	) -> Attempt<Self> {
		let origin = fetched(source, file)?;
		let known_list = replayed_list(source, &file.plan, &origin)?;
		let setting = match &file.plan.setting {
			Some(text) => text.clone(),
			None => initial_setting(source, trial, &file.plan, &known_list, check)?,
		};
		let mut commit_list: Vec<String> = Vec::new();
		for known in &known_list {
			let commit = with_setting(source, known, &setting, commit_list.last())?;
			commit_list.push(commit);
		}
		if let (Some(first), Some(last)) = (commit_list.first(), commit_list.last()) {
			source.run(&["checkout", "--quiet", "--detach", first])?;
			source.run(&["branch", "--force", "main", first])?;
			source.run(&["branch", "--force", "next", last])?;
			source.run(&["checkout", "--quiet", "main"])?;
		}
		Ok(Self {
			commit_list,
			setting,
		})
	}
}

fn copied(source: &Git<'_>, folder: &Path) -> Attempt<String> {
	let target = source.place.repository();
	fs::create_dir_all(&target).at("make", &target)?;
	let mut from = folder.canonicalize().at("read", folder)?.into_os_string();
	from.push("/.");
	let call = source
		.place
		.call("cp")
		.argument_list(["-R", "--"])
		.argument(from)
		.argument(".");
	drop(source.runner.must(&call)?);
	source.run(&["init", "--quiet", "--initial-branch=main"])?;
	source.run(&["add", "--all"])?;
	source.run(&["commit", "--quiet", "--message=start"])?;
	source.text(&["rev-parse", "HEAD"])
}

fn fetched(source: &Git<'_>, file: &PlanFile) -> Attempt<String> {
	removed(&source.place.root)?;
	source.place.prepared()?;
	if let Some(folder) = &file.plan.folder {
		return copied(source, &file.near("").join(folder));
	}
	let url = file.plan.url.as_deref().unwrap_or_default();
	let commit = file.plan.commit.as_deref().unwrap_or_default();
	drop(
		source.runner.must(
			&source
				.place
				.git_in(&source.place.root)
				.argument_list(["clone", "--quiet", "--", url, "repo"]),
		)?,
	);
	source.run(&["checkout", "--quiet", "--detach", commit])?;
	source.text(&["rev-parse", "HEAD"])
}

fn initial_setting(
	source: &Git<'_>,
	trial: &Git<'_>,
	plan: &Plan,
	known_list: &[String],
	check: &Path,
) -> Attempt<String> {
	let first = known_list.first().map_or("HEAD", String::as_str);
	prepared(trial, plan, &source.place.repository().to_string_lossy())?;
	trial.run(&["checkout", "--quiet", "--detach", first])?;
	let call = trial.place.call(check).argument("init");
	let ended = trial.runner.run(&call)?;
	let path = trial.place.repository().join(SETTING_FILE);
	let text = fs::read_to_string(&path).map_err(|error| {
		Trouble::Program(format!(
			"`check init` wrote no {SETTING_FILE}: {error}: {text}",
			text = ended.text().trim()
		))
	})?;
	removed(&trial.place.root)?;
	Ok(text)
}

pub(crate) fn prepared(git: &Git<'_>, plan: &Plan, source: &str) -> Attempt<()> {
	removed(&git.place.root)?;
	git.place.prepared()?;
	drop(
		git.runner
			.must(&git.place.git_in(&git.place.root).argument_list([
				"clone",
				"--quiet",
				"--no-hardlinks",
				"--",
				source,
				"repo",
			]))?,
	);
	for (name, value) in [
		("user.name", "campaign"),
		("user.email", "campaign@example.invalid"),
	] {
		git.run(&["config", name, value])?;
	}
	git.run(&["switch", "--quiet", "--create", "work"])?;
	for input in &plan.ignored {
		let path = git.place.repository().join(&input.path);
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent).at("make", parent)?;
		}
		fs::write(&path, &input.text).at("write", &path)?;
	}
	for argv in &plan.prepare {
		drop(git.runner.must(&git.place.command(argv))?);
	}
	git.place.mark_ready()
}

pub(crate) fn refreshed(git: &Git<'_>, plan: &Plan) -> Attempt<Vec<String>> {
	let mut trouble_list = Vec::new();
	for argv in &plan.refresh {
		let call = git.place.command(argv);
		if git.runner.run(&call)?.passed() {
			continue;
		}
		let again = git.runner.run(&call)?;
		if !again.passed() {
			trouble_list.push(format!(
				"`{command}` failed twice in {folder}: {text}",
				command = argv.join(" "),
				folder = git.place.root.display(),
				text = again.text().trim()
			));
		}
	}
	Ok(trouble_list)
}

fn replayed_list(source: &Git<'_>, plan: &Plan, origin: &str) -> Attempt<Vec<String>> {
	let count = format!("--max-count={count}", count = plan.replay.saturating_add(1));
	Ok(source
		.text(&["rev-list", "--first-parent", "--reverse", &count, origin])?
		.lines()
		.map(ToOwned::to_owned)
		.collect())
}

fn with_setting(
	source: &Git<'_>,
	known: &str,
	setting: &str,
	parent: Option<&String>,
) -> Attempt<String> {
	let index: PathBuf = source.place.root.join("index");
	let run = |argument_list: &[&str], input: &str| {
		let call = source
			.call(argument_list)
			.env("GIT_INDEX_FILE", &index)
			.with_stdin(input);
		source
			.runner
			.must(&call)
			.map(|ended| String::from_utf8_lossy(&ended.output).trim().to_owned())
	};
	drop(run(&["read-tree", known], "")?);
	let blob = run(&["hash-object", "-w", "--stdin"], setting)?;
	let entry = format!("100644,{blob},{SETTING_FILE}");
	drop(run(&["update-index", "--add", "--cacheinfo", &entry], "")?);
	let tree = run(&["write-tree"], "")?;
	let message = format!("--message=replay {known}");
	let mut argument_list = vec!["commit-tree", &tree, "-m", &message];
	if let Some(known_parent) = parent {
		argument_list.extend(["-p", known_parent]);
	}
	run(&argument_list, "")
}
