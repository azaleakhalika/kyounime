//! Feeds through the extension manager: real zips, real folders.

use std::io::{Cursor, Write};

use rust_lib_kyounime::extension::error::Error;
use rust_lib_kyounime::extension::feeds::{Component, FeedSource};
use rust_lib_kyounime::extension::manager::{ExtensionManager, ManagerConfig};
use rust_lib_kyounime::extension::manifest::Capability;
use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn zip_of(manifest: &str, script: &str) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));

    writer
        .start_file("manifest.json", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(manifest.as_bytes()).unwrap();
    writer
        .start_file("index.js", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(script.as_bytes()).unwrap();

    writer.finish().unwrap().into_inner()
}

fn open(dir: &TempDir) -> ExtensionManager {
    ExtensionManager::open(ManagerConfig::new(dir.path().join("extensions"))).unwrap()
}

/// An extension with one standard feed (the `ongoing` capability), one custom
/// feed and a layout.
const MANIFEST: &str = r#"{
    "id": "site", "name": "Site", "version": "1.0.0", "api_version": 1,
    "content_types": ["anime"],
    "capabilities": ["search", "ongoing"],
    "feeds": [{ "id": "popular", "name": "Terpopuler" }],
    "layout": { "sections": [
        { "component": "carousel", "feed": "popular" },
        { "component": "grid", "feed": "ongoing", "title": "Terbaru" }
    ] }
}"#;

const SCRIPT: &str = r#"export default {
    search: () => ({ items: [], has_next: false }),
    ongoing: ({ page }) => ({
        items: [{ id: "o" + page, title: "Ongoing page " + page }], has_next: page < 3 }),
    feeds: {
        popular: ({ page }) => ({
            items: [{ id: "p" + page, title: "Popular page " + page }], has_next: page < 2 }),
    },
};"#;

#[tokio::test]
async fn lists_standard_and_declared_feeds_with_their_layout() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);

    manager.install(zip_of(MANIFEST, SCRIPT)).await.unwrap();

    let feeds = manager.feeds("site").unwrap();
    let ids: Vec<_> = feeds
        .iter()
        .map(|feed| (feed.id.as_str(), feed.standard, feed.source))
        .collect();

    assert_eq!(
        ids,
        [
            ("ongoing", true, FeedSource::Capability(Capability::Ongoing)),
            ("popular", false, FeedSource::Declared),
        ]
    );

    let layout = manager.get("site").unwrap().layout.unwrap();
    assert_eq!(layout.sections[0].component, Component::Carousel);
    assert_eq!(layout.sections[1].title.as_deref(), Some("Terbaru"));

    assert!(matches!(manager.feeds("ghost"), Err(Error::NotFound(_))));
}

#[tokio::test]
async fn fetches_pages_of_declared_and_standard_feeds_the_same_way() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);

    manager.install(zip_of(MANIFEST, SCRIPT)).await.unwrap();

    let popular = manager.fetch_feed("site", "popular", 2).await.unwrap();
    assert_eq!(popular.items[0].title, "Popular page 2");
    assert!(!popular.has_next);

    // The standard feed runs the capability, as `ongoing` always did.
    let ongoing = manager.fetch_feed("site", "ongoing", 2).await.unwrap();
    assert_eq!(ongoing.items[0].title, "Ongoing page 2");
    assert!(ongoing.has_next);

    let direct = manager.ongoing("site", 2).await.unwrap();
    assert_eq!(direct, ongoing);
}

#[tokio::test]
async fn refuses_unknown_feeds_missing_extensions_and_disabled_extensions() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);

    manager.install(zip_of(MANIFEST, SCRIPT)).await.unwrap();

    // `trending` is a standard feed, but this extension does not offer it.
    for feed in ["trending", "secret", "search", "constructor", ""] {
        assert!(
            matches!(
                manager.fetch_feed("site", feed, 1).await,
                Err(Error::UnknownFeed { .. })
            ),
            "{feed:?}"
        );
    }

    assert!(matches!(
        manager.fetch_feed("ghost", "popular", 1).await,
        Err(Error::NotFound(_))
    ));

    manager.set_enabled("site", false).unwrap();
    assert!(matches!(
        manager.fetch_feed("site", "popular", 1).await,
        Err(Error::Disabled(_))
    ));
    assert!(matches!(
        manager.fetch_feed("site", "ongoing", 1).await,
        Err(Error::Disabled(_))
    ));
}

#[tokio::test]
async fn install_refuses_a_package_whose_script_lacks_a_declared_feed() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);

    let error = manager
        .install(zip_of(
            MANIFEST,
            r#"export default { search: () => null, ongoing: () => null, feeds: {} };"#,
        ))
        .await
        .unwrap_err();

    assert!(matches!(error, Error::MissingFeed(id) if id == "popular"));
    assert!(manager.get("site").is_none());
}

#[tokio::test]
async fn install_refuses_a_bad_manifest_layout() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);
    let broken = MANIFEST.replace(r#""feed": "ongoing""#, r#""feed": "nowhere""#);

    let error = manager.install(zip_of(&broken, SCRIPT)).await.unwrap_err();

    assert!(error.to_string().contains("does not offer"), "{error}");
}

#[tokio::test]
async fn an_extension_with_only_standard_capabilities_needs_no_changes() {
    let dir = TempDir::new().unwrap();
    let manager = open(&dir);

    manager
        .install(zip_of(
            r#"{"id":"old","name":"Old","version":"1.0.0","api_version":1,
                "content_types":["anime"],"capabilities":["search","trending","ongoing"]}"#,
            r#"export default {
                search: () => null,
                ongoing: ({ page }) => ({ items: [{ id: "1", title: "O" + page }], has_next: false }),
                trending: ({ page }) => ({ items: [{ id: "2", title: "T" + page }], has_next: false }),
            };"#,
        ))
        .await
        .unwrap();

    let ids: Vec<_> = manager
        .feeds("old")
        .unwrap()
        .into_iter()
        .map(|feed| feed.id)
        .collect();
    assert_eq!(ids, ["ongoing", "trending"]);

    assert_eq!(
        manager
            .fetch_feed("old", "trending", 1)
            .await
            .unwrap()
            .items[0]
            .title,
        "T1"
    );
    assert!(manager.get("old").unwrap().layout.is_none());
}
