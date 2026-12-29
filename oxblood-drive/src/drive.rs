//! Uses an app the way a person would, on command. This is what a host needs:
//!
//! ```ignore
//! // In win.frame(), after `ui.finish()` said `Outcome::Painted`:
//! loop {
//!     match drive.turn(&mut ui) {
//!         Turn::Listen => match read_line() {
//!             Some(line) => drive.hear(&line),
//!             None => return false,
//!         },
//!         Turn::Frame { events, secs, real } => {
//!             if real {
//!                 sleep(secs);
//!             }
//!             now += secs;
//!             ui.begin(events, now);
//!             return true; // the app declares, then `ui.finish()` and here again
//!         }
//!         Turn::Look => {
//!             let (w, h, rgba) = draw_offscreen(&ui.scene);
//!             drive.see(w, h, rgba);
//!         }
//!         Turn::Say(line) => write_line(&line),
//!         Turn::Quit => return false,
//!     }
//! }
//! ```
//!
//! - While `ui.finish()` says `Outcome::Again` the host does what it always does, [`Drive::turn`] isn't asked.
//! - Time is the host's `now`, and only moves by `secs`, 50 ms at most. A driven app never wakes up by itself for
//!   [`Ui::wake_at`].
//! - The host leaves [`Ui::requests`] alone: copying, pasting, links, file dialogs and menus are told and answered here.
//! - A host that can't draw calls [`Drive::blind`] instead of [`Drive::see`].
//! - [`Drive::took`] is optional and only feeds `perf`.

use std::{borrow::Cow, collections::VecDeque};

use oxblood_core::{Event, Mods, MouseButton, NEVER, NIL, Outcome, Phase, Request, Ui, Vec2, is_scrolling, vec2};

use crate::*;

/// What the host does next, before it asks again.
#[derive(Clone, Debug)]
pub enum Turn {
    /// Wait for a line, as long as it takes, and give it to [`Drive::hear`]
    Listen,
    /// Begin a frame with these events after this much time. With `real` really wait that long, because something
    /// outside of the window is awaited.
    Frame {
        events: Vec<Event>,
        secs: f64,
        real: bool,
    },
    /// Draw the scene as it is and give the pixels to [`Drive::see`]
    Look,
    /// Write this line to who asked
    Say(String),
    Quit,
}

pub const TICK: f32 = 1.0 / 60.0;
/// More than this at once isn't seen by [`Ui::begin`]
const LONGEST: f32 = 0.05;

/// What a step came to.
enum Did {
    Next,
    Stay(Turn),
    Then(Turn),
}

/// A finding and in which windows of a matrix it was there.
#[derive(Debug)]
struct Seen {
    finding: Finding,
    at: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Setting {
    w: f32,
    scale: f32,
    /// What the system said
    dark: bool,
    /// What the app made of it
    looks_dark: bool,
    /// One of those between the widths of a matrix
    between: bool,
}

/// How long frames took, in milliseconds.
#[derive(Debug, Default)]
struct Took {
    view: f64,
    finish: f64,
    draw: f64,
    most: f64,
    frames: u64,
}

#[derive(Debug, Default)]
pub struct Drive {
    refs: Refs,
    /// What who asks knows of the window
    last: Page,
    /// Counts the changes that were told
    pub rev: u64,
    started: bool,
    quitting: bool,
    /// The first page, to see whether a recording fits
    start: String,

    // The command at work
    ask_id: u64,
    command: Command,
    input: String,
    todo: Vec<Step>,
    at: usize,
    /// Seconds and turns in the current step
    spent: f32,
    count: usize,
    quiet: usize,
    /// Where the clock is going, for `timer`
    until: f64,
    nodes: [u64; 2],
    points: [Vec2; 2],
    /// Lines to tell before what changed
    notes: Vec<String>,
    pictures: Vec<Picture>,
    times: Vec<usize>,
    blind_why: Option<String>,

    // What the app asked of the system
    seen_frame: u64,
    clipboard: String,
    paste_due: bool,
    open: Vec<Open>,

    // Lint
    lists: Lists,
    unkeyed: Vec<(u64, usize)>,
    restless: Option<String>,
    seen: Vec<Seen>,
    settings: Vec<Setting>,

    out: VecDeque<String>,
    /// The last answer as plain text, and whether it was a good one
    pub text: String,
    pub ok: bool,

    // Actions and their answers since the app started
    log: Vec<(String, String)>,
    replay: Vec<(String, String)>,
    replay_at: usize,
    replaying: bool,

    frames: u64,
    took: Took,
}

impl Drive {
    pub fn new() -> Drive {
        Drive { ok: true, ..Drive::default() }
    }

    /// A line from who asks: `{"id":1,"do":["click","#save"]}`, or just `click '#save'`.
    pub fn hear(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        match Asked::parse(line) {
            Ok(asked) => {
                self.ask_id = asked.id;
                self.input = asked.input;
                self.ask(&asked.words);
            }
            Err(refused) => {
                self.ask_id = 0;
                self.finish(false, refused.why, &[]);
            }
        }
    }

    /// Starts a command, given as words.
    pub fn ask(&mut self, words: &[String]) {
        self.pictures.clear();
        self.times.clear();
        self.seen.clear();
        self.notes.clear();
        self.restless = None;
        match Command::parse(words) {
            Ok(command) => {
                self.command = command;
                self.begin_command();
            }
            Err(refused) => {
                self.command = Command::default();
                self.finish(false, refused.why, &[]);
            }
        }
    }

