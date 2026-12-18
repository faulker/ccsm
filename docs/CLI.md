# ccsm CLI reference

Command-line flags.

[Back to README](../README.md)

## Command-line flags

```sh
ccsm                          # open the TUI
ccsm ~/projects/my-app        # only sessions from that directory
ccsm --flat                   # start in flat view
ccsm --live                   # only running tmux sessions (implies --flat)
ccsm --new                    # skip the TUI; start a live Claude session here and attach
ccsm --spawn                  # from inside a live session: new Claude session and switch to it
ccsm --watch                  # watcher daemon in the foreground (usually not needed)
ccsm --watch-status           # watcher health and job summary
ccsm --usage                  # print 5-hour and 7-day usage and exit
ccsm --help                   # print all options and exit (also -h)
```

`--new` and `--spawn` are Claude-only. After Claude exits, `--new` relaunches ccsm.

An unknown flag or a second path prints an error and exits with code 2.
