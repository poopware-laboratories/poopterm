//! The PTY benchmark stages need a POSIX PTY; on Windows they are not wired
//! to ConPTY yet, and say so instead of measuring something else.
use std::error::Error;

use super::corpus::Size;

/// Whether the terminal processes output on its way to us. Kept so the
/// report names the same stages on every platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
	Cooked,
	Raw,
}

type Outcome<T> = Result<T, Box<dyn Error>>;

pub(crate) fn rate(_data: &[u8], _size: Size, _mode: Mode, _pipeline: bool) -> Outcome<f64> {
	Err("PTY benchmark stages are not available on Windows yet".into())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::bench::{Options, benchmark, options, report::Stage};

	const SMALL: Size = Size { cols: 40, rows: 12 };

	fn unavailable() -> String {
		"PTY benchmark stages are not available on Windows yet".into()
	}

	fn parsed(args: &[&str]) -> Options {
		options(args.iter().map(|arg| arg.to_string())).unwrap()
	}

	#[test]
	fn the_stage_refuses_to_measure_on_windows_in_every_mode() {
		for (mode, pipeline) in [
			(Mode::Cooked, false),
			(Mode::Cooked, true),
			(Mode::Raw, false),
			(Mode::Raw, true),
		] {
			for data in [&b""[..], b"some workload output"] {
				let error = rate(data, SMALL, mode, pipeline).unwrap_err();
				assert_eq!(error.to_string(), unavailable(), "{mode:?} {pipeline}");
			}
		}
	}

	#[test]
	fn modes_are_named_for_the_report_and_compare_by_value() {
		assert_eq!(format!("{:?} {:?}", Mode::Cooked, Mode::Raw), "Cooked Raw");
		let mode = Mode::Raw;
		let copied = mode;
		assert_eq!(copied, Mode::Raw);
		assert_ne!(Mode::Cooked, Mode::Raw);
	}

	#[test]
	fn a_pty_run_fails_instead_of_reporting_a_made_up_number() {
		let options = parsed(&["--stages", "pty", "--only", "log", "--kib", "1"]);
		assert_eq!(options.stages, [Stage::Pty(Mode::Cooked)]);
		let error = benchmark(options, None).err().unwrap();
		assert_eq!(error.to_string(), unavailable());
	}

	#[test]
	fn a_pipeline_run_fails_the_same_way() {
		let options = parsed(&["--stages", "pipeline-raw", "--only", "log", "--kib", "1"]);
		assert_eq!(options.stages, [Stage::Pipeline(Mode::Raw)]);
		let error = benchmark(options, None).err().unwrap();
		assert_eq!(error.to_string(), unavailable());
	}

	#[test]
	fn terminal_runs_select_both_pty_modes() {
		let stages = parsed(&["--terminal"]).stages;
		for stage in [
			Stage::Pty(Mode::Cooked),
			Stage::Pty(Mode::Raw),
			Stage::Terminal(Mode::Cooked),
			Stage::Terminal(Mode::Raw),
		] {
			assert!(stages.contains(&stage), "{stages:?}");
		}
	}
}
