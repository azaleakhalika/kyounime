import 'package:kyounime/shared/widgets/compact_card.dart';
import 'package:material_ui/material_ui.dart';

/// A row of poster cards that scrolls sideways.
///
/// Used by the sections of the Anime and Manga pages and by the `horizontal`
/// component of a source page layout, so they look the same.
class PosterRow extends StatelessWidget {
  const PosterRow({
    super.key,
    required this.itemCount,
    required this.itemBuilder,
  });

  static const double height = 186;

  final int itemCount;
  final Widget Function(BuildContext context, int index) itemBuilder;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: height,
      child: ListView.separated(
        padding: const EdgeInsets.symmetric(horizontal: 12),
        scrollDirection: Axis.horizontal,
        itemCount: itemCount,
        separatorBuilder: (_, _) => const SizedBox(width: 12),
        itemBuilder: itemBuilder,
      ),
    );
  }
}

/// Placeholder with the dimensions of [PosterRow].
class PosterRowSkeleton extends StatelessWidget {
  const PosterRowSkeleton({super.key});

  @override
  Widget build(BuildContext context) {
    return PosterRow(
      itemCount: 4,
      itemBuilder: (_, _) => const CompactCardSkeleton(),
    );
  }
}