    fn begin_command(&mut self) {
        self.at = 0;
        self.new_step();
        match plan_all(&self.command) {
            Ok(todo) => self.todo = todo,
            Err(refused) => {
                self.todo.clear();
                self.finish(false, refused.why, &[]);
            }
        }
    }

    /// The picture that [`Turn::Look`] asked for: rows from the top, RGBA.
    pub fn see(&mut self, w: usize, h: usize, rgba: Vec<u8>) {
        if rgba.len() != w * h * 4 || rgba.is_empty() {
            self.blind_why = Some(format!("the picture has {} bytes, not {w} x {h} x 4", rgba.len()));
            return;
        }
        self.pictures.push(Picture { w, h, rgba });
    }

    pub fn blind(&mut self, why: &str) {
        self.blind_why = Some(why.to_owned());
    }

    /// How many milliseconds the last frame took to declare, to finish and to draw.
    pub fn took(&mut self, view: f64, finish: f64, draw: f64) {
        self.took.frames += 1;
        self.took.view += view;
        self.took.finish += finish;
        self.took.draw += draw;
        self.took.most = self.took.most.max(view + finish + draw);
    }

    /// What the host has to do now. Ask with the tree as [`Ui::finish`] left it.
    pub fn turn(&mut self, ui: &mut Ui) -> Turn {
        self.watch(ui);
        if !self.started {
            if self.settle(ui, PATIENCE) {
                return self.frame(vec![], TICK, false);
            }
            self.started = true;
            self.new_step();
            self.last = self.page(ui, false);
            self.last.learn(&mut self.refs);
            self.lists = lists_of(ui);
            self.start = self.last.text(&mut self.refs, Show::default());
        }
        loop {
            if let Some(line) = self.out.pop_front() {
                return Turn::Say(line);
            }
            let Some(step) = self.todo.get(self.at).cloned() else {
                return if self.quitting { Turn::Quit } else { Turn::Listen };
            };
            match self.run(ui, step) {
                Ok(Did::Next) => self.next_step(),
                Ok(Did::Stay(turn)) => return turn,
                Ok(Did::Then(turn)) => {
                    self.next_step();
                    return turn;
                }
                Err(refused) => {
                    self.todo.clear();
                    self.at = 0;
                    self.finish(false, refused.why, &[]);
                }
            }
        }
    }

    fn new_step(&mut self) {
        self.spent = 0.0;
        self.count = 0;
        self.quiet = 0;
    }

    fn next_step(&mut self) {
        // Answering may have started the next command of a replay
        self.at += 1;
        self.new_step();
    }

    fn frame(&mut self, mut events: Vec<Event>, secs: f32, real: bool) -> Turn {
        if self.paste_due {
            self.paste_due = false;
            events.push(Event::Paste(self.clipboard.clone()));
        }
        Turn::Frame { events, secs: secs.into(), real }
    }

    /// Once for every frame: what the app asked of the system.
    fn watch(&mut self, ui: &Ui) {
        if self.seen_frame == ui.frame {
            return;
        }
        self.seen_frame = ui.frame;
        self.frames += 1;
        for request in &ui.requests {
            match request {
                Request::Copy(text) => {
                    self.clipboard.clone_from(text);
                    self.notes.push(format!("copied {}", quote(text, LONG_TEXT)));
                }
                Request::Paste => self.paste_due = true,
                Request::OpenUrl(url) => self.notes.push(format!("wants to open {url}")),
                Request::Title(title) => self.notes.push(format!("window title {}", quote(title, LONG_TEXT))),
                Request::Cursor(_) | Request::Ime(_) => {}
                Request::Ask { key, question } => {
                    self.open.retain(|o| o.key != *key);
                    self.open.push(Open { key: key.clone(), question: question.clone() });
                }
            }
        }
    }

    /// The page with what only the driver knows.
    fn page(&self, ui: &Ui, all: bool) -> Page {
        let mut page = page_of(ui, all);
        page.asks.extend(self.open.iter().map(|o| (o.key.clone(), format!("{}. {}, or cancel", o.text(), o.how()))));
        page
    }

    /// Puts steps right after the current one.
    fn insert_steps(&mut self, steps: Vec<Step>) {
        let next = self.at + 1;
        self.todo.splice(next..next, steps);
    }

    /// Whether another frame is needed until it's calm.
    fn settle(&mut self, ui: &Ui, limit: f32) -> bool {
        if self.count > 0 {
            self.quiet = if is_calm(ui) && !self.paste_due { self.quiet + 1 } else { 0 };
            // A new focus or pointer only starts to move things in the frame after
            if self.quiet > 0 && (!ui.awake || self.quiet >= 3) {
                return false;
            }
            if self.spent >= limit {
                let restless = still_moving(ui, &mut self.refs);
                self.notes.push(format!("still moving after {} ms: {restless}", num(limit * 1000.0)));
                self.restless = Some(restless);
                return false;
            }
        }
        self.count += 1;
        self.spent += TICK;
        true
    }

