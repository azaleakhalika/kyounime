import 'package:kyounime/src/rust/api/types.dart' as rust;
import 'package:signals/signals.dart';

/// One section of a source page layout: the component to draw, the feed it
/// shows, and what has been loaded for it so far.
final class SourceSection {
  SourceSection({
    required this.component,
    required this.feed,
    required this.title,
  });

  final rust.LayoutComponent component;
  final rust.FeedInfo feed;

  /// The layout's title for the section, or the feed's name.
  final String title;

  /// Page 1 of the feed. A grid section is not kept here: the controller's
  /// own list and pagination serve it.
  final Signal<List<rust.ContentSummary>> items = signal([]);
  final Signal<bool> hasNext = signal(false);
  final Signal<bool> isLoading = signal(false);

  /// True once a load has finished, whether or not it found anything.
  final Signal<bool> hasLoaded = signal(false);
  final Signal<Object?> error = signal(null);

  bool get isGrid => component == rust.LayoutComponent.grid;

  void dispose() {
    items.dispose();
    hasNext.dispose();
    isLoading.dispose();
    hasLoaded.dispose();
    error.dispose();
  }
}
