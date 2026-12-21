//! Touches the real audio setup of the Mac it runs on, so it is ignored by
//! default. Run it with the GoXLR connected and the split devices created:
//!
//!     cargo test --test this_mac -- --ignored

use goxlr_split_lib::coreaudio::{self, Direction};
use goxlr_split_lib::split;

#[test]
#[ignore = "changes this Mac's default audio devices for a moment, then puts them back"]
fn applies_the_defaults_and_puts_them_back() {
    let before_output = coreaudio::default_device(Direction::Output);
    let before_input = coreaudio::default_device(Direction::Input);

    let status = split::apply_defaults().expect("the split devices should exist");
    assert!(status.defaults_are_ours, "{status:?}");
    assert_eq!(status.default_output.as_deref(), Some("System (GoXLR)"));
    assert_eq!(status.default_input.as_deref(), Some("Chat Mic (GoXLR)"));

    if let Some(id) = before_output {
        coreaudio::set_default_device(Direction::Output, id).expect("restore output");
    }
    if let Some(id) = before_input {
        coreaudio::set_default_device(Direction::Input, id).expect("restore input");
    }
    assert_eq!(coreaudio::default_device(Direction::Output), before_output);
    assert_eq!(coreaudio::default_device(Direction::Input), before_input);
}

/// Runs the real show on the real desk and checks that everything came back.
///
///     cargo test --test this_mac the_show -- --ignored --nocapture
#[test]
#[ignore = "moves the GoXLR's faders and lights, muted, for about eleven seconds"]
fn the_show_puts_the_desk_back() {
    use goxlr_split_lib::{show, utility};

    let before = utility::desk().expect("the GoXLR Utility should be running");
    show::run().expect("the show should run to the end");
    let after = utility::desk().expect("the GoXLR Utility should still answer");

    for (was, is) in before.faders.iter().zip(&after.faders) {
        println!(
            "fader {} {:<6} volume {:>3} -> {:>3}   mute {} -> {}   colours {}/{} -> {}/{}",
            was.letter,
            was.channel,
            was.volume,
            is.volume,
            was.mute_state,
            is.mute_state,
            was.colour_top,
            was.colour_bottom,
            is.colour_top,
            is.colour_bottom
        );
        assert_eq!(is.mute_state, was.mute_state, "fader {} mute", was.letter);
        assert_eq!(
            is.colour_top, was.colour_top,
            "fader {} top colour",
            was.letter
        );
        assert_eq!(
            is.colour_bottom, was.colour_bottom,
            "fader {} bottom colour",
            was.letter
        );
        if was.mute_state == utility::UNMUTED {
            let off = (i32::from(is.volume) - i32::from(was.volume)).abs();
            assert!(
                off <= 6,
                "fader {} came back {off} away from where it was",
                was.letter
            );
        }
    }
}

/// Drives the real engine the way the app does and counts what comes back.
///
///     cargo test --test this_mac the_router -- --ignored --nocapture
#[test]
#[ignore = "starts the real audio engine for two seconds, routing a silent app"]
fn the_router_passes_level_reports_on() {
    use goxlr_split_lib::router::{Router, Rule};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let engine = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries/goxlr-route-aarch64-apple-darwin");
    let router = Router::at(engine);
    let (states, levels) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (s, l) = (Arc::clone(&states), Arc::clone(&levels));

    // The order the app uses: the window opens (meters on) before the first sync starts the engine.
    router.set_meters(true);
    let rules = [Rule {
        bundle_id: "notion.id".into(),
        left: 3,
        right: 4,
    }];
    router
        .sync(&rules, false, move |report| {
            match report {
                Some(_) => l.fetch_add(1, Ordering::SeqCst),
                None => s.fetch_add(1, Ordering::SeqCst),
            };
        })
        .expect("the engine should start");
    std::thread::sleep(std::time::Duration::from_secs(2));
    router.stop();

    println!(
        "state reports: {}, level reports: {}",
        states.load(Ordering::SeqCst),
        levels.load(Ordering::SeqCst)
    );
    assert!(
        states.load(Ordering::SeqCst) > 0,
        "no state report came back"
    );
    assert!(
        levels.load(Ordering::SeqCst) > 10,
        "level reports are not getting through"
    );
}