    /// The node in `slot`, or that it's gone.
    fn node_in(&self, ui: &Ui, slot: usize) -> Result<u32, Refused> {
        let id = self.nodes[slot];
        match node_of(ui, id) {
            Some(n) => Ok(n),
            None => refuse!("it went away while this was done. It was {}", self.refs.who(id)),
        }
    }

    fn who(&self, slot: usize) -> String {
        self.refs.who(self.nodes[slot])
    }

    fn run(&mut self, ui: &mut Ui, step: Step) -> Result<Did, Refused> {
        let mods = Mods::DEFAULT;
        let events = match step {
            Step::Feed(event) => vec![event],
            Step::Find { slot, sel } => {
                let sems = ui.semantics();
                let s = &sems[pick(ui, &sems, &mut self.refs, &sel)?];
                self.nodes[slot] = s.id;
                self.refs.remember(s.id, title_of(ui, s));
                return Ok(Did::Next);
            }
            Step::Enabled(slot) => {
                if let Some(s) = ui.semantics().iter().find(|s| s.id == self.nodes[slot] && s.disabled) {
                    refuse!("{} is disabled", describe_sem(ui, s, &mut self.refs));
                }
                return Ok(Did::Next);
            }
            Step::Reveal(slot) => return self.reveal(ui, slot),
            Step::Point { slot, at } => {
                let k = kept(ui, self.node_in(ui, slot)?);
                let (bounds, visible) = (k.shown, k.visible);
                let p = match at {
                    Some(offset) => vec2(bounds.x + offset.x, bounds.y + offset.y),
                    None if visible.contains(bounds.center()) => bounds.center(),
                    None => visible.center(),
                };
                self.points[slot] = p;
                vec![Event::Move(p)]
            }
            Step::OnTop(slot) => {
                self.check_on_top(ui, slot)?;
                return Ok(Did::Next);
            }
            Step::Down { button, clicks } => vec![Event::Down { at: self.points[0], button, clicks, mods }],
            Step::Up(button) => {
                // The command may be a strip of a drag
                let dragged = self.todo.iter().any(|s| matches!(s, Step::Toward { .. }));
                vec![Event::Up { at: self.points[usize::from(dragged)], button, mods }]
            }
            Step::Toward { by, part } => {
                let from = self.points[0];
                let to = match (by, node_of(ui, self.nodes[1])) {
                    (Some(by), _) => from.add(by),
                    (None, Some(n)) => kept(ui, n).shown.center(),
                    (None, None) => self.points[1],
                };
                self.points[1] = to;
                vec![Event::Move(from.add(to.sub(from).scale(part)))]
            }
            Step::Wheel(v) => {
                let at = self.points[0];
                vec![
                    Event::Wheel { at, dx: v.x, dy: v.y, precise: true, mods, phase: Phase::Notch },
                    Event::Wheel { at, dx: 0.0, dy: 0.0, precise: true, mods, phase: Phase::Ended },
                ]
            }
            Step::Pinch(scale) => {
                let at = self.points[0];
                vec![
                    Event::Pinch { at, scale, phase: Phase::Moving },
                    Event::Pinch { at, scale: 1.0, phase: Phase::Ended },
                ]
            }
            Step::Jump => {
                if self.count == 0 {
                    if ui.wake_at >= NEVER {
                        refuse!("no timer is waiting");
                    }
                    self.until = ui.wake_at;
                }
                self.count += 1;
                // Motion doesn't follow longer steps
                let left = (self.until - ui.now) as f32;
                return Ok(if left > 0.0 {
                    Did::Stay(self.frame(vec![], left.min(LONGEST), false))
                } else {
                    Did::Next
                });
            }
            Step::Reply(words) => {
                let (i, answer) = answer_to(&self.open, &words)?;
                vec![Event::Answer { key: self.open.remove(i).key, answer }]
            }
            Step::ClickInto(slot) => {
                let n = self.node_in(ui, slot)?;
                if !has_focus_in(ui, n) {
                    self.insert_steps(vec![
                        Step::Reveal(slot),
                        Step::Point { slot, at: None },
                        Step::OnTop(slot),
                        Step::Down { button: MouseButton::Left, clicks: 1 },
                        Step::Up(MouseButton::Left),
                    ]);
                }
                return Ok(Did::Next);
            }
            Step::HasFocus => {
                if ui.focus == 0 {
                    refuse!("nothing has the focus. Name the field: type '#name' 'text'");
                }
                if self.command.verb == "type"
                    && self.command.words.len() > 1
                    && !has_focus_in(ui, self.node_in(ui, 0)?)
                {
                    refuse!(
                        "clicking {} didn't give it the focus, so there's nowhere to type. Is it a text field?",
                        self.who(0)
                    );
                }
                return Ok(Did::Next);
            }
            Step::GiveFocus(slot) => {
                if !node(ui, self.node_in(ui, slot)?).style.focusable {
                    refuse!("{} can't take the focus, it needs focusable: true", self.who(slot));
                }
                ui.focus = self.nodes[slot];
                ui.focus_shown = true;
                vec![]
            }
            Step::Time(secs) => {
                let left = secs - self.spent;
                if left <= 0.0001 {
                    return Ok(Did::Next);
                }
                let dt = left.min(TICK);
                self.spent += dt;
                return Ok(Did::Stay(self.frame(vec![], dt, false)));
            }
            Step::Settle(limit) => {
                let more = self.settle(ui, limit);
                return Ok(if more { Did::Stay(self.frame(vec![], TICK, false)) } else { Did::Next });
            }
            Step::Until { sel, gone, max } => {
                let selector = Selector::parse(&sel, &self.refs)?;
                let there = !selector.all(ui, &ui.semantics(), &self.refs).is_empty();
                if there != gone {
                    return Ok(Did::Next);
                }
                if self.spent >= max {
                    self.page(ui, false).learn(&mut self.refs);
                    refuse!(
                        "{sel} is {} after {} ms. --max ms waits longer, snap shows what's there",
                        if gone { "still there" } else { "not there" },
                        num(max * 1000.0)
                    );
                }
                self.spent += TICK;
                return Ok(Did::Stay(self.frame(vec![], TICK, true)));
            }
            Step::Look => {
                self.blind_why = None;
                return Ok(Did::Then(Turn::Look));
            }
            Step::Film { every, count } => return self.film(every, count),
            Step::Still => return Ok(self.check_still(ui)),
            Step::Size { w, h, scale } => vec![Event::Resize {
                w: w.unwrap_or(ui.size.x),
                h: h.unwrap_or(ui.size.y),
                scale: scale.unwrap_or(ui.scale),
            }],
            Step::LintHere => {
                self.lint_pass(ui, false);
                return Ok(Did::Next);
            }
            Step::LintBetween => {
                self.lint_pass(ui, true);
                return Ok(Did::Next);
            }
            Step::Matrix => {
                self.insert_steps(matrix_steps(ui));
                return Ok(Did::Next);
            }
            Step::Answer => {
                let text = self.news(ui);
                self.finish(true, text, &[]);
                return Ok(Did::Next);
            }
            Step::Tell => {
                self.tell_about(ui)?;
                return Ok(Did::Next);
            }
            Step::ReplayStart => {
                self.start_replay(ui)?;
                return Ok(Did::Next);
            }
        };
        Ok(Did::Then(self.frame(events, TICK, false)))
    }

