//! Feeds and the source page layout.
//!
//! A *feed* is a paged list of titles that one extension offers. The four
//! listing capabilities (`ongoing`, `trending`, `complete`, `upcoming`) are the
//! *standard* feeds, and an extension may declare more in its manifest. A
//! `layout` says in which order, and with which components, the source page of
//! the extension shows its feeds. Everything here is validated before the
//! extension's script runs.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};

use crate::extension::{
    error::{Error, Result},
    manifest::{Capability, ContentType, Manifest},
};

pub const MAX_FEEDS: usize = 16;
pub const MAX_LAYOUT_SECTIONS: usize = 12;

const MAX_FEED_ID_LEN: usize = 64;
const MAX_LABEL_LEN: usize = 60;

/// The listing capabilities that double as standard feeds, in the order the
/// source page shows them, with their default English names.
pub const STANDARD_FEEDS: [(Capability, &str); 4] = [
    (Capability::Ongoing, "Ongoing"),
    (Capability::Trending, "Trending"),
    (Capability::Complete, "Complete"),
    (Capability::Upcoming, "Upcoming"),
];

/// A feed an extension declares in its manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    /// `[a-z0-9][a-z0-9_-]{0,63}`, unique within the extension.
    pub id: String,
    /// Shown as plain text, 1-60 characters.
    pub name: String,
    /// Which kind of title the feed lists. Without it the feed applies to
    /// every content type of the extension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<ContentType>,
}

/// A building block of the source page. The set is closed: the app draws these
/// and the extension only chooses and orders them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    /// Large banners that swipe sideways. Page 1 of the feed.
    Carousel,
    /// Poster cards in a row that scrolls sideways. Page 1 of the feed.
    Horizontal,
    /// Poster cards in columns, every page, with "Load more".
    Grid,
}

impl<'de> Deserialize<'de> for Component {
    /// A component name this host does not know is drawn as `Horizontal`: it
    /// only changes how a feed looks, not what it does.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;

        Ok(match name.as_str() {
            "carousel" => Self::Carousel,
            "grid" => Self::Grid,
            _ => Self::Horizontal,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutSection {
    pub component: Component,
    /// The id of a feed of this extension, declared or standard.
    pub feed: String,
    /// Defaults to the feed's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// The order and shape of the source page. Without a layout the source page
/// shows one tab per feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub sections: Vec<LayoutSection>,
}

/// Where the code behind a feed lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedSource {
    /// A function in the script's `feeds` export.
    Declared,
    /// The function of a listing capability, called as before.
    Capability(Capability),
}

/// A feed as the app sees it: declared ones plus one for each listing
/// capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveFeed {
    pub id: String,
    pub name: String,
    /// One of the four ids with a fixed meaning (`ongoing`, `trending`,
    /// `complete`, `upcoming`).
    pub standard: bool,
    /// `None` means every content type of the extension.
    pub content_type: Option<ContentType>,
    pub source: FeedSource,
}

fn standard_name(id: &str) -> Option<&'static str> {
    STANDARD_FEEDS
        .iter()
        .find(|(capability, _)| capability.export_name() == id)
        .map(|(_, name)| *name)
}

pub fn is_standard_feed_id(id: &str) -> bool {
    standard_name(id).is_some()
}

fn is_standard_capability(capability: Capability) -> bool {
    STANDARD_FEEDS
        .iter()
        .any(|(standard, _)| *standard == capability)
}

/// The capability whose export name is `id`, if any.
fn capability_named(id: &str) -> Option<Capability> {
    const ALL: [Capability; 10] = [
        Capability::Ongoing,
        Capability::Complete,
        Capability::Trending,
        Capability::Upcoming,
        Capability::Search,
        Capability::Genres,
        Capability::GenreSearch,
        Capability::Details,
        Capability::Media,
        Capability::Resolve,
    ];

    ALL.into_iter()
        .find(|capability| capability.export_name() == id)
}

