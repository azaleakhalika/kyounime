import 'dart:async';

import 'package:go_router/go_router.dart';
import 'package:kyounime/core/extensions/content_failure.dart';
import 'package:kyounime/features/content/widgets/featured_carousel.dart';
import 'package:kyounime/features/content/widgets/poster_row.dart';
import 'package:kyounime/shared/theme/app_colors.dart';
import 'package:kyounime/shared/widgets/compact_card.dart';
import 'package:kyounime/shared/widgets/content_page_components.dart';
import 'package:kyounime/src/rust/api/types.dart' as rust;
import 'package:material_ui/material_ui.dart';
import 'package:signals/signals_flutter.dart';

import 'content_source_controller.dart';
import 'source_section.dart';

class ContentSourcePage extends StatefulWidget {
  const ContentSourcePage({
    required this.extensionId,
    required this.contentKind,
    this.initialFeedId,
    super.key,
  });

  final String extensionId;
  final rust.ContentKind contentKind;

  /// Opens this feed in the tab view instead of the extension's layout.
  final String? initialFeedId;

  @override
  State<ContentSourcePage> createState() => _ContentSourcePageState();
}

class _ContentSourcePageState extends State<ContentSourcePage> {
  late final ContentSourceController controller;
  late final TextEditingController _queryController;

  @override
  void initState() {
    super.initState();
    controller = ContentSourceController(
      extensionId: widget.extensionId,
      contentKind: widget.contentKind,
      initialFeedId: widget.initialFeedId,
    );
    _queryController = TextEditingController();
    unawaited(controller.initialize());
  }