    /// `self.count` is the next picture, `self.spent` the time since the last one.
    fn film(&mut self, every: f32, count: usize) -> Result<Did, Refused> {
        if let Some(why) = &self.blind_why {
            refuse!("no picture: {why}");
        }
        if self.pictures.len() >= count {
            return Ok(Did::Next);
        }
        if self.pictures.len() < self.count {
            refuse!("no picture came from the app");
        }
        if self.count == 0 || every - self.spent <= 0.0001 {
            self.times.push(self.count * (every * 1000.0).round() as usize);
            self.count += 1;
            self.spent = 0.0;
            return Ok(Did::Stay(Turn::Look));
        }
        let dt = (every - self.spent).min(TICK);
        self.spent += dt;
        Ok(Did::Stay(self.frame(vec![], dt, false)))
    }

    /// Scrolls everything around the node until its middle can be seen.
    fn reveal(&mut self, ui: &mut Ui, slot: usize) -> Result<Did, Refused> {
        let n = self.node_in(ui, slot)?;
        let bounds = kept(ui, n).shown;
        let visible = kept(ui, n).visible;
        if bounds.is_empty() {
            refuse!(
                "{} is {}x{}, so there's nothing to point at. why explains its size",
                self.who(slot),
                num(bounds.w),
                num(bounds.h)
            );
        }
        if visible.contains(bounds.center()) {
            return Ok(Did::Next);
        }
        let mut changed = false;
        let mut target = bounds;
        let mut at = node(ui, n).parent;
        while at != NIL && self.count < 8 {
            let around = &ui.nodes[at as usize];
            if around.style.scroll_x || around.style.scroll_y {
                let k = &mut ui.kept[around.kept as usize];
                let area = k.shown;
                let was = k.scroll;
                let to = vec2(
                    (was.x + into_view(target.x, target.w, area.x, area.w)).clamp(0.0, k.scroll_max.x.max(0.0)),
                    (was.y + into_view(target.y, target.h, area.y, area.h)).clamp(0.0, k.scroll_max.y.max(0.0)),
                );
                if to != was {
                    k.scroll = to;
                    k.scroll_to = to;
                    target = target.offset(was.sub(to));
                    changed = true;
                }
            }
            at = around.parent;
        }
        if changed {
            self.count += 1;
            return Ok(Did::Stay(self.frame(vec![], TICK, false)));
        }
        if !visible.is_empty() {
            return Ok(Did::Next);
        }
        refuse!(
            "{} can't be seen: it's at {} in the {}x{} window, and scrolling doesn't bring it in. Try resize, or lint --rule unreachable",
            self.who(slot),
            rect_text(bounds),
            num(ui.size.x),
            num(ui.size.y)
        )
    }

