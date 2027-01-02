use std::io;

use launcher::PR_SET_CHILD_SUBREAPER;

use crate::watch::caller::{Caller, number};
use crate::watch::changed::Changed;
use crate::watch::finding::Finding;

const ACTION: u64 = 0x7fff_0000;
const FILTER_MODE_OF_PRCTL: u64 = 2;
const NEW_LISTENER: u64 = 8;
const RETURN: u64 = 0x06;
const SET_FILTER_OF_SECCOMP: u64 = 1;
const STEP: usize = 8;
const STRICT_MODE_OF_PRCTL: u64 = 1;
const STRICT_MODE_OF_SECCOMP: u64 = 0;
const TELL_THE_TRACER: u64 = 0x7ff0_0000;

pub(crate) fn filtered(caller: &mut Caller<'_>) -> io::Result<()> {
	if caller.argument(0) == STRICT_MODE_OF_SECCOMP {
		caller.tell(Finding::Changed(Changed::Strict));
	}
	if caller.argument(0) != SET_FILTER_OF_SECCOMP {
		return Ok(());
	}
	if caller.argument(1) & NEW_LISTENER != 0 {
		caller.tell(Finding::Changed(Changed::Listener));
		return Ok(());
	}
	told_to_a_tracer(caller)
}

pub(crate) fn asked_with_prctl(caller: &mut Caller<'_>) -> io::Result<()> {
	if caller.argument(0) != u64::from(PR_SET_CHILD_SUBREAPER) {
		return filtered_by_prctl(caller);
	}
	if caller.argument(1) != 0 {
		caller.tell(Finding::Adopter);
	}
	Ok(())
}

fn filtered_by_prctl(caller: &mut Caller<'_>) -> io::Result<()> {
	match caller.argument(1) {
		FILTER_MODE_OF_PRCTL => return told_to_a_tracer(caller),
		STRICT_MODE_OF_PRCTL => caller.tell(Finding::Changed(Changed::Strict)),
		_ => {}
	}
	Ok(())
}

fn told_to_a_tracer(caller: &mut Caller<'_>) -> io::Result<()> {
	if caller.is_blind {
		caller.tell(Finding::Changed(Changed::Tracer));
		return Ok(());
	}
	let program = caller.argument(2);
	let step = if caller.is_short { 4 } else { 8 };
	let count = number(&caller.byte_list(program, 2)?);
	let code_at = caller.word(program.saturating_add(step))?;
	let length = usize::try_from(count)
		.unwrap_or_default()
		.saturating_mul(STEP);
	let code = caller.byte_list(code_at, length)?;
	let tells = code.chunks(STEP).any(|line| {
		let (kind, rest) = line.split_at_checked(4).unwrap_or_default();
		number(kind) & 0xffff == RETURN && number(rest) & ACTION == TELL_THE_TRACER
	});
	if tells {
		caller.tell(Finding::Changed(Changed::Tracer));
	}
	Ok(())
}
