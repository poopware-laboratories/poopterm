# poopterm: loaded from XDG_DATA_DIRS. Removes poopterm's entry from
# XDG_DATA_DIRS so child programs see your original value.
if 'POOPTERM_NU_DATA_DIR' in $env {
	$env.XDG_DATA_DIRS = ($env.XDG_DATA_DIRS | str replace $"($env.POOPTERM_NU_DATA_DIR):" '')
	hide-env POOPTERM_NU_DATA_DIR
}
