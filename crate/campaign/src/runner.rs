use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use capture::{Call, Capture};
use clock::Clock;

use crate::trouble::{Attempt, OnDisk as _, Trouble};

const CHILD_TIME_FIELD: usize = 13;
const GRACE: &str = "--kill-after=20";
const OWN_TIME_FILE: &str = "/proc/self/stat";
const PRESERVED: &str = "--preserve-status";
const TICK_MILLISECOND: u64 = 10;
const TIMED_OUT_LIST: [i32; 2] = [124, 137];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Signal {
	Interrupt,
	Kill,
	Terminate,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ended {
	pub code: Option<i32>,
	pub cpu_ms: u64,
	pub error: Vec<u8>,
	pub is_late: bool,
	pub output: Vec<u8>,
	pub wall_ms: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct Runner<'run> {
	pub capture: &'run dyn Capture,
	pub clock: &'run dyn Clock,
	pub limit: Duration,
}

impl Ended {
	pub(crate) fn passed(&self) -> bool {
		self.code == Some(0)
	}

	pub(crate) fn text(&self) -> String {
		[&self.output, &self.error]
			.map(|part| String::from_utf8_lossy(part).into_owned())
			.join("\n")
	}
}

impl Runner<'_> {
	fn captured(&self, call: &Call) -> Attempt<Ended> {
		let cpu_before = child_millisecond()?;
		let start = self.clock.elapsed();
		let captured = self.capture.run(call).map_err(|error| {
			Trouble::Program(format!(
				"cannot start `{command}`: {error}",
				command = shown(call)
			))
		})?;
		let wall = self.clock.elapsed().saturating_sub(start);
		Ok(Ended {
			code: captured.code,
			cpu_ms: child_millisecond()?.saturating_sub(cpu_before),
			error: captured.stderr,
			is_late: false,
			output: captured.stdout,
			wall_ms: millisecond(wall),
		})
	}

	pub(crate) fn must(&self, call: &Call) -> Attempt<Ended> {
		let ended = self.run(call)?;
		if ended.passed() {
			return Ok(ended);
		}
		Err(Trouble::Program(format!(
			"`{command}` in {folder} failed: {text}",
			command = shown(call),
			folder = call.directory().display(),
			text = ended.text().trim()
		)))
	}

	pub(crate) fn now(&self) -> SystemTime {
		SystemTime::UNIX_EPOCH
			.checked_add(self.clock.now().as_duration().unsigned_abs())
			.unwrap_or(SystemTime::UNIX_EPOCH)
	}

	pub(crate) fn pause(&self, duration: Duration) -> Attempt<()> {
		let call = Call::new("sleep", "/").argument(second_text(duration));
		self.captured(&call).map(|_: Ended| ())
	}

	pub(crate) fn run(&self, call: &Call) -> Attempt<Ended> {
		let limit = [OsString::from(GRACE), second_text(self.limit).into()];
		self.captured(&under_timeout(call, limit))
			.map(|ended| Ended {
				is_late: ended
					.code
					.is_some_and(|code| TIMED_OUT_LIST.contains(&code)),
				..ended
			})
	}

	pub(crate) fn stopped(&self, call: &Call, signal: Signal, after: Duration) -> Attempt<Ended> {
		let option_list = match signal {
			Signal::Interrupt => ["--signal=INT", PRESERVED],
			Signal::Kill => ["--signal=KILL", "--foreground"],
			Signal::Terminate => ["--signal=TERM", "--foreground"],
		};
		let argument_list = option_list
			.into_iter()
			.chain([PRESERVED, GRACE])
			.map(OsString::from)
			.chain([second_text(after).into()]);
		self.captured(&under_timeout(call, argument_list))
	}
}

fn child_millisecond() -> Attempt<u64> {
	let path = Path::new(OWN_TIME_FILE);
	let text = fs::read_to_string(path).at("read", path)?;
	let tick: u64 = text
		.rsplit_once(") ")
		.map_or("", |(_, rest)| rest)
		.split(' ')
		.skip(CHILD_TIME_FIELD)
		.take(2)
		.filter_map(|field| field.parse::<u64>().ok())
		.sum();
	Ok(tick.saturating_mul(TICK_MILLISECOND))
}

pub(crate) fn millisecond(duration: Duration) -> u64 {
	u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn second_text(duration: Duration) -> String {
	format!("{second:.3}", second = duration.as_secs_f64())
}

pub(crate) fn shown(call: &Call) -> String {
	call.argv()
		.into_iter()
		.map(|word| word.to_string_lossy().into_owned())
		.collect::<Vec<_>>()
		.join(" ")
}

fn under_timeout<L>(call: &Call, option_list: L) -> Call
where
	L: IntoIterator<Item = OsString>,
{
	let bare = Call::new("timeout", call.directory())
		.env_clear()
		.argument_list(option_list)
		.argument_list(call.argv())
		.with_stdin(call.stdin());
	call.env_list()
		.iter()
		.fold(bare, |known, setting| match &setting.value {
			Some(value) => known.env(&setting.name, value),
			None => known.env_remove(&setting.name),
		})
}
