import 'package:kyounime/core/extensions/extension_service.dart';
import 'package:kyounime/src/rust/api/types.dart' as rust;

/// Feature-facing boundary for querying installed content sources.
abstract interface class ContentGateway {
  Future<List<rust.ExtensionInfo>> listExtensions();

  /// One page of one feed of an extension (`ExtensionInfo.feeds`).
  Future<rust.ContentPage> fetchFeed({
    required String extensionId,
    required String feedId,
    int page = 1,
  });

  Future<rust.ContentPage> search({
    required String extensionId,
    required String query,
    required int page,
  });

  Future<rust.ContentDetails> fetchDetails({
    required String extensionId,
    required String contentId,
  });
}

/// Optional extension for gateways that can expose source-defined genres.
abstract interface class GenreContentGateway {
  Future<List<rust.Genre>> fetchGenres({
    required String extensionId,
    required rust.ContentKind contentKind,
  });

  Future<rust.ContentPage> searchByGenre({
    required String extensionId,
    required String genreId,
    required rust.ContentKind contentKind,
    required int page,
  });
}

/// Keeps generated FRB calls behind the core service boundary.
final class ExtensionServiceContentGateway
    implements ContentGateway, GenreContentGateway {
  const ExtensionServiceContentGateway(this.service);

  final ExtensionService service;

  @override
  Future<rust.ContentPage> fetchFeed({
    required String extensionId,
    required String feedId,
    int page = 1,
  }) => service.fetchFeed(extensionId: extensionId, feedId: feedId, page: page);

  @override
  Future<List<rust.ExtensionInfo>> listExtensions() async {
    await service.initialize();
    return service.listExtensions();
  }

  @override
  Future<rust.ContentPage> search({
    required String extensionId,
    required String query,
    required int page,
  }) => service.searchExtension(
    extensionId: extensionId,
    query: query,
    page: page,
  );

  @override
  Future<List<rust.Genre>> fetchGenres({
    required String extensionId,
    required rust.ContentKind contentKind,
  }) => service.fetchGenres(extensionId: extensionId, contentKind: contentKind);

  @override
  Future<rust.ContentPage> searchByGenre({
    required String extensionId,
    required String genreId,
    required rust.ContentKind contentKind,
    required int page,
  }) => service.searchByGenre(
    extensionId: extensionId,
    genreId: genreId,
    contentKind: contentKind,
    page: page,
  );

  @override
  Future<rust.ContentDetails> fetchDetails({
    required String extensionId,
    required String contentId,
  }) => service.fetchDetails(extensionId: extensionId, contentId: contentId);
}
