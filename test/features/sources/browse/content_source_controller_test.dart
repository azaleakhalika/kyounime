import 'package:flutter_test/flutter_test.dart';
import 'package:kyounime/core/extensions/content_failure.dart';
import 'package:kyounime/features/content/data/content_gateway.dart';
import 'package:kyounime/features/sources/browse/content_source_controller.dart';
import 'package:kyounime/src/rust/api/types.dart' as rust;

import '../../../support/feed_fixtures.dart';

void main() {
  group('ContentSourceController', () {
    late _FakeGateway gateway;
    late ContentSourceController controller;

    setUp(() {
      gateway = _FakeGateway();
      controller = ContentSourceController(
        extensionId: 'alpha',
        gateway: gateway,
        contentKind: rust.ContentKind.anime,
      );
    });

    test('loads manga content through the same source controller', () async {
      gateway.installed = [
        _extension(contentKinds: const [rust.ContentKind.manga]),
      ];
      controller.dispose();
      controller = ContentSourceController(
        extensionId: 'alpha',
        gateway: gateway,
        contentKind: rust.ContentKind.manga,
      );

      await controller.initialize();

      expect(controller.extension.value?.id, 'alpha');
      expect(gateway.requestedFeeds, ['ongoing']);
      expect(controller.items.value.map((item) => item.id), ['ongoing-1']);
    });

    test('shows only the feeds that list the requested content kind', () async {
      gateway.installed = [
        _extension(
          contentKinds: const [rust.ContentKind.anime, rust.ContentKind.manga],
          feeds: const [
            rust.FeedInfo(
              id: 'chapters',
              name: 'Bab baru',
              standard: false,
              contentKinds: [rust.ContentKind.manga],
            ),
          ],
        ),
      ];

      await controller.initialize();

      expect(controller.feeds.map((feed) => feed.id), ['ongoing', 'trending']);

      controller.dispose();
      controller = ContentSourceController(
        extensionId: 'alpha',
        gateway: gateway,
        contentKind: rust.ContentKind.manga,
      );
      await controller.initialize();

      expect(controller.feeds.map((feed) => feed.id), [
        'ongoing',
        'trending',
        'chapters',
      ]);
    });

    test('loads the first feed', () async {
      await controller.initialize();

      expect(controller.extension.value?.id, 'alpha');
      expect(controller.selectedFeedId.value, 'ongoing');
      expect(controller.selectedFeed?.name, 'Ongoing');
      expect(controller.isSearchMode.value, isFalse);
      expect(controller.items.value.map((item) => item.id), ['ongoing-1']);
      expect(gateway.ongoingPages, [1]);
    });

    test('lists declared feeds and loads them', () async {
      gateway.installed = [
        _extension(
          feeds: const [
            rust.FeedInfo(
              id: 'popular',
              name: 'Terpopuler',
              standard: false,
              contentKinds: [rust.ContentKind.anime],
            ),
          ],
        ),
      ];

      await controller.initialize();

      expect(controller.feeds.map((feed) => feed.id), [
        'ongoing',
        'trending',
        'popular',
      ]);

      await controller.selectFeed('popular');

      expect(controller.selectedFeed?.name, 'Terpopuler');
      expect(gateway.requestedFeeds.last, 'popular');
      expect(controller.items.value.map((item) => item.id), ['popular-1']);

      await controller.loadMore();

      expect(gateway.popularPages, [1, 2]);
      expect(controller.items.value.map((item) => item.id), [
        'popular-1',
        'popular-2',
      ]);
    });

    test('ignores a feed the source does not offer', () async {
      await controller.initialize();
      await controller.selectFeed('secret');

      expect(controller.selectedFeedId.value, 'ongoing');
      expect(gateway.requestedFeeds, ['ongoing']);
    });

    test('switches to trending and resets pagination', () async {
      await controller.initialize();
      await controller.loadMore();
      await controller.selectFeed('trending');

      expect(controller.selectedFeedId.value, 'trending');
      expect(gateway.trendingPages, [1]);
      expect(controller.page.value, 1);
      expect(controller.items.value.map((item) => item.id), ['trending-1']);
    });

    test('searches with trimmed query and paginates', () async {
      await controller.initialize();
      await controller.search('  frieren  ');

      expect(controller.selectedFeedId.value, isNull);
      expect(controller.isSearchMode.value, isTrue);
      expect(gateway.searchQueries, ['frieren']);
      expect(gateway.searchPages, [1]);

      await controller.loadMore();

      expect(gateway.searchPages, [1, 2]);
      expect(controller.items.value.map((item) => item.id), [
        'search-1',
        'search-2',
      ]);
    });

    test('does not search when extension lacks search capability', () async {
      gateway.installed = [
        _extension(capabilities: const [rust.CapabilityKind.ongoing]),
      ];

      await controller.initialize();
      await controller.search('test');

      expect(gateway.searchQueries, isEmpty);
      expect(controller.selectedFeedId.value, 'ongoing');
      expect(controller.isSearchMode.value, isFalse);
    });

    test('reports missing extension', () async {
      gateway.installed = [];

      await controller.initialize();

      expect(controller.error.value, isA<ContentFailure>());
      expect(
        (controller.error.value! as ContentFailure).category,
        ContentFailureCategory.extension,
      );
    });

    test('captures listing errors and clears loading state', () async {
      gateway.ongoingError = StateError('Source failed');

      await controller.initialize();

      expect(controller.error.value, isA<ContentFailure>());
      expect(controller.isLoading.value, isFalse);
    });
  });
}

