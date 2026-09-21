//! Where an app probably belongs. Nothing is learned or sent anywhere: three plain signals,
//! strongest first, so it works for apps nobody listed. Offered once, never applied unasked.
//!
//! 1. What it is doing. Sound out while a microphone is open is a call, whatever
//!    the app calls itself. This is the only way to catch a call in a browser.
//! 2. What we know about it. A short list of apps whose category misleads:
//!    Teams says "productivity", Zoom says "video".
//! 3. What it says it is. Every Mac app may declare a category.

use serde::Serialize;

const CHAT: &str = "Chat";
const MUSIC: &str = "Music";
const GAME: &str = "Game";

const CATEGORY_PREFIX: &str = "public.app-category.";

/// Apps that play on the GoXLR by themselves. Moving them would move sound that is already
/// in the right place: the GoXLR Utility plays samples on the Sample channel.
const NEVER: [&str; 1] = ["com.github.goxlr-on-linux.goxlr-utility"];

/// Apps whose own category would send them to the wrong place, or that declare none.
const KNOWN: [(&str, &str); 6] = [
    ("com.microsoft.teams2", CHAT),
    ("us.zoom.xos", CHAT),
    ("com.tinyspeck.slackmacgap", CHAT),
    ("com.valvesoftware.steam", GAME),
    ("com.tidal.desktop", MUSIC),
    ("com.hnc.Discord", CHAT),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    UsingMic,
    KnownApp,
    MusicApp,
    ChatApp,
    Game,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suggestion {
    pub channel: &'static str,
    pub reason: Reason,
}

pub fn suggest(bundle_id: &str, category: Option<&str>, using_mic: bool) -> Option<Suggestion> {
    if NEVER.contains(&bundle_id) {
        return None;
    }
    if using_mic {
        return Some(Suggestion {
            channel: CHAT,
            reason: Reason::UsingMic,
        });
    }
    if let Some((_, channel)) = KNOWN.iter().find(|(id, _)| *id == bundle_id) {
        return Some(Suggestion {
            channel,
            reason: Reason::KnownApp,
        });
    }
    match category?.strip_prefix(CATEGORY_PREFIX)? {
        "music" => Some(Suggestion {
            channel: MUSIC,
            reason: Reason::MusicApp,
        }),
        "social-networking" => Some(Suggestion {
            channel: CHAT,
            reason: Reason::ChatApp,
        }),
        // "games", and the genres under it: "action-games", "puzzle-games" and so on.
        kind if kind == "games" || kind.ends_with("-games") => Some(Suggestion {
            channel: GAME,
            reason: Reason::Game,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(bundle_id: &str, category: Option<&str>, using_mic: bool) -> Option<&'static str> {
        suggest(bundle_id, category, using_mic).map(|s| s.channel)
    }

    #[test]
    fn an_app_nobody_listed_is_placed_by_its_category() {
        assert_eq!(
            channel(
                "com.example.player",
                Some("public.app-category.music"),
                false
            ),
            Some("Music")
        );
        assert_eq!(
            channel(
                "com.example.talk",
                Some("public.app-category.social-networking"),
                false
            ),
            Some("Chat")
        );
        assert_eq!(
            channel("com.example.game", Some("public.app-category.games"), false),
            Some("Game")
        );
        assert_eq!(
            channel(
                "com.example.rpg",
                Some("public.app-category.role-playing-games"),
                false
            ),
            Some("Game")
        );
    }

    #[test]
    fn a_category_that_says_nothing_about_sound_gets_no_suggestion() {
        assert_eq!(
            channel("notion.id", Some("public.app-category.productivity"), false),
            None
        );
        assert_eq!(channel("com.google.Chrome", None, false), None);
    }

    #[test]
    fn a_browser_in_a_call_belongs_on_chat() {
        let found = suggest("com.google.Chrome", None, true).unwrap();
        assert_eq!(found.channel, "Chat");
        assert_eq!(found.reason, Reason::UsingMic);
    }

    #[test]
    fn the_mic_outranks_the_category() {
        // Spotify does not open the mic, but if a music app ever did, the call wins.
        let found = suggest(
            "com.example.player",
            Some("public.app-category.music"),
            true,
        )
        .unwrap();
        assert_eq!(found.channel, "Chat");
    }

    #[test]
    fn the_goxlr_utility_is_never_suggested_even_with_the_mic_open() {
        // It has the mic open to record samples, and it plays them on the Sample channel itself.
        assert_eq!(
            channel("com.github.goxlr-on-linux.goxlr-utility", None, true),
            None
        );
    }

    #[test]
    fn known_apps_are_placed_where_their_category_would_not() {
        assert_eq!(
            channel(
                "com.microsoft.teams2",
                Some("public.app-category.productivity"),
                false
            ),
            Some("Chat")
        );
        assert_eq!(
            channel("us.zoom.xos", Some("public.app-category.video"), false),
            Some("Chat")
        );
    }
}
