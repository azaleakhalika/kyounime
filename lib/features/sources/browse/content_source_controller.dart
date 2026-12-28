import 'package:kyounime/core/extensions/content_failure.dart';
import 'package:kyounime/core/extensions/extension_service.dart';
import 'package:kyounime/src/rust/api/types.dart' as rust;
import 'package:signals/signals.dart';

import 'package:kyounime/features/content/data/content_gateway.dart';

/// State for browsing one installed extension as a content source.
final class ContentSourceController {
  ContentSourceController({
    required this.extensionId,
    required this.contentKind,
    ContentGateway? gateway,
  }) : _gateway =
           gateway ?? ExtensionServiceContentGateway(ExtensionService.instance);

  final String extensionId;
  final rust.ContentKind contentKind;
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

  int _requestVersion = 0;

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

      final available = feeds;

      if (available.isNotEmpty) {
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

  Future<void> refresh() => _loadPage(reset: true);

  Future<void> loadMore() async {
    if (isLoading.value || isLoadingMore.value || !hasNext.value) {
      return;
    }

    await _loadPage(reset: false);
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