    /// Whether the pointer really is over the node now, as the app's own hit testing sees it.
    fn check_on_top(&mut self, ui: &Ui, slot: usize) -> Result<(), Refused> {
        let n = self.node_in(ui, slot)?;
        let who = self.who(slot);
        let p = self.points[slot];
        let place = format!("{},{}", num(p.x), num(p.y));
        let style = &node(ui, n).style;
        let pressable = style.pressable || style.focusable;
        if let Some(hot) = node_of(ui, ui.input.hot) {
            // Text in a button presses the button. But when the node itself should react, what's around it isn't enough.
            if is_inside(ui, hot, n) || (!pressable && is_inside(ui, n, hot)) {
                return Ok(());
            }
            let other = whereabouts(ui, &ui.semantics(), hot, &mut self.refs);
            refuse!("{who} is covered by {other} at {place}. Close or move that first, or use --at x,y");
        }
        if self.command.verb == "hover" {
            return Ok(());
        }
        if !pressable {
            refuse!("{who} doesn't react to the mouse, and nothing around it does. snap shows what can be pressed");
        }
        refuse!("nothing reacts at {place}, where {who} is. Is it ghost: true, or behind something modal?")
    }

    /// Declares once more without any time or input: a view that isn't the same then has effects.
    fn check_still(&mut self, ui: &Ui) -> Did {
        let page = self.page(ui, true);
        if self.count == 0 {
            page.learn(&mut self.refs);
            self.last = page;
            self.count = 1;
            return Did::Stay(self.frame(vec![], 0.0, false));
        }
        if let Some(first) = changes(&self.last, &page, &mut self.refs).lines().next() {
            self.seen.push(Seen {
                finding: Finding {
                    rule: "impure-view",
                    id: 0,
                    who: "the view".into(),
                    what: format!("is different when it's declared twice without input: {first}"),
                    fix: "change state only after ui.button(..), ui.clicked() and the like, or outside of the view"
                        .into(),
                },
                at: vec![],
            });
        }
        self.last = self.page(ui, false);
        Did::Next
    }

    fn lint_pass(&mut self, ui: &Ui, between: bool) {
        let nth = self.settings.len();
        self.settings.push(Setting {
            w: ui.size.x,
            scale: ui.scale,
            dark: ui.dark,
            looks_dark: ui.theme.bg.luminance() < ui.theme.text.luminance(),
            between,
        });
        let mut found = lint(ui, &mut self.refs);
        if let Some(who) = self.restless.take() {
            found.push(Finding {
                rule: "restless",
                id: 0,
                who,
                what: format!("still moves after {} ms without input", num(PATIENCE * 1000.0)),
                fix: "an animation that ends, unless it's meant to run for as long as it's shown".into(),
            });
        }
        self.notes.clear();
        for finding in found {
            // The same in another window, though with other numbers
            match self.seen.iter_mut().find(|s| !s.at.contains(&nth) && s.finding.is_like(&finding)) {
                Some(known) => known.at.push(nth),
                None => self.seen.push(Seen { finding, at: vec![nth] }),
            }
        }
    }

    /// What's different from what was told last, and what the app asked of the system.
    fn news(&mut self, ui: &Ui) -> String {
        let page = self.page(ui, false);
        page.learn(&mut self.refs);
        let lists = lists_of(ui);
        self.unkeyed.extend(self.lists.moved(&lists));
        self.lists = lists;
        let diff = changes(&self.last, &page, &mut self.refs);
        let mut text = self.notes_text();
        if diff.is_empty() {
            text += "no change\n";
        } else {
            self.rev += 1;
            text += &diff;
        }
        self.last = page;
        text
    }

    fn notes_text(&self) -> String {
        self.notes.iter().flat_map(|note| [note, "\n"]).collect()
    }

    /// Sends an answer, or when replaying compares it and goes on.
    fn finish(&mut self, ok: bool, text: String, save: &[u8]) {
        if !self.replaying {
            if ok && is_action(&self.command.verb) {
                self.log.push((join_words(&self.command.to_words()), text.clone()));
            }
            self.say(ok, text, save);
            return;
        }
        let count = self.replay.len();
        let (action, recorded) = &self.replay[self.replay_at];
        if !ok || text != *recorded {
            let why = format!(
                "action {} of {count} came out different: {action}\nrecorded:\n{recorded}now:\n{text}",
                self.replay_at + 1
            );
            self.replaying = false;
            self.say(false, why, &[]);
            return;
        }
        self.replay_at += 1;
        if self.replay_at < count {
            self.notes.clear();
            self.begin_replayed();
        } else {
            self.replaying = false;
            self.say(true, format!("{count} actions, all as recorded\n"), &[]);
        }
    }

    fn say(&mut self, ok: bool, text: String, save: &[u8]) {
        self.out.push_back(answer_line(self.ask_id, ok, self.rev, &text, save));
        self.text = text;
        self.ok = ok;
    }

    fn begin_replayed(&mut self) {
        match Command::parse(&split_words(&self.replay[self.replay_at].0)) {
            Ok(command) => {
                self.command = command;
                self.begin_command();
                // The step that's done now is counted after this
                self.todo.insert(0, Step::Time(0.0));
            }
            Err(refused) => {
                self.replaying = false;
                self.say(false, refused.why, &[]);
            }
        }
    }

    fn start_replay(&mut self, ui: &Ui) -> Result<(), Refused> {
        let (start, log) = parse_recording(&self.input)?;
        if log.is_empty() {
            refuse!("nothing is recorded in that file");
        }
        let page = self.page(ui, false);
        if page.text(&mut self.refs, Show::default()) != start {
            refuse!(
                "the app isn't where the recording began. Start it anew: ox stop, ox start <app>. At its start there was:\n{start}"
            );
        }
        self.last = page;
        self.lists = lists_of(ui);
        self.replay = log;
        self.replay_at = 0;
        self.replaying = true;
        self.begin_replayed();
        Ok(())
    }

