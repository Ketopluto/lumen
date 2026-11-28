/// What the image boards call "safe" is not what a wallpaper on a work laptop has to be.
///
/// Every booru source already asks for the safest rating its site defines. On Konachan and
/// Safebooru that is nearly all of the work; it still lets through swimsuit and lingerie art,
/// which is not something to be surprised by on a shared screen. The tags say plainly what a
/// picture contains, so the tags are read too.
///
/// Matching is by tag, not by substring of the whole string: `ass` must not reject `grass`.
/// A word matches a tag when the tag is that word, or is built from it — `ass_focus`,
/// `huge_ass`, `hand_on_ass` all match `ass`.
const BLOCKED: &[&str] = &[
    "nude",
    "naked",
    "nipple",
    "nipples",
    "areola",
    "areolae",
    "topless",
    "bottomless",
    "bra",
    "no_bra",
    "panties",
    "pantsu",
    "underwear",
    "lingerie",
    "garter",
    "thong",
    "swimsuit",
    "bikini",
    "cleavage",
    "see_through",
    "upskirt",
    "undressing",
    "wardrobe_malfunction",
    "ass",
    "butt",
    "breast",
    "breasts",
    "cameltoe",
    "groin",
    "pussy",
    "penis",
    "sex",
    "erotic",
    "hentai",
    "ecchi",
    "lewd",
    "suggestive",
    "bathing",
    "nsfw",
];

/// True when one tag is, or is built from, a blocked word.
fn blocked_tag(tag: &str) -> bool {
    BLOCKED.iter().any(|word| {
        tag == *word
            || tag.starts_with(&format!("{}_", word))
            || tag.ends_with(&format!("_{}", word))
            || tag.contains(&format!("_{}_", word))
    })
}

/// True when the tags of a post put it outside what this app is willing to put on a desktop.
pub fn suggestive(tags: &str) -> bool {
    tags.to_lowercase().split_whitespace().any(blocked_tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_wallpaper_tags_pass() {
        assert!(!suggestive("scenery sky clouds city night original"));
        assert!(!suggestive(""));
    }

    #[test]
    fn the_obvious_ones_do_not() {
        assert!(suggestive("1girl beach bikini"));
        assert!(suggestive("SEE_THROUGH dress"));
        assert!(suggestive("scenery nude"));
    }

    /// The whole reason this matches tags rather than the raw string: these are everyday
    /// wallpaper words that contain blocked words.
    #[test]
    fn words_that_merely_contain_a_blocked_word_are_fine() {
        assert!(!suggestive("grass field sky"));
        assert!(!suggestive("glass building city"));
        assert!(!suggestive("classroom desk"));
        assert!(!suggestive("massive_tree forest"));
        assert!(!suggestive("sexy")); // not a tag these boards use; and not a reason to reject
        assert!(!suggestive("brass_instrument"));
    }

    /// Compound tags are the normal shape of a booru tag, and the ones worth catching.
    #[test]
    fn compounds_built_from_a_blocked_word_are_caught() {
        assert!(suggestive("ass_focus"));
        assert!(suggestive("huge_ass"));
        assert!(suggestive("hand_on_ass"));
        assert!(suggestive("large_breasts"));
        assert!(suggestive("covered_nipples"));
        assert!(suggestive("school_swimsuit"));
    }
}
