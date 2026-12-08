//! A list of cards under four frosted controls (a search pill, two round buttons and a tab bar),
//! like a phone app's home screen, for measuring what `El::backdrop_blur`, an idle caret and
//! start-up cost on Android. It logs to logcat (`adb logcat -s Rune`): start-up marks
//! (`glass: mark ...`), the process's CPU time every five seconds, and its polls every two.
//!
//! Built with `GLASS_SIGMA` (blur in points, 0 for none), `GLASS_SCROLL=1` (scroll the list up and
//! down at 600 pt/s), `GLASS_FOCUS=1` (an add sheet instead: three frosted buttons, then a text
//! field to tap so its caret blinks) and `GLASS_PREWARM=1` (call `rune::embed::prewarm()` first).
//!
//! ```sh
//! GLASS_SCROLL=1 bash scripts/android-run.sh --release --abi arm64-v8a examples/android-glass
//! ```

#![forbid(unsafe_code)]

use std::time::Duration;

use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, El, TextEdit, Tx, col, el, oklch, oklcha, row, text, text_input};

const SIGMA: &str = match option_env!("GLASS_SIGMA") { Some(s) => s, None => "10" };
const SCROLL: bool = option_env!("GLASS_SCROLL").is_some();
const FOCUS: bool = option_env!("GLASS_FOCUS").is_some();

struct State {
    note: TextEdit,
    frames: u32,
    since: f64,
    cpu: f64,
}

impl Default for State {
    fn default() -> Self {
        mark("init");
        Self { note: TextEdit::new(""), frames: 0, since: -1.0, cpu: cpu_ms() }
    }
}

/// User plus system CPU time of the process in milliseconds.
fn cpu_ms() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields: Vec<&str> = stat.rsplit_once(')').map_or(vec![], |(_, rest)| rest.split_whitespace().collect());
    let ticks = |i: usize| fields.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (ticks(11) + ticks(12)) * 10.0
}

fn mark(what: &str) {
    println!("glass: mark {what}");
}

fn sigma() -> f32 { SIGMA.parse().unwrap_or(10.0) }

fn glass(e: El, radius: f32) -> El {
    let e = e.radius(radius);
    let e = if sigma() > 0.0 { e.backdrop_blur(sigma()) } else { e };
    e.fill(oklcha(0.22, 0.004, 260.0, 0.42)).border(0.75, oklcha(1.0, 0.0, 0.0, 0.2))
}

fn card(i: usize) -> El {
    let t = tok::theme(true);
    let hue = (i as f32 * 47.0) % 360.0;
    let amount = 1_250 + i * 731;
    col().w_full().padding(16.0).gap(8.0).radius(18.0).fill(t.card)
        .child(row().w_full().gap(12.0).center_y()
            .child(el().size(36.0, 36.0).radius(10.0).fill(oklch(0.62, 0.16, hue)))
            .child(col().grow(1.0).gap(2.0)
                .child(text(format!("Payee number {}", i + 1)).font(type_::TITLE).color(t.text))
                .child(text(format!("Groceries, card ending {:04}", 1000 + i * 37)).font(type_::BODY).color(t.text_secondary)))
            .child(text(format!("৳{amount}")).font(type_::TITLE).color(t.text)))
        .child(text("Free to spend today after bills, savings and what is set aside for the month.").font(type_::BODY).color(t.text_secondary))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    if s.frames == 0 && s.since < 0.0 { mark("first view"); }
    let t = tok::theme(true);
    let [top, _, bottom, _] = cx.safe_area();
    let field = text_input(&s.note, type_::BODY)
        .key("note").label("Note").placeholder("Type a note", t.text_secondary).color(t.text)
        .w_full().h(44.0).padding(12.0).radius(10.0).fill(t.card)
        .on_edit(|s: &mut State| &mut s.note);
    if FOCUS {
        // An add sheet: three frosted buttons over its top edge, then the field below them.
        let round = |key: &'static str| glass(el().key(key).size(44.0, 44.0), 22.0);
        let head = row().w_full().justify_between().child(round("close")).child(row().gap(10.0).child(round("photo")).child(round("mode")));
        return col().w_full().h_full().fill(t.bg).pt(top + 8.0).px(16.0).gap(12.0).child(head).child(field)
            .children((0..6).map(card));
    }
    let list = col().key("list").w_full().h_full().scroll(Default::default())
        .child(col().w_full().px(16.0).pt(top + 72.0).pb(bottom + 96.0).gap(12.0)
            .child(field)
            .children((0..40).map(card)));
    let search = glass(row().key("search").pin(Some(16.0), Some(top + 12.0), Some(124.0), None).h(44.0).px(16.0).center_y(), 22.0)
        .child(text("Search").font(type_::BODY).color(t.text_secondary));
    let button = |key: &'static str, right: f32| glass(el().key(key).pin(None, Some(top + 12.0), Some(right), None).size(44.0, 44.0), 22.0);
    let tabs = glass(row().key("tabs").pin(Some(24.0), None, Some(24.0), Some(bottom + 12.0)).h(62.0).px(12.0).center_y(), 31.0)
        .children(["Today", "Needs you", "Transactions", "More"].map(|l| col().grow(1.0).center().child(text(l).font(type_::BODY).color(t.text))));
    el().w_full().h_full().fill(t.bg).child(list).child(search).child(button("add", 70.0)).child(button("more", 16.0)).child(tabs)
}

fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.since < 0.0 {
        s.since = now;
    }
    s.frames += 1;
    if now - s.since >= 2.0 {
        let cpu = cpu_ms();
        let secs = now - s.since;
        println!("glass: sigma {} scroll {SCROLL} focus {FOCUS}: {:.1} polls/s, {:.0} ms CPU per s", sigma(), f64::from(s.frames) / secs, (cpu - s.cpu) / secs);
        (s.frames, s.since, s.cpu) = (0, now, cpu);
    }
    if SCROLL {
        // A triangle wave over 2,400 points at 600 pt/s.
        let p = (now * 600.0) % 4800.0;
        tx.scroll_to_y("list", if p < 2400.0 { p as f32 } else { (4800.0 - p) as f32 });
        tx.wake_after(Duration::ZERO);
    }
    false
}

pub fn start() {
    mark("start");
    if option_env!("GLASS_PREWARM").is_some() {
        rune::embed::prewarm();
    }
    App::new(AppSpec::<State> {
        setup: Some(|_, _| {
            mark("setup");
            // CPU use while idle, without waking the app to measure it.
            std::thread::spawn(|| {
                let mut last = cpu_ms();
                loop {
                    std::thread::sleep(Duration::from_secs(5));
                    let now = cpu_ms();
                    println!("glass: {:.0} ms CPU per s", (now - last) / 5.0);
                    last = now;
                }
            });
        }),
        poll: Some(poll),
        ..AppSpec::new("Glass", (412.0, 915.0), State::default, view)
    })
    .on_ready(|_| mark("on_ready"))
    .run();
}

rune::android_main!(start);
