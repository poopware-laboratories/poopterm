# >>> poopterm shell integration >>>
# Source this file from your config.nu to report command lines to Poopterm.
# Nushell marks prompts and commands (OSC 133) and reports the working
# directory (OSC 7) itself, as $env.config.shell_integration sets; its marks
# leave out the command line, which this adds with OSC 633 E.

# Escapes a command line for OSC 633 E: backslashes, `;` and control
# characters become \xAB, so none of them can end the sequence early.
def __poopterm_escape_command []: string -> string {
	let digits = [0 1 2 3 4 5 6 7 8 9 a b c d e f]
	mut text = ($in | str replace --all '\' '\\' | str replace --all ';' '\x3b')
	for code in (0..31 | append 127) {
		let escaped = $"\\x($digits | get ($code // 16))($digits | get ($code mod 16))"
		$text = ($text | str replace --all (char --integer $code) $escaped)
	}
	$text
}

# Remote hosts rarely have poopterm's terminfo entry, so a command line that
# runs ssh gets a common TERM until the next prompt. Changing TERM here,
# rather than wrapping ssh, keeps any ssh command of your own working, and
# leaves everything else (SSH_AUTH_SOCK, agent forwarding) as it was. Set
# POOPTERM_SSH_KEEP_TERM=1 to keep xterm-poopterm.
def --env __poopterm_before_command [line: string] {
	if $env.TERM? == 'xterm-poopterm' and 'POOPTERM_SSH_KEEP_TERM' not-in $env and $line =~ '(^|[\s;|(])\^?ssh(\s|$)' {
		$env.TERM = 'xterm-256color'
		$env.__POOPTERM_RESTORE_TERM = 'xterm-poopterm'
	}
	print --no-newline $"\e]633;E;($line | __poopterm_escape_command)\e\\"
}

def --env __poopterm_before_prompt [] {
	if '__POOPTERM_RESTORE_TERM' in $env {
		$env.TERM = $env.__POOPTERM_RESTORE_TERM
		hide-env __POOPTERM_RESTORE_TERM
	}
}

# Adds the hooks once, even when this file is loaded twice.
do --env {
	let hooks = $env.config.hooks
	let ours = {|hook|
		($hook | describe) == 'closure' and (view source $hook | str contains '__poopterm_before')
	}
	if not ($hooks.pre_execution | any $ours) {
		$env.config.hooks.pre_execution = ($hooks.pre_execution | append {||
			__poopterm_before_command (commandline)
		})
		$env.config.hooks.pre_prompt = ($hooks.pre_prompt | append {|| __poopterm_before_prompt })
	}
}
# <<< poopterm shell integration <<<
