/// What the image boards call "safe" is not what a wallpaper on a work laptop has to be.
///
/// Every booru source already asks for the safest rating its site defines, and on Konachan that
/// is enough. On yande.re and Danbooru the safest tier still carries plenty of suggestive art,
/// and the tags say so plainly, so the tags are read as well. This is deliberately a short list
/// of unambiguous words: it is matched as a substring of the whole tag string, so `nipples`
/// catches `covered_nipples` too, and anything genuinely borderline is left to the rating.
const SUGGESTIVE: &[&str] = &[
    "nude",
    "naked",
    "nipple",
    "areola",
    "topless",
    "bottomless",
    "no_bra",
    "panties",
    "pantsu",
    "underwear",
    "lingerie",
    "see_through",
    "upskirt",
    "undressing",
    "wardrobe_malfunction",
    "ass_focus",
    "breast_focus",
    "cameltoe",
    "pussy",
    "penis",
    "sex",
    "ecchi",
];

/// True when the tags of a post put it outside what this app is willing to put on a desktop.
pub fn suggestive(tags: &str) -> bool {
    let tags = tags.to_lowercase();
    SUGGESTIVE.iter().any(|word| tags.contains(word))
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
        assert!(suggestive("1girl beach bikini nipples"));
        assert!(suggestive("SEE_THROUGH dress"));
        // Substring matching is the point: the list stays short and still catches the variants.
        assert!(suggestive("covered_nipples shirt"));
    }

    /// A word that merely contains a blocked word is the price of substring matching; these are
    /// the ones worth knowing about, and none of them are common wallpaper tags.
    #[test]
    fn known_false_positives_are_tolerated() {
        assert!(suggestive("sexy_dress")); // "sex"
        assert!(suggestive("unsexy")); // not a real tag, but the rule is honest about itself
    }
}
