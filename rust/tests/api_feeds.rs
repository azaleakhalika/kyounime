//! Feeds and layouts as Dart sees them: `ExtensionInfo.feeds`, `layout`, and
//! `fetch_feed`.

mod common;

use common::{init, zip_of};

/// A package from a manifest and a script.
fn pkg(manifest: &str, script: &str) -> Vec<u8> {
    zip_of(&[("manifest.json", manifest), ("index.js", script)])
}
use rust_lib_kyounime::api::extensions::*;
use rust_lib_kyounime::api::types::*;

fn kind<T: std::fmt::Debug>(result: Result<T, ExtensionError>) -> (ErrorKind, ExtensionError) {
    let error = result.expect_err("expected an error");
    (error.kind, error)
}

/// Anime and manga, one standard feed, two declared feeds (one only for
/// manga), and a layout.
const MANIFEST: &str = r#"{
    "id": "api-feeds", "name": "Feeds", "version": "1.0.0", "api_version": 1,
    "content_types": ["anime", "manga"],
    "capabilities": ["search", "trending", "upcoming"],
    "feeds": [
        { "id": "popular", "name": " Terpopuler " },
        { "id": "chapters", "name": "Bab baru", "content_type": "manga" }
    ],
    "layout": { "sections": [
        { "component": "carousel", "feed": "trending" },
        { "component": "mosaic", "feed": "popular", "title": " Pilihan " },
        { "component": "horizontal", "feed": "upcoming" },
        { "component": "grid", "feed": "chapters" }
    ] }
}"#;

const SCRIPT: &str = r#"export default {
    search: () => ({ items: [], has_next: false }),
    trending: ({ page }) => ({ items: [{ id: "t", title: "Trending " + page }], has_next: false }),
    upcoming: () => ({ items: [], has_next: false }),
    feeds: {
        popular: ({ page }) => ({
            items: [{ id: "p" + page, title: "Popular " + page, banner: "b.jpg" }], has_next: page < 2 }),
        chapters: () => { throw new Error("site layout changed"); },
    },
};"#;

#[tokio::test]
async fn extension_info_lists_feeds_and_the_layout() {
    init(300);
    install_extension(pkg(MANIFEST, SCRIPT)).await.unwrap();

    let info = get_extension("api-feeds".into()).unwrap().unwrap();
    let feeds: Vec<_> = info
        .feeds
        .iter()
        .map(|feed| {
            (
                feed.id.as_str(),
                feed.name.as_str(),
                feed.standard,
                feed.content_kinds.clone(),
            )
        })
        .collect();

    let both = vec![ContentKind::Anime, ContentKind::Manga];

    assert_eq!(
        feeds,
        [
            // Standard feeds first, in the order the source page shows them.
            ("trending", "Trending", true, both.clone()),
            ("upcoming", "Upcoming", true, both.clone()),
            // Then the declared ones, named as the extension wrote them.
            ("popular", "Terpopuler", false, both.clone()),
            ("chapters", "Bab baru", false, vec![ContentKind::Manga]),
        ]
    );

    assert_eq!(
        info.layout,
        [
            LayoutSection {
                component: LayoutComponent::Carousel,
                feed_id: "trending".into(),
                title: None,
            },
            // A component this app does not know is drawn as `horizontal`.
            LayoutSection {
                component: LayoutComponent::Horizontal,
                feed_id: "popular".into(),
                title: Some("Pilihan".into()),
            },
            LayoutSection {
                component: LayoutComponent::Horizontal,
                feed_id: "upcoming".into(),
                title: None,
            },
            LayoutSection {
                component: LayoutComponent::Grid,
                feed_id: "chapters".into(),
                title: None,
            },
        ]
    );

    // The same data comes with the list.
    let listed = list_extensions().unwrap();
    assert_eq!(
        listed.iter().find(|e| e.id == "api-feeds").unwrap().feeds,
        info.feeds
    );
}

#[tokio::test]
async fn an_extension_without_feeds_or_layout_still_lists_its_listings() {
    init(300);
    install_extension(pkg(
        r#"{"id":"api-plain","name":"Plain","version":"1.0.0","api_version":1,
            "content_types":["anime"],"capabilities":["search","ongoing"]}"#,
        r#"export default { search: () => null,
            ongoing: () => ({ items: [], has_next: false }) };"#,
    ))
    .await
    .unwrap();

    let info = get_extension("api-plain".into()).unwrap().unwrap();

    assert_eq!(info.feeds.len(), 1);
    assert_eq!(info.feeds[0].id, "ongoing");
    assert!(info.feeds[0].standard);
    assert!(info.layout.is_empty());
}

#[tokio::test]
async fn fetches_declared_and_standard_feeds() {
    init(300);
    install_extension(pkg(MANIFEST, SCRIPT)).await.unwrap();

    let popular = fetch_feed("api-feeds".into(), "popular".into(), 1)
        .await
        .unwrap();
    assert_eq!(popular.items[0].title, "Popular 1");
    assert_eq!(popular.items[0].banner.as_deref(), Some("b.jpg"));
    assert!(popular.has_next);

    let trending = fetch_feed("api-feeds".into(), "trending".into(), 3)
        .await
        .unwrap();
    assert_eq!(trending.items[0].title, "Trending 3");
}

#[tokio::test]
async fn feed_failures_name_the_extension_and_the_right_kind() {
    init(300);
    install_extension(pkg(MANIFEST, SCRIPT)).await.unwrap();

    // A feed the extension does not offer, even a standard one: refused
    // without starting the script.
    for feed in ["ongoing", "complete", "secret", "search", "constructor", ""] {
        let (k, e) = kind(fetch_feed("api-feeds".into(), feed.into(), 1).await);
        assert_eq!(
            (k, e.extension_id.as_deref()),
            (ErrorKind::Unsupported, Some("api-feeds")),
            "{feed:?}"
        );
    }

    let (k, e) = kind(fetch_feed("no-such".into(), "popular".into(), 1).await);
    assert_eq!(
        (k, e.extension_id.as_deref()),
        (ErrorKind::NotFound, Some("no-such"))
    );

    // The script failing is the script's error, and the extension keeps working.
    let (k, e) = kind(fetch_feed("api-feeds".into(), "chapters".into(), 1).await);
    assert_eq!(k, ErrorKind::Script);
    assert!(e.message.contains("site layout changed"), "{}", e.message);
    assert!(
        fetch_feed("api-feeds".into(), "popular".into(), 1)
            .await
            .is_ok()
    );

    set_extension_enabled("api-feeds".into(), false).unwrap();
    let (k, _) = kind(fetch_feed("api-feeds".into(), "popular".into(), 1).await);
    assert_eq!(k, ErrorKind::Disabled);
    set_extension_enabled("api-feeds".into(), true).unwrap();
}

#[tokio::test]
async fn installing_a_package_whose_script_lacks_a_feed_reports_the_feed() {
    init(300);

    let error = install_extension(pkg(
        MANIFEST,
        r#"export default { search: () => null, trending: () => null, upcoming: () => null,
            feeds: { popular: () => null } };"#,
    ))
    .await
    .unwrap_err();

    assert_eq!(error.kind, ErrorKind::MissingExport);
    assert!(error.message.contains("chapters"), "{}", error.message);
}
