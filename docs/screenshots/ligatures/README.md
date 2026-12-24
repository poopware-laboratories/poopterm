# Programming ligatures

`jetbrains-mono.png` renders `-> == != <= >= ... www` through the terminal
grid with JetBrainsMono Nerd Font. The font's `calt` substitutions replace
each character with a contextual component, so the ligature is drawn by the
ordinary per-cell renderer, not by merging cells into one glyph.

The screenshot is monochrome, 10×20 cells, default colors.
