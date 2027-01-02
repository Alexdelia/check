use crate::call::{Call, NONE};
use crate::deed::Deed;
use crate::signal_way::{Receiver, SignalWay};

const OF_A_FILE: Deed = Deed::Signal(SignalWay::SentByFile);
const TO_A_PROCESS: Deed = Deed::Signal(SignalWay::Sent(1, Receiver::Process));
const TO_A_THREAD: Deed = Deed::Signal(SignalWay::Sent(2, Receiver::Thread));

pub(crate) static SIGNAL_LIST: [Call; 18] = [
	Call::new(
		"alarm",
		[37, NONE, 27],
		Deed::Signal(SignalWay::SentByAlarm),
	),
	Call::new("fcntl", [72, 25, 55], OF_A_FILE),
	Call::new("fcntl64", [NONE, NONE, 221], OF_A_FILE),
	Call::new("ioctl", [16, 29, 54], Deed::Signal(SignalWay::SentByOwner)),
	Call::new("kill", [62, 129, 37], TO_A_PROCESS),
	Call::new(
		"mq_notify",
		[244, 184, 281],
		Deed::Signal(SignalWay::SentByEvent),
	),
	Call::new(
		"pidfd_send_signal",
		[424; 3],
		Deed::Signal(SignalWay::Sent(1, Receiver::Descriptor)),
	),
	Call::new(
		"prlimit64",
		[302, 261, 340],
		Deed::Signal(SignalWay::SentAtLimitOf),
	),
	Call::new(
		"rt_sigaction",
		[13, 134, 174],
		Deed::Signal(SignalWay::Handled(1)),
	),
	Call::new("rt_sigqueueinfo", [129, 138, 178], TO_A_PROCESS),
	Call::new("rt_tgsigqueueinfo", [297, 240, 335], TO_A_THREAD),
	Call::new(
		"setitimer",
		[38, 103, 104],
		Deed::Signal(SignalWay::SentByTimer),
	),
	Call::new(
		"setrlimit",
		[160, 164, 75],
		Deed::Signal(SignalWay::SentAtLimit),
	),
	Call::new(
		"sigaction",
		[NONE, NONE, 67],
		Deed::Signal(SignalWay::Handled(2)),
	),
	Call::new(
		"signal",
		[NONE, NONE, 48],
		Deed::Signal(SignalWay::HandledOnce),
	),
	Call::new("tgkill", [234, 131, 270], TO_A_THREAD),
	Call::new(
		"timer_create",
		[222, 107, 259],
		Deed::Signal(SignalWay::SentByEvent),
	),
	Call::new("tkill", [200, 130, 238], TO_A_PROCESS),
];