    /// Answers everything that only looks.
    fn tell_about(&mut self, ui: &Ui) -> Result<(), Refused> {
        let mut save = Vec::new();
        let text = match self.command.verb.as_str() {
            "snap" => self.snap_text(ui)?,
            "find" => self.find_text(ui)?,
            verb @ ("get" | "why") => {
                let sems = ui.semantics();
                let i = sems.iter().position(|s| s.id == self.nodes[0]).unwrap_or(0);
                let tell = if verb == "get" { get_text } else { why_text };
                tell(ui, &sems, i, &mut self.refs)
            }
            "shot" => {
                let (text, png) = self.shot(ui)?;
                save = png;
                text
            }
            "strip" => {
                let (text, png) = self.strip(ui)?;
                save = png;
                text
            }
            "lint" => self.lint_text(ui),
            "perf" => self.perf_text(ui),
            "record" => {
                save = recording(&self.start, &self.log).into_bytes();
                let count = self.log.len();
                format!("{count} {}\n", if count == 1 { "action" } else { "actions" })
            }
            "help" => help_text(),
            "quit" => {
                self.quitting = true;
                "bye\n".into()
            }
            verb => refuse!("{verb} can't be told"),
        };
        self.finish(true, text, &save);
        Ok(())
    }

    fn snap_text(&mut self, ui: &Ui) -> Result<String, Refused> {
        let c = &self.command;
        let mut all = c.has("all");
        let mut show = Show {
            root: 0,
            depth: c.number("depth", 99.0)?.max(0.0) as u32,
            rects: c.has("rects"),
            full: c.has("full") || all,
        };
        let page = self.page(ui, false);
        if !self.command.words.is_empty() {
            show.root = self.nodes[0];
            // What's folded away shows itself when it's asked for
            all = all || page.find(show.root).is_none();
        }
        let told = if all { Cow::Owned(self.page(ui, true)) } else { Cow::Borrowed(&page) };
        told.learn(&mut self.refs);
        let text = self.notes_text() + &told.text(&mut self.refs, show);
        if !page.same_as(&self.last) {
            self.rev += 1;
        }
        self.last = page;
        Ok(text)
    }

    fn find_text(&mut self, ui: &Ui) -> Result<String, Refused> {
        let asked = self.command.words.join(" ");
        let want = asked.to_ascii_lowercase();
        let page = self.page(ui, false);
        page.learn(&mut self.refs);
        let mut out = String::new();
        let mut count = 0;
        for e in &page.entries {
            if !format!("{} #{} {}", e.name, e.key, e.value).to_ascii_lowercase().contains(&want) {
                continue;
            }
            count += 1;
            if count > 20 {
                continue;
            }
            out += &e.line(&mut self.refs);
            if e.depth > 1
                && let Some(parent) = page.find(e.parent)
            {
                out += &format!(" in {} {}", self.refs.name(parent.id), parent.title());
            }
            out.push('\n');
        }
        if count == 0 {
            refuse!("'{asked}' is in no name, key or value. snap shows what's there");
        }
        if count > 20 {
            out += &format!("… {} more\n", count - 20);
        }
        Ok(out)
    }

