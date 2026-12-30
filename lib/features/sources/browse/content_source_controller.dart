import 'package:kyounime/core/extensions/content_failure.dart';
import 'package:kyounime/core/extensions/extension_service.dart';
import 'package:kyounime/src/rust/api/types.dart' as rust;
import 'package:signals/signals.dart';

import 'package:kyounime/features/content/data/content_gateway.dart';
import 'package:kyounime/features/sources/browse/source_section.dart';

/// State for browsing one installed extension as a content source.
final class ContentSourceController {
  ContentSourceController({
    required this.extensionId,
    required this.contentKind,
    this.initialFeedId,
    this.useLayout = true,
    ContentGateway? gateway,
  }) : _gateway =
           gateway ?? ExtensionServiceContentGateway(ExtensionService.instance);

  final String extensionId;
  final rust.ContentKind contentKind;

  /// Opens this feed in the tab view. Used by "See all" on a layout section.
  final String? initialFeedId;

  /// Whether to draw the extension's layout when it has one. Without a layout
  /// (or with this off) the page shows one tab per feed.
  final bool useLayout;
  final ContentGateway _gateway;

  final Signal<rust.ExtensionInfo?> extension = signal(null);

  /// The feed whose tab is selected. Null before the first load and while
  /// searching.
  final Signal<String?> selectedFeedId = signal(null);

  /// True while the search box, not a feed tab, decides what is shown.
  final Signal<bool> isSearchMode = signal(false);
  final Signal<List<rust.ContentSummary>> items = signal([]);
  final Signal<int> page = signal(1);
  final Signal<bool> hasNext = signal(false);
  final Signal<bool> isLoading = signal(false);
  final Signal<bool> isLoadingMore = signal(false);
  final Signal<Object?> error = signal(null);
  final Signal<String> query = signal('');

  /// The sections of the extension's layout that can be drawn for
  /// [contentKind]. Empty means the page shows tabs.
  final Signal<List<SourceSection>> sections = signal([]);

  int _requestVersion = 0;
  int _layoutVersion = 0;
  Future<void> _queue = Future.value();

  /// True when the page is drawn from the extension's layout.
  bool get usesLayout => sections.value.isNotEmpty;

  /// The layout's grid section, if it has one. It is always the last section;
  /// its list is the controller's [items] with [loadMore].
  SourceSection? get gridSection {
    final all = sections.value;

    if (all.isEmpty || !all.last.isGrid) return null;

    return all.last;
  }

  bool get supportsSearch =>
      extension.value?.capabilities.contains(rust.CapabilityKind.search) ??
      false;

  /// The extension's feeds that list [contentKind], in the order the source
  /// page shows them: the standard ones first, then the declared ones.
  List<rust.FeedInfo> get feeds => [
    for (final feed in extension.value?.feeds ?? const <rust.FeedInfo>[])
      if (feed.contentKinds.contains(contentKind)) feed,
  ];

  /// The feed behind the selected tab, if one is selected.
  rust.FeedInfo? get selectedFeed {
    final id = selectedFeedId.value;

    if (id == null) return null;

    for (final feed in feeds) {
      if (feed.id == id) return feed;
    }

    return null;
  }

  Future<void> initialize() async {
    error.value = null;

    try {
      final extensions = await _gateway.listExtensions();
      final found = extensions.where((item) => item.id == extensionId);

      if (found.isEmpty) {
        throw ContentFailure.sourceUnavailable(
          operation: ContentOperation.loadSection,
          sourceId: extensionId,
          message: 'This source is no longer installed. Install it again to continue.',
        );
      }

      final source = found.first;

      if (!source.contentKinds.contains(contentKind)) {
        throw ContentFailure.sourceUnavailable(
          operation: ContentOperation.loadSection,
          sourceId: extensionId,
          sourceName: source.name,
          message: 'This source does not support ${contentKind.name}.',
        );
      }

      extension.value = source;
      _buildSections(source);

      final available = feeds;

      if (usesLayout) {
        selectedFeedId.value = gridSection?.feed.id;
        isSearchMode.value = false;
        query.value = '';

        await _loadLayout();
      } else if (initialFeedId != null &&
          available.any((feed) => feed.id == initialFeedId)) {
        await selectFeed(initialFeedId!);
      } else if (available.isNotEmpty) {
        await selectFeed(available.first.id);
      } else if (supportsSearch) {
        selectedFeedId.value = null;
        isSearchMode.value = true;
      } else {
        throw ContentFailure.sourceUnavailable(
          operation: ContentOperation.loadSection,
          sourceId: extensionId,
          sourceName: source.name,
          message: 'This source does not provide a browsing capability.',
        );
      }
    } catch (cause) {
      error.value = ContentFailure.from(
        cause,
        operation: ContentOperation.loadSection,
        sourceId: extensionId,
        sourceName: extension.value?.name,
      );
    }
  }

  Future<void> selectFeed(String feedId) async {
    if (!feeds.any((feed) => feed.id == feedId)) return;

    selectedFeedId.value = feedId;
    isSearchMode.value = false;
    query.value = '';

    await _loadPage(reset: true);
  }

  Future<void> search(String value) async {
    if (!supportsSearch) return;

    query.value = value.trim();

    if (query.value.isEmpty && usesLayout) {
      await _returnToLayout();
      return;
    }

    selectedFeedId.value = null;
    isSearchMode.value = true;

    if (query.value.isEmpty) {
      final available = feeds;

      if (available.isNotEmpty) {
        await selectFeed(available.first.id);
      } else {
        _requestVersion++;
        items.value = [];
        page.value = 1;
        hasNext.value = false;
      }

      return;
    }

    await _loadPage(reset: true);
  }

