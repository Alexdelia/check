use std::io;
use std::process;
use std::time::Duration;

use capture::LocalFuture;
use once::{Flight, FlightHolder, FlightLead, FlightRun, Key};
use verdict::Remark;

use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::leader_start::LeaderStart;
use crate::stored::{Recalled, recalled};

const LOOK_EVERY: Duration = Duration::from_millis(100);
const NOTICE_AFTER: Duration = Duration::from_secs(10);
const RETRY: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub(crate) enum FlightTurn {
	Answered(Box<CheckEnd>),
	Led(Option<FlightLead>),
}

pub(crate) fn flight_turn<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, FlightTurn> {
	Box::pin(async move {
		let key = job.ready.flight();
		match led(job, &key).await {
			Ok(turn) => turn,
			Err(error) => {
				job.run.warn_cache(&error);
				FlightTurn::Led(None)
			}
		}
	})
}

fn led<'call>(
	job: &'call CheckJob<'call>,
	key: &'call Key,
) -> LocalFuture<'call, io::Result<FlightTurn>> {
	Box::pin(async move {
		let clock = job.run.session.clock();
		let flight = job.run.opened.store.store().flight(key);
		let mut is_told = false;
		loop {
			let since = clock.now();
			if let Some(lead) = flight.try_lead(&flight_run(job))? {
				return Ok(stored_end(job).await.map_or_else(
					|| FlightTurn::Led(Some(lead)),
					|end| FlightTurn::Answered(Box::new(end)),
				));
			}
			if let Some(row) = job.row {
				row.waiting();
			}
			let holder = flight.holder()?;
			if holder.is_none() {
				clock.sleep(RETRY).await;
			}
			if !released(job, &flight, holder.as_ref(), &mut is_told).await? {
				return Ok(FlightTurn::Answered(Box::new(CheckEnd::broken(format!(
					"timed out after {limit} while waiting for {holder}",
					holder = holder_text(holder.as_ref()),
					limit = duration_text(job.time_limit().duration()),
				)))));
			}
			if let Some(end) = stored_end(job).await {
				return Ok(FlightTurn::Answered(Box::new(end)));
			}
			let store = &job.run.opened.store;
			if !job.planned.check.recorded
				&& let Some(end) = store.end_since(key, since, clock.now())?
				&& end.holds_for(job.time_limit().duration())
			{
				return Ok(FlightTurn::Answered(Box::new(CheckEnd::from(end))));
			}
		}
	})
}

fn flight_run(job: &CheckJob<'_>) -> FlightRun {
	FlightRun {
		label: job.planned.check.name.clone(),
		pid: process::id(),
		run_dir: job.run.session.run_dir().to_path_buf(),
		started: job.run.session.clock().now(),
	}
}

fn released<'call>(
	job: &'call CheckJob<'call>,
	flight: &'call Flight,
	holder: Option<&'call FlightHolder>,
	is_told: &'call mut bool,
) -> LocalFuture<'call, io::Result<bool>> {
	Box::pin(async move {
		let clock = job.run.session.clock();
		let key = job.ready.flight();
		let is_over = || {
			holder
				.and_then(|leader| LeaderStart::of(leader, &key))
				.is_some_and(|start| start.is_over(job.time_limit().whole(), clock.now()))
		};
		let begun = clock.elapsed();
		let mut released = flight.released(clock);
		loop {
			tokio::select! {
				biased;
				end = &mut released => return end.map(|()| true),
				() = clock.sleep(LOOK_EVERY) => {}
			}
			if is_over() {
				return Ok(false);
			}
			if !*is_told && clock.elapsed().saturating_sub(begun) >= NOTICE_AFTER {
				*is_told = true;
				job.waits(&holder_text(holder));
			}
		}
	})
}

fn stored_end<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<CheckEnd>> {
	Box::pin(async move {
		if job.run.opened.is_forced {
			return None;
		}
		let now = job.run.session.clock().now();
		match recalled(job.run.opened, job.planned, now).await {
			Recalled::Failed(failure_list) => Some(CheckEnd::stored(&failure_list)),
			Recalled::Passed(count) => Some(stored_pass(&job.planned.check.name, count)),
			Recalled::Unknown => None,
		}
	})
}

fn stored_pass(name: &str, left_out: usize) -> CheckEnd {
	let mut end = CheckEnd::stored(&[]);
	if left_out > 0 {
		end.warning_list
			.push(Warning::from(&Remark::left_out(name, left_out)));
	}
	end
}

fn holder_text(holder: Option<&FlightHolder>) -> String {
	match holder {
		Some(FlightHolder::Named(run)) if run.run_dir.is_dir() => format!(
			"check (pid {pid}), log {log}",
			log = run.run_dir.display(),
			pid = run.pid
		),
		Some(FlightHolder::Named(run)) => format!("check (pid {pid})", pid = run.pid),
		Some(FlightHolder::Unnamed) | None => "another check".to_owned(),
	}
}

pub(crate) fn duration_text(duration: Duration) -> String {
	let second = duration.as_secs();
	match (second.div_euclid(60), second.rem_euclid(60)) {
		(0, 0) => format!("{milli}ms", milli = duration.as_millis()),
		(0, rest) => format!("{rest}s"),
		(minute, 0) => format!("{minute}m"),
		(minute, rest) => format!("{minute}m {rest}s"),
	}
}