    /// The part of the window in pixels that `--of` asks for, or all of it.
    fn cut<'a>(&self, ui: &Ui, p: &'a Picture) -> Result<Cow<'a, Picture>, Refused> {
        if self.command.value("of").is_none() {
            return Ok(Cow::Borrowed(p));
        }
        let n = self.node_in(ui, 0)?;
        let r = kept(ui, n).shown.inset(-self.command.number("pad", 0.0)?);
        let x = (r.x * ui.scale).floor().max(0.0);
        let y = (r.y * ui.scale).floor().max(0.0);
        let w = ((r.right() * ui.scale).ceil() - x).max(0.0);
        let h = ((r.bottom() * ui.scale).ceil() - y).max(0.0);
        let c = p.crop(x as usize, y as usize, w as usize, h as usize);
        if c.w == 0 || c.h == 0 {
            refuse!("{} isn't in the picture", self.who(0));
        }
        Ok(Cow::Owned(c))
    }

    /// What to tell about a picture, and the file.
    fn shot(&self, ui: &Ui) -> Result<(String, Vec<u8>), Refused> {
        let Some(whole) = self.pictures.first() else {
            refuse!("no picture: {}", self.blind_why.as_deref().unwrap_or("none came from the app"));
        };
        let zoom = self.command.number("zoom", 1.0)?.round().clamp(1.0, 16.0) as usize;
        let mut p = self.cut(ui, whole)?;
        if zoom > 1 {
            if p.w.max(p.h) * zoom > 8000 {
                refuse!(
                    "that would be {}x{} pixels. Take a smaller part with --of '#key', or less --zoom",
                    p.w * zoom,
                    p.h * zoom
                );
            }
            p = Cow::Owned(p.enlarge(zoom));
        }
        Ok((format!("{}x{} pixels\n", p.w, p.h), p.to_png()))
    }

    fn strip(&mut self, ui: &Ui) -> Result<(String, Vec<u8>), Refused> {
        let cuts = self.pictures.iter().map(|p| self.cut(ui, p)).collect::<Result<Vec<_>, _>>()?;
        let sheet = contact_sheet(&cuts, &self.times, 1600);
        let mut text = format!("{} pictures on {}x{} pixels, with their milliseconds\n", cuts.len(), sheet.w, sheet.h);
        let news = self.news(ui);
        text += &news;
        // A recording has only what was done, not that somebody watched
        let action = action_of_strip(&self.command);
        if !action.is_empty() {
            self.log.push((join_words(action), news));
        }
        Ok((text, sheet.to_png()))
    }

    fn lint_text(&mut self, ui: &Ui) -> String {
        let settings = std::mem::take(&mut self.settings);
        let mut found: Vec<Finding> = Vec::with_capacity(self.seen.len());
        for Seen { finding, at } in &self.seen {
            let mut f = finding.clone();
            if let Some(only) = where_seen(&settings, at) {
                f.what += &format!(" ({only})");
            }
            found.push(f);
        }
        for &(parent, count) in &self.unkeyed {
            if !found.iter().any(|f| f.rule == "unkeyed-list" && f.id == parent) {
                found.push(unkeyed_finding(ui, &mut self.refs, parent, count));
            }
        }
        let mut text = findings_text(&found, self.command.value("rule"));
        let full: Vec<&Setting> = settings.iter().filter(|s| !s.between).collect();
        let n = full.len();
        if n <= 1 {
            return text;
        }
        let mut widths: Vec<String> = Vec::new();
        for s in &full {
            let w = num(s.w);
            if !widths.contains(&w) {
                widths.push(w);
            }
        }
        let count = widths.len();
        let widths = format!("{count} width{} ({})", if count == 1 { "" } else { "s" }, widths.join(", "));
        let between = match (settings.iter().find(|s| s.between), settings.iter().rfind(|s| s.between)) {
            (Some(first), Some(last)) => format!(
                "and every {} between them, at scale 1 and {}\n",
                num(first.w - settings[0].w),
                if last.looks_dark { "dark" } else { "light" }
            ),
            _ => String::new(),
        };
        let darks = full.iter().filter(|s| s.looks_dark).count();
        if darks > 0 && darks < n {
            text += &format!("in {n} windows: {widths}, 2 scales, dark and light\n{between}");
        } else {
            let (one, other) = if darks == n { ("dark", "light") } else { ("light", "dark") };
            text += &format!("in {n} windows: {widths}, 2 scales, all of them {one}\n{between}");
            text +=
                &format!("not checked: {other}. The app chooses its theme itself, so switch it there and lint again\n");
        }
        text
    }

    fn perf_text(&self, ui: &Ui) -> String {
        let scene = &ui.scene;
        let mut out = format!("nodes {}, kept {}, texts {}\n", ui.nodes.len(), ui.kept.len(), ui.texts.paras.len());
        out += &format!("quads {}, draw steps {}, clips {}\n", scene.quads.len(), scene.steps.len(), scene.clips.len());
        let awake = if ui.awake { "yes, something moves" } else { "no" };
        out += &format!("frames {}, awake now: {awake}\n", self.frames);
        let took = &self.took;
        if took.frames > 0 {
            let n = took.frames as f64;
            out += &format!(
                "ms a frame: view {:.3}, layout to paint {:.3}, draw {:.3}, slowest {:.3}\n",
                took.view / n,
                took.finish / n,
                took.draw / n,
                took.most
            );
        }
        out
    }

    #[cfg(test)]
    pub(crate) fn without_refs(&self, text: String) -> String {
        self.refs.strip(text)
    }

    /// Runs one command to its end with a view, for tests: `d.tell(&mut ui, "click '#save'", |ui| view(&mut app, ui))`.
    /// Gives what it answers, [`Drive::ok`] says whether it worked. There are no pictures.
    pub fn tell(&mut self, ui: &mut Ui, line: &str, mut view: impl FnMut(&mut Ui)) -> String {
        self.tell_with(ui, line, &mut view)
    }

    fn tell_with(&mut self, ui: &mut Ui, line: &str, view: &mut dyn FnMut(&mut Ui)) -> String {
        if ui.frame == 0 {
            one_frame(ui, vec![], 0.0, view);
        }
        self.input.clear();
        self.ask(&split_words(line));
        loop {
            match self.turn(ui) {
                Turn::Listen | Turn::Quit => return self.text.clone(),
                Turn::Frame { events, secs, .. } => one_frame(ui, events, ui.now + secs, view),
                Turn::Look => self.blind("tests have no renderer"),
                Turn::Say(_) => {}
            }
        }
    }
}

fn one_frame(ui: &mut Ui, events: Vec<Event>, now: f64, view: &mut dyn FnMut(&mut Ui)) {
    ui.begin(events, now);
    view(ui);
    let mut passes = 0;
    while ui.finish() == Outcome::Again && passes < 8 {
        passes += 1;
        ui.begin(vec![], now);
        view(ui);
    }
}

/// How wide the window is in the runs of a matrix: as narrow as the app lets it get, as it is, and wide.
fn matrix_widths(ui: &Ui) -> Vec<f32> {
    let least = ui.least_size.x;
    // `resize` can make it narrower than the user could
    let at = ui.size.x.max(least);
    let most = ui.most_size.x;
    let mut narrow = if least > 0.0 { least } else { (at * 0.6).round().max(320.0) };
    let mut wide = (at * 1.6).round();
    if most > 0.0 {
        narrow = narrow.min(most);
        wide = wide.min(most).max(least);
    }
    let mut out = vec![narrow, at, wide];
    out.sort_by(f32::total_cmp);
    out.dedup();
    out
}