  Future<void> refresh() {
    if (usesLayout && !isSearchMode.value) return _loadLayout();

    return _loadPage(reset: true);
  }

  /// Tries a failed (or any) layout section again, after the calls already
  /// waiting. The grid keeps its own state and goes through [refresh].
  Future<void> retrySection(SourceSection section) {
    if (section.isGrid) return _loadPage(reset: true);

    final version = _layoutVersion;

    return _enqueue(() => _loadSection(section, version));
  }

  Future<void> loadMore() async {
    if (isLoading.value || isLoadingMore.value || !hasNext.value) {
      return;
    }

    await _loadPage(reset: false);
  }

  void _buildSections(rust.ExtensionInfo source) {
    final previous = sections.value;
    final built = <SourceSection>[];

    if (useLayout && initialFeedId == null) {
      final byId = {for (final feed in feeds) feed.id: feed};

      for (final section in source.layout) {
        final feed = byId[section.feedId];

        // A feed for the other content kind has nothing to show here.
        if (feed == null) continue;

        built.add(
          SourceSection(
            component: section.component,
            feed: feed,
            title: section.title ?? feed.name,
          ),
        );
      }
    }

    sections.value = List.unmodifiable(built);

    for (final old in previous) {
      old.dispose();
    }
  }

  /// Runs [job] after the ones already queued. Calls to one extension wait in
  /// line inside the core, and a call that times out fails the ones behind
  /// it, so the page never has two in flight.
  Future<void> _enqueue(Future<void> Function() job) {
    final run = _queue.then((_) => job());

    _queue = run.catchError((_) {});

    return run;
  }

  /// Loads every section from the top, one call at a time, ending with the
  /// grid. A section that fails shows its own error; the rest carry on.
  Future<void> _loadLayout() {
    final version = ++_layoutVersion;
    final jobs = <Future<void>>[];

    if (gridSection != null) {
      isLoading.value = true;
      error.value = null;
    }

    for (final section in sections.value) {
      if (section.isGrid) {
        jobs.add(
          _enqueue(() async {
            if (version == _layoutVersion) await _loadPage(reset: true);
          }),
        );
      } else {
        jobs.add(_enqueue(() => _loadSection(section, version)));
      }
    }

    return Future.wait(jobs);
  }

  Future<void> _loadSection(SourceSection section, int version) async {
    if (version != _layoutVersion) return;

    section.isLoading.value = true;
    section.error.value = null;

    try {
      final result = await _gateway.fetchFeed(
        extensionId: extensionId,
        feedId: section.feed.id,
        page: 1,
      );

      if (version != _layoutVersion) return;

      section.items.value = List.unmodifiable(result.items);
      section.hasNext.value = result.hasNext;
      section.hasLoaded.value = true;
    } catch (cause) {
      if (version == _layoutVersion) {
        section.error.value = ContentFailure.from(
          cause,
          operation: ContentOperation.loadSection,
          sourceId: extensionId,
          sourceName: extension.value?.name,
        );
      }
    } finally {
      if (version == _layoutVersion) section.isLoading.value = false;
    }
  }

  /// Back from a search to the layout: the sections are still loaded, only
  /// the grid's list was replaced by the results.
  Future<void> _returnToLayout() async {
    isSearchMode.value = false;

    final grid = gridSection;

    selectedFeedId.value = grid?.feed.id;
    _requestVersion++;
    items.value = [];
    page.value = 1;
    hasNext.value = false;
    error.value = null;

    if (grid == null) return;

    isLoading.value = true;

    final version = _layoutVersion;

    await _enqueue(() async {
      if (version == _layoutVersion) await _loadPage(reset: true);
    });
  }

  Future<void> _loadPage({required bool reset}) async {
    final feedId = selectedFeedId.value;
    final searching = isSearchMode.value;

    if (!searching && feedId == null) return;

    if (searching && query.value.isEmpty) {
      return;
    }

    final requestVersion = ++_requestVersion;
    final requestedPage = reset ? 1 : page.value + 1;

    if (reset) {
      isLoading.value = true;
      isLoadingMore.value = false;
      error.value = null;
    } else {
      isLoadingMore.value = true;
    }

    try {
      final result = searching
          ? await _gateway.search(
              extensionId: extensionId,
              query: query.value,
              page: requestedPage,
            )
          : await _gateway.fetchFeed(
              extensionId: extensionId,
              feedId: feedId!,
              page: requestedPage,
            );

      if (requestVersion != _requestVersion) return;

      items.value = reset
          ? List.unmodifiable(result.items)
          : List.unmodifiable([...items.value, ...result.items]);

      page.value = requestedPage;
      hasNext.value = result.hasNext;
    } catch (cause) {
      if (requestVersion == _requestVersion) {
        error.value = ContentFailure.from(
          cause,
          operation: searching
              ? ContentOperation.search
              : ContentOperation.loadSection,
          sourceId: extensionId,
          sourceName: extension.value?.name,
        );
      }
    } finally {
      if (requestVersion == _requestVersion) {
        isLoading.value = false;
        isLoadingMore.value = false;
      }
    }
  }

  void dispose() {
    _requestVersion++;
    _layoutVersion++;

    for (final section in sections.value) {
      section.dispose();
    }

    sections.dispose();

    extension.dispose();
    selectedFeedId.dispose();
    isSearchMode.dispose();
    items.dispose();
    page.dispose();
    hasNext.dispose();
    isLoading.dispose();
    isLoadingMore.dispose();
    error.dispose();
    query.dispose();
  }
}