  @override
  void dispose() {
    _queryController.dispose();
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: SignalBuilder(
          builder: (context) =>
              Text(controller.extension.value?.name ?? 'Source'),
        ),
      ),
      body: RefreshIndicator(
        onRefresh: controller.refresh,
        child: SingleChildScrollView(
          physics: const AlwaysScrollableScrollPhysics(),
          child: Column(
            spacing: 18,
            children: [
              _SearchField(
                controller: controller,
                queryController: _queryController,
              ),
              SignalBuilder(
                builder: (context) {
                  if (controller.error.value != null &&
                      (controller.extension.value == null ||
                          (!controller.usesLayout &&
                              controller.selectedFeedId.value == null &&
                              !controller.isSearchMode.value))) {
                    final failure = controller.error.value;
                    return _ErrorView(
                      message: failure.toString(),
                      onRetry: failure is ContentFailure && !failure.retryable
                          ? null
                          : controller.initialize,
                    );
                  }

                  if (controller.extension.value == null) {
                    return const Padding(
                      padding: EdgeInsets.all(32),
                      child: Center(child: CircularProgressIndicator()),
                    );
                  }

                  return Column(
                    spacing: 18,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (!controller.usesLayout) ...[
                        _CapabilitySelector(
                          controller: controller,
                          queryController: _queryController,
                        ),
                        _ContentResults(
                          controller: controller,
                          contentKind: widget.contentKind,
                        ),
                      ] else if (controller.isSearchMode.value)
                        _ContentResults(
                          controller: controller,
                          contentKind: widget.contentKind,
                        )
                      else
                        _LayoutSections(
                          controller: controller,
                          contentKind: widget.contentKind,
                        ),
                    ],
                  );
                },
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SearchField extends StatelessWidget {
  const _SearchField({required this.controller, required this.queryController});

  final ContentSourceController controller;
  final TextEditingController queryController;

  @override
  Widget build(BuildContext context) {
    return SignalBuilder(
      builder: (context) {
        final hasQuery = controller.query.value.isNotEmpty;
        return Padding(
          padding: const EdgeInsets.fromLTRB(12, 8, 12, 4),
          child: Row(
            children: [
              Expanded(
                child: TextField(
                  enabled: controller.supportsSearch,
                  controller: queryController,
                  textInputAction: TextInputAction.search,
                  onSubmitted: controller.search,
                  decoration: InputDecoration(
                    hintText: controller.supportsSearch
                        ? 'Search ${controller.extension.value?.name ?? 'source'}...'
                        : 'Search unavailable for this source',
                    prefixIcon: const Icon(Icons.search),
                    suffixIcon: hasQuery
                        ? IconButton(
                            tooltip: 'Clear search',
                            onPressed: () {
                              queryController.clear();
                              controller.search('');
                            },
                            icon: const Icon(Icons.close),
                          )
                        : null,
                    isDense: true,
                    filled: true,
                    fillColor: AppColors.mantle,
                    border: const OutlineInputBorder(
                      borderRadius: BorderRadius.all(Radius.circular(10)),
                      borderSide: BorderSide.none,
                    ),
                    enabledBorder: const OutlineInputBorder(
                      borderRadius: BorderRadius.all(Radius.circular(10)),
                      borderSide: BorderSide.none,
                    ),
                    focusedBorder: OutlineInputBorder(
                      borderRadius: const BorderRadius.all(Radius.circular(10)),
                      borderSide: BorderSide(
                        color: Theme.of(context).colorScheme.primary,
                      ),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              IconButton.filledTonal(
                tooltip: 'Search',
                onPressed: controller.supportsSearch
                    ? () => controller.search(queryController.text)
                    : null,
                icon: const Icon(Icons.arrow_forward),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _CapabilitySelector extends StatelessWidget {
  const _CapabilitySelector({
    required this.controller,
    required this.queryController,
  });

  final ContentSourceController controller;
  final TextEditingController queryController;

  @override
  Widget build(BuildContext context) {
    return SignalBuilder(
      builder: (context) {
        final feeds = controller.feeds;
        if (feeds.isEmpty) return const SizedBox.shrink();

        return SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: AppColors.mantle,
              border: Border.all(color: AppColors.surface0),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Padding(
              padding: const EdgeInsets.all(4),
              child: Row(
                spacing: 4,
                children: [
                  for (final feed in feeds)
                    _CapabilityTab(
                      label: feed.name,
                      icon: _feedIcon(feed),
                      selected: controller.selectedFeedId.value == feed.id,
                      onTap: () {
                        queryController.clear();
                        controller.selectFeed(feed.id);
                      },
                    ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  /// Standard feeds keep their icons; any other feed gets a generic one.
  IconData _feedIcon(rust.FeedInfo feed) => switch (feed.id) {
    'ongoing' when feed.standard => Icons.play_circle_outline_rounded,
    'trending' when feed.standard => Icons.trending_up_rounded,
    'complete' when feed.standard => Icons.check_circle_outline_rounded,
    'upcoming' when feed.standard => Icons.event_available_outlined,
    _ => Icons.category_outlined,
  };
}

class _CapabilityTab extends StatelessWidget {
  const _CapabilityTab({
    required this.label,
    required this.icon,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final IconData icon;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final foreground = selected ? AppColors.text : AppColors.subtext0;

    return AnimatedContainer(
      duration: const Duration(milliseconds: 160),
      curve: Curves.easeOut,
      decoration: BoxDecoration(
        color: selected ? AppColors.surface0 : Colors.transparent,
        border: Border.all(
          color: selected ? AppColors.surface1 : Colors.transparent,
        ),
        borderRadius: BorderRadius.circular(9),
      ),
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(9),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 7,
              children: [
                Icon(
                  icon,
                  size: 17,
                  color: selected ? AppColors.mauve : AppColors.overlay1,
                ),
                Text(
                  label,
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                    color: foreground,
                    fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _ContentResults extends StatelessWidget {
  const _ContentResults({
    required this.controller,
    required this.contentKind,
    this.title,
  });

  final ContentSourceController controller;
  final rust.ContentKind contentKind;

  /// Replaces the selected feed's name above the list. The grid section of a
  /// layout uses it for the layout's own title.
  final String? title;

  @override
  Widget build(BuildContext context) {
    return SignalBuilder(
      builder: (context) {
        final items = controller.items.value;
        final isSearching =
            controller.isSearchMode.value && controller.query.value.isNotEmpty;
        final isSearchIdle =
            controller.isSearchMode.value && controller.query.value.isEmpty;
        final heading = isSearching
            ? 'Search results'
            : isSearchIdle
            ? ''
            : title ?? controller.selectedFeed?.name ?? '';

        return Padding(
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 14,
            children: [
              if (heading.isNotEmpty)
                Text(
                  heading,
                  style: Theme.of(context).textTheme.titleMedium
                      ?.copyWith(fontWeight: FontWeight.w700),
                ),
              if (controller.isLoading.value && items.isEmpty)
                _LoadingGrid()
              else if (items.isEmpty && controller.error.value != null)
                ContentEmptyState(
                  icon: Icons.cloud_off_outlined,
                  title: 'Unable to load content',
                  message: controller.error.value is ContentFailure
                      ? (controller.error.value! as ContentFailure).message
                      : 'Unable to load content from this source.',
                  actionLabel:
                      controller.error.value is ContentFailure &&
                          !(controller.error.value! as ContentFailure).retryable
                      ? null
                      : 'Try again',
                  onAction:
                      controller.error.value is ContentFailure &&
                          !(controller.error.value! as ContentFailure).retryable
                      ? null
                      : controller.refresh,
                )
              else if (isSearchIdle)
                const ContentEmptyState(
                  icon: Icons.search_rounded,
                  title: 'Search this source',
                  message:
                      'Enter a keyword above to find content from this source.',
                )
              else if (items.isEmpty)
                ContentEmptyState(
                  icon: Icons.movie_filter_outlined,
                  title: isSearching
                      ? 'No results found'
                      : 'No content available',
                  message: isSearching
                      ? 'Try another keyword.'
                      : 'This source has no content in this section right now.',
                  actionLabel: 'Retry',
                  onAction: controller.refresh,
                )
              else ...[
                LayoutBuilder(
                  builder: (context, constraints) {
                    final columns = (constraints.maxWidth / 142)
                        .floor()
                        .clamp(2, 6)
                        .toInt();
                    return GridView.builder(
                      shrinkWrap: true,
                      physics: const NeverScrollableScrollPhysics(),
                      itemCount: items.length,
                      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                        crossAxisCount: columns,
                        mainAxisSpacing: 12,
                        crossAxisSpacing: 10,
                        childAspectRatio: 130 / 190,
                      ),
                      itemBuilder: (context, index) {
                        final item = items[index];
                        return CompactCard(
                          content: item,
                          extensionId: controller.extensionId,
                          onTap: () => context.pushNamed(
                            'content-details',
                            pathParameters: {
                              'extensionId': controller.extensionId,
                              'contentId': item.id,
                            },
                            queryParameters: {'kind': contentKind.name},
                          ),
                        );
                      },
                    );
                  },
                ),
                if (controller.hasNext.value ||
                    controller.isLoadingMore.value ||
                    controller.error.value != null)
                  Center(
                    child: OutlinedButton.icon(
                      onPressed: controller.isLoadingMore.value
                          ? null
                          : controller.loadMore,
                      icon: controller.isLoadingMore.value
                          ? const SizedBox.square(
                              dimension: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.expand_more),
                      label: Text(
                        controller.isLoadingMore.value
                            ? 'Loading...'
                            : controller.error.value == null
                            ? 'Load more'
                            : 'Retry',
                      ),
                    ),
                  ),
              ],
            ],
          ),
        );
      },
    );
  }
}

/// The extension's layout: its sections from the top, each loading and
/// failing on its own.
class _LayoutSections extends StatelessWidget {
  const _LayoutSections({required this.controller, required this.contentKind});

  final ContentSourceController controller;
  final rust.ContentKind contentKind;

  @override
  Widget build(BuildContext context) {
    return SignalBuilder(
      builder: (context) {
        final sections = controller.sections.value;

        // One empty state instead of a page of hidden sections.
        final settled = sections.every(
          (section) => section.isGrid
              ? !controller.isLoading.value
              : section.hasLoaded.value || section.error.value != null,
        );
        final nothing = sections.every(
          (section) => section.isGrid
              ? controller.items.value.isEmpty &&
                    controller.error.value == null
              : section.items.value.isEmpty && section.error.value == null,
        );

        if (settled && nothing) {
          return ContentEmptyState(
            icon: Icons.movie_filter_outlined,
            title: 'No content available',
            message: 'This source has no content to show right now.',
            actionLabel: 'Retry',
            onAction: controller.refresh,
          );
        }

        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 18,
          children: [
            for (final section in sections)
              if (section.isGrid)
                _ContentResults(
                  controller: controller,
                  contentKind: contentKind,
                  title: section.title,
                )
              else
                _SectionView(
                  controller: controller,
                  section: section,
                  contentKind: contentKind,
                ),
          ],
        );
      },
    );
  }
}

/// A carousel or horizontal section: page 1 of one feed.
class _SectionView extends StatelessWidget {
  const _SectionView({
    required this.controller,
    required this.section,
    required this.contentKind,
  });

  /// Titles shown in the row or carousel; the rest are behind "See all".
  static const _previewLimit = 12;

  final ContentSourceController controller;
  final SourceSection section;
  final rust.ContentKind contentKind;

  void _openDetails(BuildContext context, String contentId) {
    context.pushNamed(
      'content-details',
      pathParameters: {
        'extensionId': controller.extensionId,
        'contentId': contentId,
      },
      queryParameters: {'kind': contentKind.name},
    );
  }

  @override
  Widget build(BuildContext context) {
    return SignalBuilder(
      builder: (context) {
        final items = section.items.value;
        final error = section.error.value;
        final loading =
            section.isLoading.value ||
            (!section.hasLoaded.value && error == null);

        // Nothing to show: hide the section rather than draw an empty box.
        if (!loading && error == null && items.isEmpty) {
          return const SizedBox.shrink();
        }

        final shown = items.take(_previewLimit).toList();
        final seeAll = section.hasNext.value || items.length > _previewLimit;
        final isCarousel = section.component == rust.LayoutComponent.carousel;

        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      section.title,
                      style: const TextStyle(
                        fontWeight: FontWeight.w700,
                        fontSize: 18,
                      ),
                    ),
                  ),
                  if (seeAll && !loading && error == null)
                    TextButton(
                      onPressed: () => context.pushNamed(
                        'content-source',
                        pathParameters: {'extensionId': controller.extensionId},
                        queryParameters: {
                          'kind': contentKind.name,
                          'feed': section.feed.id,
                        },
                      ),
                      child: const Text('See all'),
                    ),
                ],
              ),
            ),
            if (loading)
              isCarousel
                  ? const FeaturedCarouselSkeleton()
                  : const PosterRowSkeleton()
            else if (error != null)
              ContentEmptyState(
                icon: Icons.cloud_off_outlined,
                title: 'Unable to load ${section.title}',
                message: error is ContentFailure
                    ? error.message
                    : 'Something went wrong while loading this section.',
                actionLabel: error is ContentFailure && !error.retryable
                    ? null
                    : 'Try again',
                onAction: error is ContentFailure && !error.retryable
                    ? null
                    : () => controller.retrySection(section),
              )
            else if (isCarousel)
              FeaturedCarousel(
                children: [
                  for (var index = 0; index < shown.length; index++)
                    FeaturedCard(
                      title: shown[index].title,
                      extensionId: controller.extensionId,
                      imageUrl: shown[index].banner ?? shown[index].poster,
                      section: section.feed.standard
                          ? section.feed.id
                          : section.title,
                      index: index + 1,
                      sourceName:
                          controller.extension.value?.name ??
                          controller.extensionId,
                      onTap: () => _openDetails(context, shown[index].id),
                    ),
                ],
              )
            else
              PosterRow(
                itemCount: shown.length,
                itemBuilder: (context, index) => CompactCard(
                  content: shown[index],
                  extensionId: controller.extensionId,
                  onTap: () => _openDetails(context, shown[index].id),
                ),
              ),
          ],
        );
      },
    );
  }
}

class _LoadingGrid extends StatelessWidget {
  const _LoadingGrid();

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = (constraints.maxWidth / 142)
            .floor()
            .clamp(2, 6)
            .toInt();
        return GridView.builder(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          itemCount: columns * 2,
          gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: columns,
            mainAxisSpacing: 12,
            crossAxisSpacing: 10,
            childAspectRatio: 130 / 190,
          ),
          itemBuilder: (context, index) => const CompactCardSkeleton(),
        );
      },
    );
  }
}

class _ErrorView extends StatelessWidget {
  const _ErrorView({required this.message, required this.onRetry});

  final String message;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) => ContentEmptyState(
    icon: Icons.extension_off_outlined,
    title: 'Unable to open source',
    message: message,
    actionLabel: onRetry == null ? null : 'Retry',
    onAction: onRetry,
  );
}