/// Whether `id` can be a feed id: `[a-z0-9][a-z0-9_-]{0,63}`.
pub fn is_valid_feed_id(id: &str) -> bool {
    let mut chars = id.chars();

    let Some(first) = chars.next() else {
        return false;
    };

    id.len() <= MAX_FEED_ID_LEN
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

fn check_label(what: &str, text: &str) -> Result<()> {
    if text.trim().is_empty() || text.chars().count() > MAX_LABEL_LEN {
        return Err(Error::Manifest(format!(
            "{what} must be 1-{MAX_LABEL_LEN} characters"
        )));
    }

    if text.chars().any(char::is_control) {
        return Err(Error::Manifest(format!(
            "{what} must not contain control characters"
        )));
    }

    Ok(())
}

impl Manifest {
    /// The feeds the app can offer for this extension: one per listing
    /// capability, in the order the source page shows them, then the declared
    /// feeds in the order of the manifest.
    pub fn effective_feeds(&self) -> Vec<EffectiveFeed> {
        let standard = STANDARD_FEEDS
            .iter()
            .filter(|(capability, _)| self.capabilities.contains(capability))
            .map(|(capability, name)| EffectiveFeed {
                id: capability.export_name().to_owned(),
                name: (*name).to_owned(),
                standard: true,
                content_type: None,
                source: FeedSource::Capability(*capability),
            });

        let declared = self.feeds.iter().map(|feed| EffectiveFeed {
            id: feed.id.clone(),
            name: feed.name.trim().to_owned(),
            standard: is_standard_feed_id(&feed.id),
            content_type: feed.content_type,
            source: FeedSource::Declared,
        });

        standard.chain(declared).collect()
    }

    /// One effective feed by id.
    pub fn feed(&self, id: &str) -> Option<EffectiveFeed> {
        self.effective_feeds()
            .into_iter()
            .find(|feed| feed.id == id)
    }

    /// Custom feeds that a layout leaves out. With a layout, the source page
    /// only shows what it lists, so these cannot be reached. (A standard feed
    /// that the layout leaves out still appears on the Anime and Manga pages.)
    pub fn unplaced_feeds(&self) -> Vec<String> {
        let Some(layout) = &self.layout else {
            return Vec::new();
        };

        self.effective_feeds()
            .into_iter()
            .filter(|feed| !feed.standard)
            .filter(|feed| {
                layout
                    .sections
                    .iter()
                    .all(|section| section.feed != feed.id)
            })
            .map(|feed| feed.id)
            .collect()
    }

    pub(crate) fn validate_feeds(&self) -> Result<()> {
        let fail = |message: String| Err(Error::Manifest(message));

        if self.feeds.len() > MAX_FEEDS {
            return fail(format!("at most {MAX_FEEDS} feeds are supported"));
        }

        let mut seen = BTreeSet::new();

        for feed in &self.feeds {
            if !is_valid_feed_id(&feed.id) {
                return fail(format!(
                    "feed id '{}' is invalid: use 1-{MAX_FEED_ID_LEN} characters of a-z, 0-9, '_' or '-', \
                     starting with a letter or digit",
                    feed.id
                ));
            }

            if !seen.insert(feed.id.as_str()) {
                return fail(format!("feed '{}' is declared more than once", feed.id));
            }

            check_label(&format!("name of feed '{}'", feed.id), &feed.name)?;

            if let Some(content_type) = feed.content_type
                && !self.content_types.contains(&content_type)
            {
                return fail(format!(
                    "feed '{}' lists {content_type:?} titles, which are not in content_types",
                    feed.id
                ));
            }

            if let Some(capability) = capability_named(&feed.id) {
                if !is_standard_capability(capability) {
                    return fail(format!(
                        "feed id '{}' is reserved: it is the name of a capability",
                        feed.id
                    ));
                }

                if self.capabilities.contains(&capability) {
                    return fail(format!(
                        "feed '{}' is already offered by the '{capability}' capability: declare it once",
                        feed.id
                    ));
                }
            }
        }

        if let Some(layout) = &self.layout {
            self.validate_layout(layout)?;
        }

        Ok(())
    }

    fn validate_layout(&self, layout: &Layout) -> Result<()> {
        let fail = |message: String| Err(Error::Manifest(message));

        if layout.sections.is_empty() || layout.sections.len() > MAX_LAYOUT_SECTIONS {
            return fail(format!("layout needs 1-{MAX_LAYOUT_SECTIONS} sections"));
        }

        let known: BTreeSet<String> = self
            .effective_feeds()
            .into_iter()
            .map(|feed| feed.id)
            .collect();
        let mut used = BTreeSet::new();
        let last = layout.sections.len() - 1;

        for (index, section) in layout.sections.iter().enumerate() {
            if !known.contains(&section.feed) {
                return fail(format!(
                    "layout section {} uses feed '{}', which this extension does not offer",
                    index + 1,
                    section.feed
                ));
            }

            if !used.insert(section.feed.as_str()) {
                return fail(format!(
                    "layout uses feed '{}' more than once",
                    section.feed
                ));
            }

            if let Some(title) = &section.title {
                check_label(&format!("title of layout section {}", index + 1), title)?;
            }

            if section.component == Component::Grid && index != last {
                return fail(
                    "a grid section must be the last one: it keeps growing as pages load".into(),
                );
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A manifest with the given extra JSON members.
    fn parse(capabilities: &str, extra: &str) -> Result<Manifest> {
        Manifest::parse(&format!(
            r#"{{"id":"site","name":"Site","version":"1.0.0","api_version":1,
                "content_types":["anime"],"capabilities":{capabilities}{extra}}}"#
        ))
    }

    fn rejected(capabilities: &str, extra: &str) -> String {
        parse(capabilities, extra).unwrap_err().to_string()
    }

    #[test]
    fn a_manifest_without_feeds_still_offers_its_listing_capabilities() {
        let manifest = parse(r#"["search","upcoming","ongoing"]"#, "").unwrap();

        let ids: Vec<_> = manifest
            .effective_feeds()
            .into_iter()
            .map(|feed| (feed.id, feed.standard, feed.source))
            .collect();

        // In the order the source page shows them, not the manifest's.
        assert_eq!(
            ids,
            [
                (
                    "ongoing".to_string(),
                    true,
                    FeedSource::Capability(Capability::Ongoing)
                ),
                (
                    "upcoming".to_string(),
                    true,
                    FeedSource::Capability(Capability::Upcoming)
                ),
            ]
        );
        assert!(manifest.layout.is_none());
        assert!(manifest.unplaced_feeds().is_empty());
    }

    #[test]
    fn declared_feeds_follow_the_standard_ones() {
        let manifest = parse(
            r#"["search","ongoing"]"#,
            r#","feeds":[{"id":"popular","name":" Terpopuler "},
                         {"id":"complete","name":"Tamat","content_type":"anime"}]"#,
        )
        .unwrap();

        let feeds = manifest.effective_feeds();
        let summary: Vec<_> = feeds
            .iter()
            .map(|feed| (feed.id.as_str(), feed.name.as_str(), feed.standard))
            .collect();

        assert_eq!(
            summary,
            [
                ("ongoing", "Ongoing", true),
                ("popular", "Terpopuler", false),
                // A standard id may be declared as a feed when the capability
                // is not declared.
                ("complete", "Tamat", true),
            ]
        );
        assert_eq!(feeds[2].content_type, Some(ContentType::Anime));
        assert_eq!(feeds[2].source, FeedSource::Declared);
        assert_eq!(manifest.feed("popular").unwrap().name, "Terpopuler");
        assert!(manifest.feed("missing").is_none());
    }

    #[test]
    fn rejects_bad_feeds() {
        let cases = [
            (
                r#","feeds":[{"id":"Bad Id","name":"x"}]"#,
                "feed id 'Bad Id' is invalid",
            ),
            (r#","feeds":[{"id":"","name":"x"}]"#, "is invalid"),
            (r#","feeds":[{"id":"_x","name":"x"}]"#, "is invalid"),
            (
                r#","feeds":[{"id":"a","name":"x"},{"id":"a","name":"y"}]"#,
                "declared more than once",
            ),
            (r#","feeds":[{"id":"a","name":""}]"#, "1-60 characters"),
            (r#","feeds":[{"id":"a","name":"   "}]"#, "1-60 characters"),
            (
                r#","feeds":[{"id":"a","name":"line\nbreak"}]"#,
                "control characters",
            ),
            (
                r#","feeds":[{"id":"a","name":"x","content_type":"manga"}]"#,
                "not in content_types",
            ),
            (
                r#","feeds":[{"id":"ongoing","name":"Terbaru"}]"#,
                "already offered by the 'ongoing' capability",
            ),
            (r#","feeds":[{"id":"search","name":"x"}]"#, "reserved"),
            (r#","feeds":[{"id":"media","name":"x"}]"#, "reserved"),
        ];

        for (extra, message) in cases {
            let error = rejected(r#"["search","ongoing"]"#, extra);
            assert!(error.contains(message), "{extra}: {error}");
        }

        let many: Vec<String> = (0..=MAX_FEEDS)
            .map(|index| format!(r#"{{"id":"f{index}","name":"Feed"}}"#))
            .collect();
        let error = rejected(
            r#"["search"]"#,
            &format!(r#","feeds":[{}]"#, many.join(",")),
        );
        assert!(error.contains("at most 16 feeds"), "{error}");

        let long = "a".repeat(65);
        let error = rejected(
            r#"["search"]"#,
            &format!(r#","feeds":[{{"id":"{long}","name":"x"}}]"#),
        );
        assert!(error.contains("is invalid"), "{error}");
    }

    #[test]
    fn a_layout_may_use_declared_and_standard_feeds() {
        let manifest = parse(
            r#"["search","trending","ongoing"]"#,
            r#","feeds":[{"id":"popular","name":"Terpopuler"}],
               "layout":{"sections":[
                   {"component":"carousel","feed":"trending"},
                   {"component":"horizontal","feed":"popular","title":"Pilihan"},
                   {"component":"grid","feed":"ongoing"}]}"#,
        )
        .unwrap();

        let layout = manifest.layout.unwrap();
        assert_eq!(layout.sections.len(), 3);
        assert_eq!(layout.sections[0].component, Component::Carousel);
        assert_eq!(layout.sections[1].title.as_deref(), Some("Pilihan"));
        assert_eq!(layout.sections[2].component, Component::Grid);
    }

    #[test]
    fn an_unknown_component_is_drawn_as_horizontal() {
        let manifest = parse(
            r#"["search","ongoing","trending"]"#,
            r#","layout":{"sections":[
                   {"component":"mosaic","feed":"trending"},
                   {"component":"grid","feed":"ongoing"}]}"#,
        )
        .unwrap();

        assert_eq!(
            manifest.layout.unwrap().sections[0].component,
            Component::Horizontal
        );

        // It is still a string: other types are mistakes.
        assert!(
            parse(
                r#"["search","ongoing"]"#,
                r#","layout":{"sections":[{"component":3,"feed":"ongoing"}]}"#,
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_bad_layouts() {
        let capabilities = r#"["search","ongoing","trending"]"#;
        let cases = [
            (r#","layout":{"sections":[]}"#, "1-12 sections"),
            (
                r#","layout":{"sections":[{"component":"grid","feed":"nope"}]}"#,
                "does not offer",
            ),
            (
                r#","layout":{"sections":[{"component":"horizontal","feed":"ongoing"},
                                          {"component":"carousel","feed":"ongoing"}]}"#,
                "more than once",
            ),
            (
                r#","layout":{"sections":[{"component":"grid","feed":"ongoing"},
                                          {"component":"horizontal","feed":"trending"}]}"#,
                "grid section must be the last",
            ),
            (
                r#","layout":{"sections":[{"component":"grid","feed":"ongoing","title":""}]}"#,
                "title of layout section 1",
            ),
            (
                r#","layout":{"sections":[{"component":"grid","feed":"ongoing","title":"a\tb"}]}"#,
                "control characters",
            ),
        ];

        for (extra, message) in cases {
            let error = rejected(capabilities, extra);
            assert!(error.contains(message), "{extra}: {error}");
        }

        let too_many: Vec<String> = (0..=MAX_LAYOUT_SECTIONS)
            .map(|index| format!(r#"{{"component":"horizontal","feed":"f{index}"}}"#))
            .collect();
        let feeds: Vec<String> = (0..=MAX_LAYOUT_SECTIONS)
            .map(|index| format!(r#"{{"id":"f{index}","name":"F"}}"#))
            .collect();
        let error = rejected(
            r#"["search"]"#,
            &format!(
                r#","feeds":[{}],"layout":{{"sections":[{}]}}"#,
                feeds.join(","),
                too_many.join(",")
            ),
        );
        // More than 16 feeds are refused first; 13 sections is the other limit.
        assert!(
            error.contains("at most 16 feeds") || error.contains("1-12 sections"),
            "{error}"
        );
    }

    #[test]
    fn custom_feeds_left_out_of_a_layout_are_reported() {
        let manifest = parse(
            r#"["search","ongoing","trending"]"#,
            r#","feeds":[{"id":"popular","name":"A"},{"id":"schedule","name":"B"}],
               "layout":{"sections":[{"component":"grid","feed":"popular"}]}"#,
        )
        .unwrap();

        // Standard feeds are not "lost": the Anime and Manga pages show them.
        assert_eq!(manifest.unplaced_feeds(), ["schedule"]);

        // Without a layout every feed has a tab.
        let manifest = parse(r#"["search"]"#, r#","feeds":[{"id":"popular","name":"A"}]"#).unwrap();
        assert!(manifest.unplaced_feeds().is_empty());
    }

    #[test]
    fn feed_ids_follow_the_documented_shape() {
        for good in ["a", "popular", "top-100", "a_b", "0day", &"a".repeat(64)] {
            assert!(is_valid_feed_id(good), "{good}");
        }
        for bad in ["", "A", "-a", "_a", "a b", "a.b", "é", &"a".repeat(65)] {
            assert!(!is_valid_feed_id(bad), "{bad}");
        }
    }

    #[test]
    fn manifests_round_trip_through_json() {
        let original = parse(
            r#"["search","ongoing"]"#,
            r#","feeds":[{"id":"popular","name":"Terpopuler","content_type":"anime"}],
               "layout":{"sections":[{"component":"carousel","feed":"popular","title":"Top"}]}"#,
        )
        .unwrap();

        let json = serde_json::to_string(&original).unwrap();

        assert_eq!(Manifest::parse(&json).unwrap(), original);
    }
}
