# Source page layout and feeds

An extension decides what its source page shows and in which order, without
any change to the app. This page explains how that works and where each part
lives. The rules an extension author follows are in the
[manifest reference](../../rust/docs/extensions/manifest.md#feeds-and-layout).

## Concepts

- A **feed** is a paged list of titles that one extension offers. The four
  listing capabilities (`ongoing`, `trending`, `complete`, `upcoming`) are the
  *standard feeds*. An extension can declare more in `feeds`, each backed by a
  function of the script's `feeds` export.
- A **layout** is an optional `layout` in the manifest: up to 12 *sections*,
  each a closed **component** (`carousel`, `horizontal`, `grid`) showing one
  feed. The extension chooses and orders components; the app draws them.
- Without a layout, or when none of its sections lists the content kind of the
  page, the source page keeps one tab per feed.
- The Anime and Manga pages are not affected: they are still built from the
  four standard feeds across all sources. A custom feed appears only on its
  own source page.

## Data flow

1. `manifest.json` declares `feeds` and `layout`. The Rust core validates both
   when the manifest is parsed, before any script runs, and checks at load
   time that every declared feed is a function of `feeds`.
2. `ExtensionInfo.feeds` (`FeedInfo`) and `ExtensionInfo.layout`
   (`LayoutSection`, `LayoutComponent`) carry the result to Dart. `feeds`
   already contains one entry per declared listing capability, so Dart never
   has to know that the standard feeds are capabilities.
3. `ContentSourceController` keeps the feeds that list the page's content kind
   and builds one `SourceSection` per layout section whose feed is among them.
4. Each section is read with `ContentGateway.fetchFeed`, then
   `ExtensionService.fetchFeed`, then the generated `fetchFeed`, then
   `ExtensionManager::fetch_feed`. A standard feed runs its capability; a
   declared feed runs `feeds[id]` through a fixed script in which the feed id
   is data, never part of the script text.
5. `ContentSourcePage` draws the sections, or the tabs.

## Where the code is

### Rust core

| File | Responsibility |
| --- | --- |
| `rust/src/extension/feeds.rs` | Types (`Feed`, `Layout`, `LayoutSection`, `Component`, `EffectiveFeed`), every manifest rule for feeds and layouts, `Manifest::effective_feeds`, `unplaced_feeds`. |
| `rust/src/extension/manifest.rs` | The `feeds` and `layout` fields and the call into validation. |
| `rust/src/extension/mod.rs` | `Target::Feed`, the fixed dispatch script, the install-time export check, `Extension::call_feed`. |
| `rust/src/extension/manager.rs` | `feeds(id)` and `fetch_feed(id, feed, page)`. |
| `rust/src/extension/error.rs` | `MissingFeed` and `UnknownFeed`. |
| `rust/src/api/types.rs`, `rust/src/api/extensions.rs`, `rust/src/utils/convert.rs` | The FRB-facing types, `fetch_feed`, and the conversions. |
| `rust/src/bin/main.rs` | `kyx run --feed <id>` and the `kyx check` warning for unreachable feeds. |
| `rust/tests/feeds.rs`, `rust/tests/api_feeds.rs` | Integration tests through the manager and through the API. |

### Flutter

| File | Responsibility |
| --- | --- |
| `lib/features/sources/browse/source_section.dart` | State of one section: items, loading, error, has-next. |
| `lib/features/sources/browse/content_source_controller.dart` | Builds the sections, loads them one call at a time, search and refresh, "See all" entry (`initialFeedId`). |
| `lib/features/sources/browse/content_source_page.dart` | `_LayoutSections`, `_SectionView` (carousel and horizontal), and the grid through `_ContentResults`. |
| `lib/features/content/widgets/featured_carousel.dart` | `FeaturedCarousel`, `FeaturedCard`, `FeaturedCarouselSkeleton`. |
| `lib/features/content/widgets/poster_row.dart` | `PosterRow`, `PosterRowSkeleton`. |
| `lib/features/content/data/content_gateway.dart`, `lib/core/extensions/extension_service.dart` | `fetchFeed`. |
| `lib/app/router.dart` | The `feed` query parameter of the source route. |

The extensions repository has the matching author-side checks in `index.js`
(`validateFeedsAndLayout`) and the authoring guide.

## Behavior of the page

- The sections load from the top, **one call at a time**. Calls to one
  extension queue in the core, and a call that times out fails the ones queued
  behind it, so the page never has two section calls in flight.
- A section that fails shows its own error with "Try again"; the others carry
  on. A section with nothing to show is hidden. If everything is empty, one
  empty state is shown.
- The `grid` section is always the last one and is the controller's own list,
  so it keeps "Load more". Carousel and horizontal sections show page 1 only,
  up to 12 titles, with "See all" when the feed has more. "See all" opens the
  source page with `?feed=<id>`, which shows that feed in the tab view.
- Pull to refresh reloads the whole layout. A search replaces the sections with
  its results; clearing it brings them back.

## Recipes

A layout from standard feeds only (no script change):

```json
"layout": { "sections": [
  { "component": "carousel", "feed": "trending" },
  { "component": "horizontal", "feed": "upcoming", "title": "Segera tayang" },
  { "component": "grid", "feed": "ongoing", "title": "Episode terbaru" }
] }
```

A new listing: declare it, export it, and place it.

```json
"feeds": [{ "id": "popular", "name": "Terpopuler" }],
"layout": { "sections": [
  { "component": "horizontal", "feed": "popular" },
  { "component": "grid", "feed": "ongoing" }
] }
```

```js
export default {
  ongoing: ({ page }) => { /* ... */ },
  feeds: {
    popular: async ({ page }) => ({ items: [/* ... */], has_next: page < 3 }),
  },
};
```

Check it with `kyx check <folder>` (validates the manifest and warns about
feeds the layout leaves out) and `kyx run <folder> --feed popular`.

## Adding a component

A component is closed on purpose: an extension picks one of a fixed set, and an
unknown name is drawn as `horizontal` by older apps. To add one (say `list`):

1. `rust/src/extension/feeds.rs`: add the variant to `Component`, with its
   documentation and any new rule.
2. `rust/src/api/types.rs` and `rust/src/utils/convert.rs`: add it to
   `LayoutComponent` and the conversion. Regenerate the FRB bindings.
3. `lib/features/sources/browse/content_source_page.dart`: draw it in
   `_SectionView` (and give it a skeleton if it loads).
4. The extensions repository: add it to `LAYOUT_COMPONENTS` in `index.js`, and
   document it in the authoring guide and the manifest reference.
5. Add tests at each layer (`feeds.rs`, `content_source_controller_test.dart`).

## Limits

- Sections load eagerly from the top rather than when they scroll into view:
  the page builds all its children at once, and at most 12 sections are
  queued.
- A search request is not queued with the section calls, so it can overlap
  with one section call that is still running.
- There is one layout per extension, shared by all of its content types.
