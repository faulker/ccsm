# Re-record from the project root: cargo build && vhs docs/images/demo.tape
# Runs against a fake HOME with made-up sessions (docs/images/demo-setup.sh).
Output docs/images/demo.gif
Set Shell "bash"
Set FontSize 16
Set Width 1400
Set Height 700
Set Padding 16
Set Theme "Catppuccin Mocha"
Set TypingSpeed 45ms

Hide
Type "source docs/images/demo-setup.sh && PS1='$ ' && clear" Enter
Sleep 1s
Type "ccsm" Enter
Sleep 2s
Show

Sleep 1s
Right
Sleep 800ms
Down
Sleep 800ms
Right
Sleep 800ms
Down
Sleep 2s
Down
Sleep 2s
Down
Sleep 2s
Tab
Sleep 2s
Tab
Sleep 2500ms
Type "?"
Sleep 2500ms
Escape
Sleep 500ms
Type "q"
Sleep 500ms
