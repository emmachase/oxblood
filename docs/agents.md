# Seeing and using an app from a shell

`ox` runs an app made with oxblood without a window and hands it commands. It never touches the real mouse, keyboard,
clipboard or screen. The program needs the driver in it, which costs about 350 KB, so that's a feature: `drive` in the app
turns on `oxblood/drive`, as in [examples/counter](../examples/counter/Cargo.toml). `ox new` makes an app that has it. In the
app's folder:

```text
cargo install --path path/to/oxblood/tools/ox
cargo build --features drive
```

```text
$ ox start target/debug/tasks
'tasks' runs. ox stop ends it
window 320x240 dark
e6dj heading "2 left" #left
exhf list "Tasks" #tasks
  e81p checkbox "Buy bread" #task [unchecked]
  eytv checkbox "Water plants" #task [unchecked]
ejd6 button "Add" #add
eqsc button "Clear done" #clear [disabled]

$ ox click 'Buy bread'
~ e6dj heading "1 left" #left (was "2 left")
~ e81p checkbox "Buy bread" #task [checked] (was [unchecked])
~ eqsc button "Clear done" #clear (was [disabled])
focus e81p checkbox "Buy bread" #task

$ ox click '#clear'
- e81p checkbox "Buy bread" #task [checked]
~ eqsc button "Clear done" #clear [disabled] (was [])
focus eqsc button "Clear done" #clear

$ ox click '#clear'
eqsc button "Clear done" #clear is disabled

$ ox lint --matrix
nothing found
in 12 windows: 3 widths (420, 700, 1120), 2 scales, dark and light
and every 20 between them, at scale 1 and dark

$ ox stop
bye
```

A line is: ref, role, "name", #key, = value, [states]. An action is answered with what it changed: `+` new, `-` gone,
`~` changed, `*` another order. A refused command says why, writes to stderr and exits with 1.

## Which node

- `'#save'` by key, `e81p` by ref, `'Save all'` by name, `'button "Save"'` by role and name, `'button /sav/i'` by pattern.
- `'#dialog button'` is a button inside of `#dialog`. `'#row nth=2'` is the second of several.
- Quote selectors, `#` starts a comment in most shells. Refs stay the same for as long as the node's identity does.

## What to use when

| To | Use |
|---|---|
| look | `snap`, `snap '#list' --depth 1`, `find bread`. Text is cheaper than a picture |
| see it | `shot out.png --of '#card' --zoom 2`, then open the file |
| judge a motion | `strip out.png --every 30 --count 10 click '#menu'`: pictures of it in one file |
| know why it's that big or there | `why '#card'` for the layout, `get '#card'` for place, states and style |
| check your work | `lint`, and `lint --matrix` before you're done. It goes down to the `min_size` the app gives its window. Every finding comes with a fix. Texts over pictures can't be judged and are listed as `not checked`, all of them with `lint --rule contrast` |
| compare | `ox diff before.png after.png out.png` |
| do it again after a change | `record steps.jsonl`, later `replay steps.jsonl` on a fresh start |

Actions: `click`, `hover`, `type '#name' 'Ann' --replace --enter`, `key ctrl+s`, `scroll`, `drag`, `pinch`, `focus`,
`resize 400 300`, `theme light`, `scale 1.5`. They go through real events at the node's place: it's scrolled into view
first, and refused when it's disabled or something covers it. `ox help` has every option.

## Time

The app's clock only runs during commands. After an action it runs until nothing moves.

- `step 100` lets exactly 100 ms pass, to stop in the middle of an animation. `idle` goes on until it's calm.
- A toast or a delay is shown as `a timer waits, due in 3000 ms`. `timer` jumps there.
- `wait '#result' --max 10000` waits in real time, for files, network and other work outside of the window.

File dialogs and menus of the system don't open. `snap` lists them as `asks 'export': save a file ..`, and
`answer export /tmp/out.json`, `answer 2` or `answer cancel` answers them.

## Good to know

- After building again: `ox stop`, `ox start`. On Windows the program can't be replaced while it runs.
- Several apps: `ox -s name start ..`, `ox -s name snap`, `ox list`. `ox log` has what the app printed.
- In tests the same commands work without a process: `drive.tell(&mut ui, "click '#save'", |ui| view(&mut app, ui))`.
- `ox new my-app` makes an app to start from.
