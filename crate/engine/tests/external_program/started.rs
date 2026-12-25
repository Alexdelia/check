use std::fs;
use std::path::Path;
use std::thread::{JoinHandle, spawn, yield_now};

use capture::{Call, Capture as _, Captured, System};

use crate::project::Project;

const LAUNCHER: &str = "echo $$ >\"$0\"; exec \"$@\"";
const POLL_LIMIT: usize = 20_000_000;

pub(crate) struct Started {
	end: JoinHandle<Captured>,
	pid: String,
}

impl Started {
	pub(crate) fn end(self) -> Captured {
		self.end.join().unwrap()
	}

	pub(crate) fn has_flight(&self, project: &Project) -> bool {
		self.has_open(&project.path("cache/verdict/v1/flight"))
	}

	pub(crate) fn has_open(&self, folder: &Path) -> bool {
		fs::read_dir(format!("/proc/{pid}/fd", pid = self.pid)).is_ok_and(|mut entry_list| {
			entry_list.any(|entry| {
				fs::read_link(entry.unwrap().path()).is_ok_and(|path| path.starts_with(folder))
			})
		})
	}

	pub(crate) fn is_waiting(&self, project: &Project) -> bool {
		let folder = project.path("tmp/check-1000/log");
		let name = format!("_{pid}", pid = self.pid);
		fs::read_dir(folder)
			.into_iter()
			.flatten()
			.map(|entry| entry.unwrap().path())
			.filter(|path| path.to_str().unwrap().ends_with(&name))
			.any(|path| {
				fs::read_to_string(path.join("events.jsonl"))
					.is_ok_and(|text| text.contains("report_row_waiting"))
			})
	}

	pub(crate) fn new(project: &Project, name: &str, argument_list: &[&str]) -> Self {
		let fifo = project.fifo(&format!("{name}.pid"));
		let engine = project.call(argument_list);
		let call = engine
			.env_list()
			.iter()
			.fold(
				Call::new("bash", project.root()).env_clear(),
				|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
			)
			.argument_list(["-c", LAUNCHER])
			.argument(&fifo)
			.argument_list(engine.argv());
		let end = spawn(move || System.run(&call).unwrap());
		Self {
			end,
			pid: fs::read_to_string(fifo).unwrap().trim().to_owned(),
		}
	}

	pub(crate) fn pid(&self) -> &str {
		&self.pid
	}

	pub(crate) fn signal(&self, project: &Project, signal: &str) {
		drop(project.run("kill", &[signal, &self.pid]));
	}
}

pub(crate) fn is_alive(pid: &str) -> bool {
	fs::read_to_string(format!("/proc/{pid}/stat", pid = pid.trim()))
		.is_ok_and(|stat| !stat.rsplit(')').next().unwrap().starts_with(" Z"))
}

pub(crate) fn wait_until(is_done: &dyn Fn() -> bool) {
	for _ in 0..POLL_LIMIT {
		if is_done() {
			return;
		}
		yield_now();
	}
	panic!("it never happened");
}
