import 'package:kyounime/src/rust/api/types.dart' as rust;

/// The feeds the core lists for an extension that declares [capabilities]:
/// one per listing capability, in the order a source page shows them.
///
/// Tests that build an `ExtensionInfo` by hand use this so its `feeds` agree
/// with its `capabilities`, as they do for a real extension.
List<rust.FeedInfo> standardFeedsFor(
  List<rust.CapabilityKind> capabilities,
  List<rust.ContentKind> contentKinds,
) => [
  for (final (capability, name) in const [
    (rust.CapabilityKind.ongoing, 'Ongoing'),
    (rust.CapabilityKind.trending, 'Trending'),
    (rust.CapabilityKind.complete, 'Complete'),
    (rust.CapabilityKind.upcoming, 'Upcoming'),
  ])
    if (capabilities.contains(capability))
      rust.FeedInfo(
        id: capability.name,
        name: name,
        standard: true,
        contentKinds: contentKinds,
      ),
];