rust.ExtensionInfo _extension({
  List<rust.ContentKind> contentKinds = const [rust.ContentKind.anime],
  List<rust.CapabilityKind> capabilities = const [
    rust.CapabilityKind.ongoing,
    rust.CapabilityKind.trending,
    rust.CapabilityKind.search,
  ],
  List<rust.FeedInfo> feeds = const [],
}) => rust.ExtensionInfo(
  id: 'alpha',
  name: 'Alpha',
  version: '1.0.0',
  contentKinds: contentKinds,
  capabilities: capabilities,
  allowedOrigins: const [],
  feeds: [...standardFeedsFor(capabilities, contentKinds), ...feeds],
  layout: const [],
);

rust.ContentSummary _summary(String id) =>
    rust.ContentSummary(id: id, title: id);

rust.ContentPage _page(String id, {bool hasNext = false}) =>
    rust.ContentPage(items: [_summary(id)], hasNext: hasNext);

final class _FakeGateway implements ContentGateway {
  List<rust.ExtensionInfo> installed = [_extension()];
  final List<int> ongoingPages = [];
  final List<String> requestedFeeds = [];
  final List<int> trendingPages = [];
  final List<int> popularPages = [];
  final List<int> searchPages = [];
  final List<String> searchQueries = [];
  Object? ongoingError;

  @override
  Future<List<rust.ExtensionInfo>> listExtensions() async => installed;

  @override
  Future<rust.ContentPage> fetchFeed({
    required String extensionId,
    required String feedId,
    int page = 1,
  }) async {
    requestedFeeds.add(feedId);

    switch (feedId) {
      case 'ongoing':
        ongoingPages.add(page);

        if (ongoingError != null) {
          throw ongoingError!;
        }

        return _page('ongoing-$page', hasNext: page == 1);

      case 'trending':
        trendingPages.add(page);
        return _page('trending-$page', hasNext: page == 1);

      case 'popular':
        popularPages.add(page);
        return _page('popular-$page', hasNext: page == 1);

      default:
        return const rust.ContentPage(items: [], hasNext: false);
    }
  }

  @override
  Future<rust.ContentPage> search({
    required String extensionId,
    required String query,
    required int page,
  }) async {
    searchQueries.add(query);
    searchPages.add(page);
    return _page('search-$page', hasNext: page == 1);
  }

  @override
  Future<rust.ContentDetails> fetchDetails({
    required String extensionId,
    required String contentId,
  }) async => rust.ContentDetails(
    id: contentId,
    title: contentId,
    genres: const [],
    episodes: const [],
  );
}