/// Every 20 points between these, for layouts that only break shortly before they change. More apart in a huge window.
fn widths_between(all: &[f32]) -> Vec<f32> {
    let mut out = Vec::new();
    let [first, .., end] = all else { return out };
    let step = ((end - first) / 60.0).ceil().max(20.0);
    let mut w = first + step;
    while w < *end {
        if !all.contains(&w) {
            out.push(w);
        }
        w += step;
    }
    out
}

fn matrix_steps(ui: &Ui) -> Vec<Step> {
    let mut steps = Vec::new();
    let widths = matrix_widths(ui);
    for w in &widths {
        for scale in [1.0, 1.5] {
            for dark in [true, false] {
                steps.push(Step::Size { w: Some(*w), h: None, scale: Some(scale) });
                steps.push(Step::Feed(Event::Dark(dark)));
                steps.push(Step::Settle(PATIENCE));
                steps.push(Step::LintHere);
            }
        }
    }
    steps.push(Step::Feed(Event::Dark(ui.dark)));
    for w in widths_between(&widths) {
        steps.push(Step::Size { w: Some(w), h: None, scale: Some(1.0) });
        steps.push(Step::Settle(PATIENCE));
        steps.push(Step::LintBetween);
    }
    steps.push(Step::Size { w: Some(ui.size.x), h: None, scale: Some(ui.scale) });
    steps.push(Step::Settle(PATIENCE));
    steps
}

/// Nothing is on its way and no input waits. Animations without an end don't count, and neither does a caret.
fn is_calm(ui: &Ui) -> bool {
    !ui.unsettled && !is_scrolling(ui) && ui.input.queue.is_empty()
}

fn still_moving(ui: &Ui, refs: &mut Refs) -> String {
    let sems = ui.semantics();
    let mut names: Vec<String> = Vec::new();
    for n in all_nodes(ui).filter(|n| kept(ui, *n).moving) {
        let who = whereabouts(ui, &sems, n, refs);
        if names.len() < 3 && !names.contains(&who) {
            names.push(who);
        }
    }
    if names.is_empty() { "something without a node".into() } else { names.join(", ") }
}

/// Index of the node with this id, as long as it's declared.
fn node_of(ui: &Ui, id: u64) -> Option<u32> {
    let n = ui.kept[*ui.index.get(&id)? as usize].node;
    let declared = ui.nodes.get(n as usize).is_some_and(|node| node.id == id) && !ui.is_gone(n as usize);
    declared.then_some(n)
}

/// The focus is on node `n` or something in it.
fn has_focus_in(ui: &Ui, n: u32) -> bool {
    node_of(ui, ui.focus).is_some_and(|focus| is_inside(ui, focus, n))
}

/// How far to scroll so that `size` from `at` is in the area, with a little room around it.
fn into_view(at: f32, size: f32, area: f32, area_size: f32) -> f32 {
    if at < area || size > area_size {
        at - area - 8.0
    } else if at + size > area + area_size {
        at + size - area - area_size + 8.0
    } else {
        0.0
    }
}

/// In which windows something was found, `None` for all.
fn where_seen(all: &[Setting], at: &[usize]) -> Option<String> {
    if at.len() == all.len() || at.is_empty() {
        return None;
    }
    fn add(list: &mut Vec<f32>, x: f32) {
        if !list.contains(&x) {
            list.push(x);
        }
    }
    let mut every_w = Vec::new();
    let mut widths = Vec::new();
    let mut every_scale = Vec::new();
    let mut scales = Vec::new();
    let mut dark = 0;
    // Those between were only looked at in one scale and theme
    let mut full = 0;
    for (i, s) in all.iter().enumerate() {
        let here = at.contains(&i);
        add(&mut every_w, s.w);
        if here {
            add(&mut widths, s.w);
        }
        if s.between {
            continue;
        }
        add(&mut every_scale, s.scale);
        if here {
            full += 1;
            add(&mut scales, s.scale);
            dark += usize::from(s.dark);
        }
    }
    let mut parts = Vec::new();
    if widths.len() < every_w.len() {
        parts.push(format!("{} wide", widths_text(every_w, &widths)));
    }
    if full > 0 {
        if scales.len() < every_scale.len() {
            let names: Vec<String> = scales.into_iter().map(num).collect();
            parts.push(format!("scale {}", names.join(", ")));
        }
        if dark == full {
            parts.push("dark".into());
        } else if dark == 0 {
            parts.push("light".into());
        }
    }
    Some(if parts.is_empty() { "sometimes".into() } else { format!("only {}", parts.join(", ")) })
}

/// `200, 320 to 480`: three or more that follow each other in `every` are told by the first and the last.
fn widths_text(mut every: Vec<f32>, some: &[f32]) -> String {
    every.sort_by(f32::total_cmp);
    let mut parts = Vec::new();
    for run in every.split(|w| !some.contains(w)) {
        match run {
            [first, _, .., last] => parts.push(format!("{} to {}", num(*first), num(*last))),
            few => parts.extend(few.iter().copied().map(num)),
        }
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests;
