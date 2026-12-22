# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Registry::with_max_gap(Duration)`: an opt-in limit on how far apart two
  neighbouring samples of a dynamic frame may be for a lookup to interpolate
  between them. `Registry::with_max_gap_for(child, Duration)` sets another
  limit for one child frame, which wins over the registry's. Both take and
  return the registry, to follow its constructor. There is no built-in
  limit: without either call every gap is interpolated, as before.
- `LookupError::GapExceeded { frame, requested, before, after, max_gap }`:
  the error of `lookup` and `lookup_across` for an instant inside a longer
  gap. Stored instants are always served.

### Changed

- `Registry::latest_common_time` steps back past gaps longer than the limit,
  to the newest instant every edge serves. Without limits its answer is
  unchanged.
- The `Display` text of `LookupError::NoCommonTime` is reworded to cover that
  case.

## [3.0.0] - 2026-11-19

3.0 is a breaking redesign of the API, the errors, the time type and the
serde layout. Every 2.x program needs changes, and some behaviour changes
without a compile error; those entries are marked **Silent**. See
[MIGRATION.md](MIGRATION.md) for the replacement of each item.

### Added

- `Rotation`: a unit quaternion with private components. Every value is
  finite and has a squared norm within `8 * f64::EPSILON` of 1.
  `Rotation::from_wxyz(w, x, y, z)` is fallible, `Rotation::IDENTITY` is
  the identity, `w()`, `x()`, `y()` and `z()` read the components, and
  `rotate(v)` rotates a `Vector3`.
- `Transform::compose(&self, &Self)`: composition by reference, returning
  `Result`.
- `CrossTimeTransform`: the result of `Registry::lookup_across`, with
  `target()`, `target_time()`, `source()`, `source_time()`,
  `translation()` and `rotation()`. It cannot be inserted, composed or
  serialized.
- `Timestamp::MAX`, `Timestamp::checked_add(Duration)`,
  `Timestamp::checked_sub(Duration)` and
  `Timestamp::checked_duration_since(earlier)`, each returning `Option`.
  `checked_duration_since` returns `None` iff `earlier` is later than the
  receiver.
- `Display` for `Timestamp`: sign-magnitude decimal seconds with nine
  fractional digits, `-0.500000000` for half a second before the epoch.
  `Hash` for `Timestamp` and `Stamp`.
- `InsertError`, `BatchError` and `LookupError`, and the reshaped
  `TransformError` (see Changed). `BatchError { index, error }` carries the
  zero-based slice index of the rejected batch member and its
  `InsertError`, which `source()` also returns.
- `InsertError::Expired { frame, stamp, newest }`: the error for a dynamic
  sample older than its frame's retention window (see Changed).
- `LookupError::NoData { frame }` and
  `LookupError::OutOfRange { frame, requested, earliest, latest }`,
  replacing the two shapes of `NotFoundAt`'s `covered: Option`.
- `Registry::unbounded()`: the explicit constructor for a registry without
  a retention window.
- The `Transform` rustdoc carries the recipe for applying a transform to a
  point, and the `Timestamp` rustdoc a checked conversion to and from a
  `(i32 seconds, u32 nanoseconds)` stamp, negative seconds included.

### Changed

API, reported by the compiler:

- The crate root is flat. `transforms::geometry`, `transforms::time` and
  `transforms::errors` no longer exist; every public item is imported from
  `transforms`.
- No public type has a time type parameter. `Registry<T>`, `Transform<T>`,
  `Stamp<T>` and `RegistryError<T>` become `Registry`, `Transform`, `Stamp`
  and the new error types, all on `Timestamp`.
- `Timestamp` holds signed `i64` nanoseconds from an epoch the caller
  chooses, about 292 years either side of it. `from_nanos` takes `i64` and
  `as_nanos` returns `i64`. Negative instants are ordinary.
- `Transform::new(target, source, translation, rotation, stamp)` takes a
  `Rotation`. The frame arguments keep their positions: `target` is what
  2.x called `parent`, `source` what it called `child`. The accessors are
  renamed: `parent()` to `target()`, `child()` to `source()`, `timestamp()`
  to `stamp()`. `rotation()` returns a `Rotation`.
- `Quaternion` is replaced by `Rotation`: `Quaternion::identity()` becomes
  `Rotation::IDENTITY`, `rotate_vector` becomes `rotate`, the public
  fields become the accessors `w()`, `x()`, `y()`, `z()`, and `from_wxyz`
  returns `Result<Rotation, TransformError>`.
- `Transform * Transform` is replaced by `a.compose(&b)`, which borrows
  both operands. `Transform::inverse` keeps its name.
- `Registry` methods are renamed: `add_transform` to `insert`,
  `add_transforms` to `insert_all`, `get_transform` to `lookup`,
  `get_transform_at` to `lookup_across`, `reparent_frame` to `reparent`,
  `remove_transforms_before` to `remove_samples_through` (with a changed
  cutoff, below). `remove_frame` and `latest_common_time` keep their names.
- `Registry::insert` and `Registry::reparent` borrow the transform
  (`&Transform`), so a rejected one stays with the caller.
  `Registry::insert_all` takes a slice (`&[Transform]`) instead of an
  `IntoIterator`.
- `Registry::lookup_across` returns a `CrossTimeTransform` instead of a
  `Transform` stamped with the target time.
- `Registry::latest_common_time` returns `Result<Stamp, LookupError>`.
- `Registry::new()` and `Default` are replaced by `Registry::unbounded()`.
  `Registry::with_max_age` keeps its name.
- Errors are split by operation family. `RegistryError<T>` is replaced by
  `InsertError` (from `insert`, `reparent`, and inside `BatchError` from
  `insert_all`) and `LookupError` (from `lookup`, `lookup_across` and
  `latest_common_time`). `TransformError` covers construction, `compose`
  and `inverse` only. No error wraps another, except `BatchError`. All
  variants with a payload are struct variants marked `#[non_exhaustive]`,
  so patterns need `..`. Time payloads are `Timestamp`, where 2.x
  `TransformError` carried lossy `f64` seconds. Renamed and reshaped
  variants:
  - `RegistryError::SelfReferentialFrame` to
    `InsertError::SelfEdge { frame }`.
  - `RegistryError::ReparentingNotSupported { current_parent }` to
    `InsertError::ParentMismatch { frame, pinned, offered }`.
  - `RegistryError::CycleDetected` to
    `InsertError::Cycle { child, parent }`.
  - `RegistryError::StaticDynamicConflict` to
    `InsertError::KindMismatch { frame, incoming }`, where `incoming` is
    the rejected transform's stamp.
  - `RegistryError::NoParentToReplace(frame)` to
    `InsertError::NoParent { frame }`.
  - `RegistryError::ParentUnchanged(frame)` to
    `InsertError::ParentUnchanged { frame, parent }`.
  - `RegistryError::UnknownFrame(frame)` to
    `LookupError::UnknownFrame { frame }` from queries and
    `InsertError::UnknownFrame { frame }` from `reparent`.
  - `RegistryError::Disconnected { target_frame, source_frame }` to
    `LookupError::Disconnected { a, b }`. From `lookup` and
    `latest_common_time`, `a` is the target and `b` the source. From
    `lookup_across`, `a` is the endpoint whose leg does not connect and
    `b` is the fixed frame.
  - `RegistryError::NotFoundAt { covered: None, .. }` to
    `LookupError::NoData { frame }`, and `covered: Some((start, end))` to
    `LookupError::OutOfRange { frame, requested, earliest, latest }`.
  - `RegistryError::NoCommonTime { covered: None, .. }` to
    `LookupError::NoData { frame }`, and `covered: Some(..)` to
    `LookupError::NoCommonTime { frame, earliest, latest, latest_possible }`,
    where `latest_possible` is the oldest of the newest samples of the
    chain's dynamic edges.
  - `NotFoundAt`, `NoCommonTime` and `Disconnected` no longer echo the
    query's `target_frame` and `source_frame`.
  - `RegistryError::NonFiniteValues` and `TransformError::NonFiniteValues`
    to `TransformError::NonFinite` and `LookupError::NonFinite`.
  - `NonUnitRotation(f64)` to `TransformError::NonUnitRotation { norm }`
    and `LookupError::NonUnitRotation { norm }`.
  - `RegistryError::EmptyFrameName` to `TransformError::EmptyFrameName`,
    reported by `Transform::new` and by decoding.
  - `TransformError::IncompatibleFrames { expected, found }` to
    `TransformError::FrameMismatch { expected, found }`.
  - `TransformError::TimestampMismatch { lhs: f64, rhs: f64 }` to
    `TransformError::StampMismatch { lhs: Timestamp, rhs: Timestamp }`.
- Features: `serde` is the only feature, and there is no default feature.
  The crate is `#![no_std]` with `alloc` in every build.
- Runtime dependencies are `thiserror`, `hashbrown`, `libm` and the
  optional `serde`. `approx` is a dev-dependency only.

Behaviour:

- **Silent.** Under `Registry::with_max_age`, an insert of a dynamic sample
  strictly older than its frame's newest stamp minus `max_age` fails with
  `InsertError::Expired { frame, stamp, newest }` and stores nothing. 2.x
  returned `Ok(())` and evicted the sample in the same call. A sample
  exactly on the boundary is accepted. Where the subtraction is not
  representable, nothing is rejected. A drained frame and a `reparent` seed
  have no newest stamp to expire against, and `Registry::unbounded` never
  reports it. The stored state after an accepted insert is unchanged.
- **Silent.** One expired member fails the whole `insert_all` batch, so a
  late sample for one frame rejects fresh samples for every other frame in
  the same batch. 2.x stored the rest. Each member is measured against its
  frame's newest stamp at its turn, earlier members of the batch included.
- **Silent.** `Registry::remove_samples_through(cutoff)` removes every
  dynamic sample at or before `cutoff`. 2.x `remove_transforms_before`
  kept the sample at the cutoff. A frame's newest sample is now always
  removable, and `Timestamp::MAX` clears all dynamic history.
- **Silent.** A lookup between two known frames that no chain connects
  reports `LookupError::Disconnected` whatever the frames hold. 2.x could
  report `NotFoundAt` for an edge met on the way to a root.
- **Silent.** Lookup causes are diagnosed in one order in `lookup` and
  `lookup_across`: an unknown name, then disconnected frames, then
  coverage (`NoData`, `OutOfRange`), then a numerical failure. A coverage
  failure on any edge of the chain is reported in preference to a
  numerical failure. In `lookup_across` both legs are checked at each step,
  the target's leg first.
- **Silent.** A name is known only while a stored edge names it as child or
  parent, and every name in a query must be known. `lookup` and
  `latest_common_time` with two equal names the registry does not know,
  and `lookup_across` with such names, return `LookupError::UnknownFrame`.
  2.x returned the identity, respectively `Stamp::Static`. An empty
  registry answers every query with `UnknownFrame`. `remove_frame` and
  `reparent` make a parent unknown when no other edge names it.
- **Silent.** Unknown names are reported in the order target, source,
  fixed, and the first unknown one is named. 2.x `get_transform_at`
  resolved the source's leg first and could name the fixed frame or the
  source before the target.
- **Silent.** `Transform::new` rejects an empty `target` or `source` with
  `TransformError::EmptyFrameName`, and decoding rejects it too. 2.x
  accepted an empty name at construction and decoding and rejected it at
  insert. `EmptyFrameName` is reported before `NonFinite`. An empty name in
  a query is `UnknownFrame`.
- **Silent.** `Rotation::from_wxyz` accepts components whose norm is within
  `1e-6` of 1, as `Transform::new` did, and scales them to unit length
  unless their squared norm is already within `8 * f64::EPSILON` of 1, in
  which case they are stored bit for bit. 2.x stored an accepted rotation
  as given, so a rotation that travelled as `f32` now reads back with
  different last digits.
- **Silent.** Every rotation the crate produces (composition,
  interpolation, lookup) is held inside that band, and `inverse` uses the
  conjugate with a corrected translation where 2.x normalized first.
  The interpolation factor is computed from integer nanosecond differences
  where 2.x divided seconds. Interpolated, inverted and multi-hop results
  can therefore differ from 2.x in their last bits. A lookup across one
  edge toward the parent at a stored instant still returns the stored
  numbers bit for bit, and a chain is still inverted at most once.
- **Silent.** No operation returns a transform holding a non-finite
  value. `compose`, `inverse`, `lookup` and `lookup_across` return
  `NonFinite` where a translation overflows. (`Rotation::rotate` returns
  a bare vector and does not check it.) In 2.x a composition and a lookup toward an
  ancestor could return `Ok` with an infinite translation.
- **Silent.** `Transform::compose` checks the frames before the stamps:
  two operands that fail both report `FrameMismatch`. 2.x reported
  `TimestampMismatch` first. Composition no longer rejects operands that
  name the same source frame (2.x `SameFrameMultiplication`).
- **Silent.** `Registry::insert` no longer validates numbers and cannot
  report a non-unit rotation, a non-finite value or an empty name: a
  `Transform` cannot hold one.
- `Transform::new` accepts equal `target` and `source` names with any
  geometry. `Registry::insert` rejects every such transform with
  `InsertError::SelfEdge`.
- Serde (feature `serde`): the layout is new and incompatible with 2.x
  data. `Transform` encodes as `target`, `source`, `translation`,
  `rotation`, `stamp`, in that order, where 2.x wrote `translation`,
  `rotation`, `timestamp`, `parent`, `child`. `Rotation` encodes as
  `w`, `x`, `y`, `z` and decodes through `Rotation::from_wxyz`;
  `Transform` decodes through `Transform::new`. `Vector3`, `Rotation` and
  `Transform` reject unknown fields. `Timestamp` is a bare signed
  nanosecond count. `Stamp` keeps its explicit tags (`"Static"`,
  `{"At": t}`; variant index 0 and 1), and a missing or `null` stamp is
  still a decode error. A 2.x JSON transform fails to decode on its field
  names. A 2.x postcard transform usually fails to decode, and the frozen
  2.4 fixtures do, but that is not a guarantee: a 2.x payload whose bytes
  happen to form a valid 3.0 transform decodes without error, with wrong
  frames, geometry and stamp. `decode(encode(t)) == t` holds for a codec
  that preserves every `f64`; JSON text needs a correctly rounding parser
  (for `serde_json`, its `float_roundtrip` feature). **Hazard:** a standalone 2.x `Timestamp` or `Stamp` in a binary
  format such as postcard decodes without error at a wrong instant,
  because an unsigned count is read as a signed one (a 2.x `u64` 1 decodes
  as -1 ns, and 1.7e18 ns as 8.5e17 ns). Decode persisted 2.x data with the
  2.x crate and re-encode it; carry a schema version outside the payload.
- `Registry` lookups resolve the connecting chain on interned frame ids
  and sample only the edges on it. A successful lookup allocates the two
  names of its result and nothing else.

### Removed

- `Point`, `Transformable`, `Localized` and
  `Registry::get_transform_for`. The crate does not apply a transform to a
  point; the `Transform` rustdoc shows the three lines that do.
- `Quaternion` with its public fields, `normalize`, `norm`, `conjugate`,
  `slerp` and `Mul`, and `QuaternionError`. `Rotation` replaces it; slerp
  and the quaternion product are private.
- `Transform::static_between` (use `Transform::new` with `Stamp::Static`),
  `Transform::validate`, `Transform::interpolate`, `impl Mul for Transform`
  and `geometry::UNIT_NORM_TOLERANCE` (the tolerance is `1e-6`, stated on
  `Rotation::from_wxyz`).
- `TransformError::StaticInterpolation`,
  `TransformError::TimestampOutOfRange`,
  `TransformError::SameFrameMultiplication`,
  `TransformError::TimestampError` and `TransformError::QuaternionError`.
- `RegistryError`, including `RegistryError::TransformError`, and
  `TimeError`.
- `Vector3::zero` and the arithmetic operators on `Vector3` (`+`, `-`,
  `* f64`, `f64 *`, `/ f64`).
- `Stamp::is_static` and `Stamp::at`. Match on the stamp.
- `TimePoint` and the time type parameter, the `TimePoint` impl for
  `std::time::SystemTime`, `Timestamp::now`, `Timestamp::try_now`,
  `Timestamp::zero`, `Timestamp::as_seconds`,
  `Timestamp::as_seconds_lossy`, and the `Add<Duration>`, `Sub<Duration>`
  and `Sub<Timestamp>` operators on `Timestamp`.
- The `std` feature. The crate has no documented panic left.
- `Registry::new` and `impl Default for Registry`. No public type
  implements `Default`.
- The `approx` trait impls (`AbsDiffEq`, `RelativeEq`) on `Vector3`,
  `Quaternion`, `Transform` and `Point`. `approx` is no longer part of the
  public API.
- The `geometry`, `time` and `errors` modules (see Changed).

## [2.4.0] - 2026-11-17

### Added

- `RegistryError::EmptyFrameName`: the error an insert reports for a
  transform whose parent or child frame name is empty.

### Changed

- `Registry::add_transform` and `Registry::add_transforms` reject a
  transform whose parent or child frame name is `""` with
  `RegistryError::EmptyFrameName`, and `Registry::reparent_frame` rejects
  an empty new parent the same way. An empty name is a missing name —
  ROS 2's unset `frame_id` — and chain resolution treats equal names as
  one frame, so two publishers that both left it unset shared a
  fabricated root, and a lookup between their unrelated trees returned
  `Ok` with a plausible transform. Nothing stores `""` any more, so at
  lookup it is an unregistered name like any other: `UnknownFrame("")`
  against a known frame, the identity against itself. Constructors,
  `Transform::validate` and deserialization still accept an empty name;
  it cannot be inserted.
- Correct the rustdoc. The crate docs name `Registry::latest_common_time`
  as the newest instant a lookup can ask for, and its docs warn against
  copying the example's `.at().unwrap()` onto a chain that may be static.
  `Registry::new`, `Registry::with_max_age` and `Transform::static_between`
  carry the `::<Timestamp>` annotation an all-static setup needs.
  `TimePoint` and `Registry::with_max_age` state that a clock that wraps
  or steps backward is not detected; `Registry::remove_frame` and
  `Registry::remove_transforms_before` state what each recovers.
  `Transformable` shows checked application to plain positions,
  `RegistryError::StaticDynamicConflict` what dropping the rejected
  transform leaves in place, `Timestamp::try_now` no longer claims to be
  panic-free, and `Registry::add_transforms` that a rejected batch stops
  reading its iterator at the first rejected transform.
- Document three behaviours where a reader meets them: `Display` of a
  `RegistryError` renders times in lossy seconds, so a request 1 ns
  outside the covered range can print as inside it, while the payload is
  exact; `Registry::get_transform_at` errors may name the fixed frame;
  and the README states that `f64` arithmetic is software floating point
  on the embedded targets as CI builds them.
- Add two doc recipes: a "latest" lookup on `Registry::latest_common_time`
  that looks up at the newest instant the chain serves and handles an
  all-static chain, and a checked `(i32 seconds, u32 nanoseconds)`
  conversion on `Timestamp::from_nanos` that refuses negative seconds and
  a nanosecond field of a second or more.
- `Registry`'s `Debug` output no longer prints a frame's `child`, which
  repeated the key it is listed under, or a dynamic frame's `latest`,
  which repeated the end of `covered`. `Debug` output is not a stability
  surface.
- Examples (repository only, not packaged): the six `std_*` and
  `no_std_*` examples are replaced by the task-named `basic`,
  `shared_latest` and `cross_time`. Each asserts its results, so a wrong
  value fails the gate, and each runs unchanged with and without the
  `std` feature. `shared_latest` uses standard-library threads and
  `std::sync::RwLock`. A fourth, `ingest`, feeds a registry from a
  message stream: checked stamp conversion, one decision per insert
  error, recovery from a clock that steps backward, and lookup errors
  told apart.

## [2.3.0] - 2026-10-28

### Added

- `Registry::add_transforms(transforms)`: inserts a batch all-or-nothing.
  On success the registry holds what `add_transform` would leave
  inserting the batch in order; on error it is unchanged — nothing from
  the batch is stored and no sample is evicted — and the error is the
  first one `add_transform` would report. Every transform is checked
  before any is stored, against the stored frames and the frames the
  batch itself creates, so the cost is that of the equivalent
  `add_transform` loop rather than of the stored history. One rejected
  transform rejects the whole batch, and the error does not identify it;
  `add_transform` remains the way to keep the valid transforms of a batch.

## [2.2.0] - 2026-09-27

### Added

- `Registry::reparent_frame(transform)`: atomic native re-parenting.
  The transform's child is the frame to move, its parent the new
  parent, and the transform itself seeds the frame's history under the
  new pin. Every check — root/unknown diagnosis, unchanged parent,
  cycle detection, and the ordinary insert checks on the seed — runs
  before any mutation, so a rejection leaves the registry untouched;
  the previously documented `remove_frame`-then-re-add route could
  destroy the frame first and only then discover the cycle. The price
  is the frame's stored history — paid loudly by a dynamic frame
  (coverage collapses to the seed's instant) and retroactively by a
  static one (the replaced pose answers every instant, past included,
  as any static re-publish does); the frame's static-or-dynamic kind
  and its `max_age` expiry policy are deliberately preserved — a seed
  of the opposite kind is rejected with `StaticDynamicConflict`, since
  a frame flipped to static would answer every instant where a dynamic
  frame fails loudly once its stream stops. Descendants ride along
  with their history intact.
- `RegistryError::NoParentToReplace(frame)`: `reparent_frame`'s
  refusal for a known root — a root gains a parent through an ordinary
  `add_transform` insert, not a re-parent.
- `RegistryError::ParentUnchanged(frame)`: `reparent_frame`'s refusal
  when the "new" parent is the current one. An error, not an upsert:
  re-parenting drops the frame's history, and such a move would drop
  that history for nothing.

### Changed

- `RegistryError::ReparentingNotSupported`'s message now reads
  "add_transform cannot change the child frame's parent (\<parent\>)"
  (was "re-parenting is not supported (the child frame's parent is
  \<parent\>)"), and its documentation points to `reparent_frame` as
  the deliberate re-parenting path (the variant name predates the
  feature; renaming it would be a breaking change, deferred to a 3.0).
- Lookups compose geometry along the walk with frame names borrowed from
  the registry, and allocate names once, for the returned transform,
  instead of twice per hop. On an x86-64 host, a lookup toward an ancestor
  makes 3 heap allocations up to 4 hops (9 before at 4 hops) and 7 at 64
  hops (133 before), and the probe's 1-hop and 4-hop lookups run about 30%
  faster. `get_transform_at` composes its two legs the same way.
  The arithmetic lives once, on a crate-private isometry type that
  `Transform`'s `*`, `inverse` and `interpolate` also delegate to, so the
  two paths cannot drift apart. Results, error variants and payloads, and
  their precedence are unchanged: the 278,880-line differential trace of
  `analysis/v2-feasibility` is byte-identical before and after, in both
  feature modes.

### Fixed

- `RegistryError::NotFoundAt` between connected frames now names an edge
  the connecting chain crosses. The lookup walks run toward the root and
  reported the first failure they met, which could lie above the common
  ancestor: `get_transform("cam", "lidar", t)` could blame a stale
  `map -> odom` edge while the gap blocking it was on the lidar side, so a
  caller waiting on or alarming for `frame` watched the wrong data. The
  variant is unchanged except with a custom clock whose interpolation
  arithmetic can fail: an arithmetic failure off the chain no longer masks
  a data gap on it, nor a data gap off the chain an arithmetic failure on
  it. Disconnected endpoints keep the documented precedence of a sampling
  failure over `Disconnected`. The new guarantee is documented on
  `NotFoundAt`.
- A lookup between frames no chain connects could report
  `RegistryError::NonFiniteValues` instead of `UnknownFrame`,
  `Disconnected` or `NotFoundAt`. When the walk from `target` stopped short
  of `source`, the partial chain was composed and inverted before the
  lookup checked whether it answered the question, and over hops of
  extreme magnitude that inversion overflowed first — so the variant
  depended on argument order: `get_transform("b", "missing", t)` reported
  an overflow where `get_transform("missing", "b", t)` reported the
  unknown frame. The lookup now checks that the two halves of the walk
  meet before it composes any geometry. Successful lookups are unchanged;
  `NonFiniteValues` still arises from a connecting chain whose inversion
  overflows.

## [2.1.3] - 2026-09-19

### Changed

- Shorten the README, migration guide, and API documentation. Correct
  transform direction, subtree removal, cross-time examples, concurrency,
  serialization, and portability claims; retain the ROS2/tf2 comparison.
- Compile the README example as a doctest in every feature combination.
- Store dynamic history as timestamp keys and geometry, with frame names
  pinned once per buffer. Borrow those names during lookup walks. Public
  signatures, serde bytes, interpolation arithmetic, validation, removal,
  and error precedence are preserved. Host measurements show lower sample
  memory use and fewer lookup allocations; the README replaces obsolete
  storage figures and unmeasured MCU rate estimates with measured evidence.

## [2.1.2] - 2026-09-12

### Added

- CI checks API compatibility against the latest published release in all
  four combinations of the `std` and `serde` features.

### Fixed

- `Registry::latest_common_time` checks the timestamp arithmetic needed to
  interpolate at its answer. Custom clocks whose spans cannot fit in
  `Duration` now receive the same timestamp error as a lookup, instead of
  an unusable instant. Exact samples and representable neighboring spans
  remain usable even within a wider history; edges above the common
  ancestor are still ignored. The query does not evaluate geometry or
  search earlier instants after an arithmetic failure.
- Regression-test gaps in scalar multiplication, approximate comparisons
  (numeric tolerances and exact frame/time metadata), and inversion with
  overflow in just one translation component.

### Changed

- Refresh dependency version requirements to the latest releases compatible
  with Rust 1.85, matching the existing lockfile. `criterion` remains at
  0.7.0 because 0.8 requires Rust 1.86; the crate's MSRV stays at 1.85.
- Document the existing temporal metadata limitation of `get_transform_at`:
  the result stores only the target stamp even when its geometry refers to
  a different source instant. Callers must retain both instants and apply
  the geometry explicitly; ordinary application, composition, reinsertion,
  and serialization cannot check that provenance. The representation and
  wire format are unchanged in this patch.
- Clarify that `TimePoint::duration_since` may fail for an ordered span
  that cannot be represented as `Duration`.

## [2.1.1] - 2026-09-01

### Changed

- MSRV lowered from 1.86 to 1.85 — the edition 2024 floor, and the rustc
  Debian 13 "trixie" ships. Every runtime dependency already permits 1.85;
  the previous 1.86 came solely from the `criterion` dev-dependency, which
  is held at 0.7 (declared MSRV 1.80) so the claim stays verifiable by the
  CI MSRV job rather than resting on criterion 0.8's rolling MSRV policy.
  Dev-only: downstream builds compile the same code as before.

## [2.1.0] - 2026-08-27

### Added

- `Registry::latest_common_time(target, source)`: returns the newest
  instant `get_transform` can serve for the pair — the oldest of the
  connecting chain's dynamic hops' newest samples, consulting only the
  hops the chain actually crosses, so the answer is exact for mid-tree
  pairs too. All-static chains (and `target == source`) return
  `Stamp::Static`: the chain puts no bound on time and the caller picks
  the instant. The intended idiom is this call followed by
  `get_transform` at the returned instant, under one lock guard when the
  registry is shared.
- `RegistryError::NoCommonTime`: `latest_common_time`'s refusal when no
  instant is servable by every hop, naming the hop that rules it out —
  `covered: Some(range)` when the chain's covered ranges are disjoint,
  `covered: None` when the hop holds no data at all. Unknown and
  disconnected frames report the same `UnknownFrame` and `Disconnected`
  variants as a failed lookup.

### Changed

- The retry-off-`covered` "latest available" idiom is retired from the
  `NotFoundAt` documentation in favor of `latest_common_time`, which is
  exact where the loop was conservative (mid-tree targets) and does not
  spend a failed chain walk per attempt. `examples/std_full.rs` now
  demonstrates the new idiom instead of hardcoding a lookup lag coupled
  to the writer's publish rate.
- `Registry`'s `Debug` output summarizes each frame's buffer — frames,
  kind, sample count, covered range — instead of dumping every stored
  sample. `Debug` output is not a stability surface; match on error
  variants and read accessors, never on formatted text.

## [2.0.0] - 2026-08-22

The 1.x line's silent-wrong-answer surfaces are closed: 2.0.0 validates
what enters the registry, diagnoses what fails, and pins its numerics
bit for bit across feature modes. A migration guide from 1.4.1 lives in
[MIGRATION.md](MIGRATION.md). Five pre-releases were published on the
way — alpha.1 and beta.1 through beta.4, with no release candidate —
and this section is the consolidated `v1.4.1 → v2.0.0` delta, their
sections folded together; the per-pre-release history stays readable in
the [changelog as published with
beta.4](https://github.com/deniz-hofmeister/transforms/blob/v2.0.0-beta.4/CHANGELOG.md).

### Changed

- **Breaking:** the static-transform sentinel is eliminated, not moved:
  `Transform.timestamp` is retyped from `T` to `Stamp<T> { Static, At(T) }`.
  Staticness is a variant of the type, so **no timestamp value is
  reserved** — every instant a clock can produce, including `t=0` on the
  boot-relative clocks the embedded story courts and `UNIX_EPOCH` for
  `SystemTime`, is ordinary dynamic data. On the wire a zero-stamped
  message is an ordinary dynamic sample, and a message *missing* its
  timestamp field is rejected rather than silently becoming an eternal
  static transform. `Transform::static_between` builds static
  transforms; every other transform passes its stamp to `Transform::new`
  as `Stamp::At(...)`.
- **Breaking:** `Transform`'s fields are private and its constructors
  validate. `Transform::new(parent, child, translation, rotation, stamp)` and
  `Transform::static_between(parent, child, translation, rotation)` return
  `Result<Self, TransformError>`, rejecting non-finite components and
  rotations whose norm leaves the unit tolerance — published as the
  module-level const `geometry::UNIT_NORM_TOLERANCE`; `translation()`,
  `rotation()`, `timestamp()`, `parent()` and `child()` read the components
  back, and the struct is `#[non_exhaustive]`. In 1.4.1 nothing validated a
  transform anywhere, which left the public `Mul` and
  `Transformable::transform` applying geometric garbage silently — a
  norm-1.01 rotation scaled everything it touched by 2% and returned `Ok`,
  and a NaN translation was stored and served. Validation sits at
  construction *and* at insert: `add_transform` still reports
  `NonUnitRotation` and `NonFiniteValues`, because results of `*`, `inverse`,
  `interpolate` and registry lookups are deliberately not re-validated —
  rotation norms drift a few ulps per composition and re-checking a long
  chain would reject legitimate results — so a caller who flattens a chain
  and re-publishes it still hands the registry a value only the insert path
  checks. `Transform::validate` stays public for transforms of uncontrolled
  provenance.
- **Breaking:** `add_transform` returns `Result` and validates on insertion:
  non-finite values, non-unit rotations, self-referential frames,
  re-parenting, and cycles are rejected. The frame tree is strict — a child
  frame's parent and its static-or-dynamic kind are pinned by its first
  insert, the pins survive the frame being drained of every sample, and
  `Registry::remove_frame` is the only release (and the escape hatch for
  re-parenting). Lookups on a drained frame report `NotFoundAt` with
  `covered: None` rather than `UnknownFrame`, so routine cleanup can never
  quietly re-open a refused re-parenting or change of kind.
- **Breaking:** `Registry::new(max_age)` splits into `Registry::new()` —
  no automatic cleanup — and `Registry::with_max_age(max_age)`, and both
  exist in both feature modes: automatic cleanup no longer requires
  `std`. `Registry` also implements `Default`. Mind rustc's suggestion
  on the 1.x call site: "remove the extra argument" compiles into a
  registry that never evicts — if you had a `max_age`, you want
  `with_max_age` (see [migration guidance](MIGRATION.md#construction-and-insertion)).
- **Breaking:** every fallible `Registry` call reports one flat error type,
  `errors::RegistryError<T>`. 1.4.1 answered a failed lookup with the
  catch-all `TransformError::NotFound(from, to)` — or, for frames in
  different trees, with `IncompatibleFrames` — and could return a
  partway-resolved chain as `Ok` across a mid-chain data gap; lookups
  now diagnose —
  `UnknownFrame` when a requested frame exists nowhere in the tree,
  `Disconnected` when both frames exist but no chain connects them, and
  `NotFoundAt` when the walk stopped at a frame that cannot serve the
  requested time, mirroring tf2's LookupException / ConnectivityException
  / ExtrapolationException — so a mid-chain data gap and frames from
  disconnected trees no longer masquerade as "frames do not have a
  parent-child relationship". `NotFoundAt` carries `frame`,
  `requested: T` and `covered: Option<(T, T)>` directly — `Some` a gap in
  data the frame holds, `None` a frame holding nothing at all — and its
  docs work through the terminating latest-available retry idiom, with a
  property test pinning its exactness for root-target lookups. The
  payloads are typed in the registry's own time type instead of
  pre-formatted seconds, so they compare against the clock the caller
  asked with; `Display` still renders seconds through
  `TimePoint::as_seconds_lossy`. Insert rejections are flat variants of
  the same enum — `NonUnitRotation`, `NonFiniteValues`,
  `SelfReferentialFrame`, `ReparentingNotSupported { current_parent }`,
  `CycleDetected`, `StaticDynamicConflict` — and the two validation
  causes are flat on every path that reports them, including the
  half-chain inversion by which a lookup rejects an overflowed
  translation, so no condition has two spellings to match on. (A lookup
  still does not re-validate its result: the ancestor-ward direction
  inverts nothing and returns such a translation as `Ok`.)
  `TransformError` shrinks to what its name says — the geometry and time
  failures of the `Transform` constructors, `inverse`, `interpolate`, `*`
  and `Transformable::transform`.
- **Breaking:** every error payload field is named, and every
  frame-related error names its frames: `TimestampMismatch { lhs, rhs }`,
  `TimestampOutOfRange { requested, start, end }`,
  `IncompatibleFrames { expected, found }`,
  `SameFrameMultiplication { frame }`,
  `Disconnected { target_frame, source_frame }`, and `NotFoundAt
  { target_frame, source_frame, frame, requested, covered }` — the
  lookup-argument fields carry the `_frame` suffix because a field literally
  named `source` belongs to the error trait's source-chaining convention.
  All public error enums are `#[non_exhaustive]`.
- **Breaking:** `Buffer` and the `core` module are private, and
  `Registry`'s internal storage is too. `Registry` — at the crate root,
  where it was already re-exported — is the entire public entry point.
  The standalone-buffer API is gone with it, `BufferError` included: a
  single buffer enforces only its own parent and child pins, while the
  cycle check needs a view of the whole tree and lives in `Registry`, so
  hand-held buffers were a second, weaker way to store transforms for a
  use case nobody had — one that could close a cycle nothing would
  reject. Its storage is now free to change without a major release.
- **Breaking:** every public type has a single canonical path
  (`geometry::Point`, `time::Timestamp`, ...): the leaf modules are private,
  matching the error-module pattern. Error types live at `errors::*`.
- **Breaking:** `TimePoint` is pure time arithmetic, in exactly the three
  methods the core calls — `duration_since`, `checked_sub`, and
  `as_seconds_lossy` — and gains `Debug` as a supertrait next to
  `Copy + Ord`. `static_timestamp()` and `is_static()` are gone with the
  sentinel (the trait is unsealed and `is_static` was overridable
  independently of `static_timestamp`, silently breaking kind detection),
  and by 2.0 neither `checked_add` nor `as_seconds` had a call site
  left (`Stamp` took over the timestamp arithmetic, `as_seconds_lossy`
  the error formatting) — on a soft-float MCU target an unused checked
  conversion is a double-precision divide nobody asked for. `as_seconds_lossy` is
  required rather than defaulted, which states its contract in the type
  system: error formatting cannot fail. The `Debug` bound stops a clock
  type without its own derive from making `Transform<YourClock>`
  silently unprintable in the diagnostics that report a bad lookup.
- **Breaking:** `Timestamp`'s inner nanosecond field is private and narrows
  from `u128` to `u64`; `from_nanos(u64)` / `as_nanos() -> u64` are the API.
  u64 nanoseconds span ~584 years (mid-2554 from the Unix epoch) — past the
  service life of anything this crate positions — while shrinking per-sample
  stamp storage and removing multi-word arithmetic from the 32-bit MCU
  targets. The stamp's integer narrows from 16 bytes to 8 and sheds the
  16-byte alignment it imposed on everything stored beside it: measured on
  x86-64, `Transform<Timestamp>` is 120 bytes where the `u128` made it 128,
  and the buffer's `BTreeMap` key goes from 16 bytes to 8. On the wire the
  stamp is a native integer in every serde format (see the serde entry
  under Added): variable-width encodings write the same bytes they would
  for a `u128` of equal value, bincode 1.x and bincode 2's
  `config::legacy()` write eight fixed bytes, and MessagePack emits a
  native integer rather than the 16-byte blob a `u128` forces.
  `Timestamp::now()` gains a second (2554) way to panic, and `try_now`
  reports it as `TimeError::DurationOverflow`.
- **Breaking:** `Timestamp::as_seconds_unchecked` is renamed
  `as_seconds_lossy`, matching the `TimePoint` vocabulary — the operation
  is lossy, not unsafe. `Timestamp::as_seconds` gains an honest accuracy
  contract: it errs beyond 2^53 nanoseconds (~104 days), where `f64`
  loses sub-nanosecond accuracy.
- **Breaking:** `Registry::delete_transforms_before` is renamed
  `Registry::remove_transforms_before`. The crate spelled one operation two
  ways — `remove_frame` next to `delete_transforms_before` — inviting readers
  to look for a distinction that never existed.
- **Breaking:** `==` on geometry types is exact IEEE 754 equality; the
  unsound `Eq` impl on `Transform` and the `PartialOrd` derives on
  `Quaternion`, `Vector3`, and `Point` are removed. Tolerant comparison
  lives in the `approx` traits (`AbsDiffEq`/`RelativeEq`, now implemented
  for all geometry types).
- **Breaking:** `Quaternion` keeps only its rotation algebra — `*`,
  `conjugate`, `normalize`, `norm`, `rotate_vector`, `slerp` and the
  constructors. The vector-space surface leaves the public API: `+`, `-`,
  `/` (with its `QuaternionError::DivisionByZero`) and the `Default` impl
  had no caller outside their own unit tests, `norm_squared` served only
  the removed `/`, and `scale` survives privately inside `normalize` and
  `slerp`. Summing rotations and renormalizing is the classic silent
  wrong answer, and `/` returned `Ok` with all-NaN components for a NaN
  divisor and an all-zero, finite quaternion for an overflowing one.
  `q2 / q1` on unit quaternions is `q2 * q1.conjugate()` up to the
  divisor's norm drift — the conjugate spelling is the more accurate.
  Slerp's blend moved to a private helper, unchanged bit for bit under
  the pinned slerp tests.
- **Breaking:** `Vector3` loses `dot`, `cross` and
  `unit_x`/`unit_y`/`unit_z` — `dot` and `cross` were exercised only by
  their own unit tests, the unit constructors by nothing at all, the
  crate already points more general needs at a linear-algebra library,
  and the public components make each a one-liner. The operator set
  stays complete: `+`, `-`, both scalar multiplications and `/` remain.
- **Breaking:** `Point` gains `Point::new(position, orientation, timestamp,
  frame)` and `#[non_exhaustive]`, which ends its struct literal. Its fields
  stay public: a point is a data record, not an invariant carrier — the
  invariants live on the `Transform` applied to it.
- **Behavior change:** float math is `libm`'s in every feature mode. 1.x
  used the platform's own `sqrt`/`sin`/`acos` — so an interpolated
  rotation depended on the host's math library, and a desktop replay of a
  flight log could differ from the flight controller that produced it, in
  a domain where the two are compared to decide which one was right. The
  `std` feature now changes which API exists, never a computed value.
  Against `std` math on glibc this moves interpolated rotations by up to
  four ulps per component (measured over a sweep of arcs and
  interpolation factors); `sqrt` is unaffected, being correctly rounded
  everywhere. Three slerp cases — interior, near-antipodal, and
  near-identity — are pinned bit for bit and run in both feature modes.
- **Behavior change:** a lookup inverts at most once. Both halves of a
  resolved chain are composed in their natural direction, deleting a
  reverse-and-invert pass that cost one inversion per hop plus one at the
  end — in the crate's own documented direction
  (`get_transform("map", "lidar", t)`), the one the README teaches. Measured
  on x86-64: a single hop drops from 11 heap allocations (1456 B) to 5
  (488 B), four hops from 23 to 11, and 64 hops from 271 to 135. That
  direction is no longer renormalized on the way out, which is what makes a
  single-hop lookup at a stored timestamp return the stored transform bit for
  bit; in 1.x it came back through two inversions, up to ten ulps off in
  the translation.
- **Behavior change:** same-frame lookups succeed: `get_transform(x, x, t)`
  returns the identity transform instead of an error. Lookup results
  always carry the requested timestamp, also over all-static chains, and
  a static transform applies to data of any timestamp through
  `Transformable`.
- **Behavior change:** there is no extrapolation anywhere. An
  out-of-range `Transform::interpolate` reports `TimestampOutOfRange`
  with the requested time and both range endpoints (a registry lookup
  reports `NotFoundAt` with the frame's covered range), and
  `Quaternion::slerp` clamps its factor to `[0.0, 1.0]`.
- `get_transform`'s parameters are renamed `target`/`source` (previously
  `from`/`to`; positional call sites are unaffected), aligning with
  `get_transform_at` and tf2's `lookupTransform`, and its docs gain an
  explicit direction-convention section — the old names read backwards and
  silently produced the inverse for plain-English callers.
- `with_max_age` eviction pops expired entries from the front of the
  ordered map — O(log n + evicted) per insert instead of a full-buffer
  scan (previously ~144 µs per insert at 60k live entries, the README
  Quick Start configuration at 1 kHz). A 60k-entry steady-state benchmark
  guards the regression.
- `get_transform_at` composes its two legs through a private
  time-agnostic path instead of stamping both legs static to bypass
  `Mul`'s timestamp check, as 1.x did.
- Error `Display` messages are lowercase per the Rust API guidelines,
  and their exact strings are documented as not a stability surface.
- Crate upgraded to edition 2024; MSRV is 1.86, verified in CI.

### Removed

- `Transform::identity()`. It returned empty parent and child frames —
  self-referential, so it could be neither inserted nor composed — and
  existed only as a base for field-poking, which private fields end. The
  registry synthesizes its own identity for same-frame lookups.
- `TransformError::NotFound` — 1.x's primary lookup-miss error since
  1.0 — replaced by the diagnosed `UnknownFrame` / `Disconnected` /
  `NotFoundAt` reported through `RegistryError`.
- `TransformError::TransformTreeEmpty`. 1.4.1 produced it from a
  same-frame lookup on a frame that held data; that lookup now returns
  the identity, and its only remaining `return` sat on an empty chain no
  public call can reach. Removing an enum variant after stable would be
  a breaking change, so it goes now.
- The deprecated `TimestampError` alias (use `TimeError`) and the
  never-produced `BufferError::MaxAgeInvalid` variant. `BufferError`
  itself is gone with `Buffer` — see the privatization entry.

### Added

- MIGRATION.md: a migration guide from 1.4.1, organized by compile
  errors first and runtime behavior changes second, with a dedicated
  section for users coming from a 2.0.0 pre-release. It ships in the
  published crate alongside this changelog.
- Optional, default-off `serde` feature for the geometry and time types,
  `no_std`-compatible, with the wire format frozen by golden-byte tests.
  `Stamp` is an explicitly tagged enum — `{"At": 1753142400000000000}`
  and `"Static"` in JSON, a variant index ahead of the payload in
  non-self-describing formats, the width of index and integer belonging
  to the codec (postcard and bincode 2's `config::standard()` write a
  1-byte index and a LEB128 varint; bincode 1.x and bincode 2's
  `config::legacy()` a fixed 4-byte index and fixed-width integer) — and
  `Timestamp` is `#[serde(transparent)]`, a bare nanosecond integer
  rather than a one-field record. No magic value appears on the wire and
  staticness is always spelled: a `timestamp` that is *missing* or
  `null` is a decode error rather than a silently minted eternal static
  transform. Deserializing a `Transform` runs constructor validation, so
  a denormalized rotation or non-finite component on the wire is a
  decode error too. The `std` feature forwards `serde?/std`, so
  `Transform<SystemTime>` serializes for downstream users who enable
  `std` + `serde` without depending on serde's `std` feature themselves.
- `Timestamp::try_now()`: panic-free counterpart of `now()`, returning
  `TimeError::DurationUnderflow` on a pre-epoch system clock and
  `TimeError::DurationOverflow` on one set past the u64 nanosecond range.
- `Quaternion::from_wxyz(w, x, y, z)`: the constructor states its
  component order in its name, because the other common convention puts
  the scalar part last and a caller passing `(x, y, z, w)` builds a
  perfectly valid unit quaternion describing the wrong rotation — an
  error no validation can catch. `Quaternion` literals still work.
- `Timestamp::from_nanos` / `as_nanos`, `Registry::remove_frame`,
  `Transform::validate`, and `TimePoint::as_seconds_lossy` (required;
  implement it as best-effort, yielding `NaN` over a plausible-looking
  number, because it formats error messages).
- `TransformError::StaticInterpolation`: a static transform used as an
  interpolation endpoint is rejected explicitly instead of falling
  through to an incidental error.
- `QuaternionError::NonFinite`: `Quaternion::normalize` rejects
  non-finite inputs explicitly — 1.x normalized a NaN quaternion to
  `Ok` with all-NaN components.
- Two of the six examples (`std_full`, `no_std_full`) now demonstrate a
  static sensor mount chained with dynamic edges — the feature was
  previously unexercised outside the test suite.
- Golden vectors computed outside the crate (`tests/golden_vectors.rs`):
  five poses derived with SciPy and asserted against literal digits — a
  quarter turn of yaw plus an offset applied to a known point, a two-hop
  chain in both directions, a rotation about no coordinate axis, and an
  interpolated lookup against a reference slerp. Every other test builds
  its expectation with the same conventions as the code under test, so a
  convention flipped consistently — a transposed rotation, a swapped
  quaternion product — passed all of them.
- Property-based test suite (proptest) covering the core invariants;
  fully deterministic test fixtures and non-mutating benchmarks; panic
  policy enforced with clippy restriction lints and documented in the
  crate-level Reliability section. Public types with the default timestamp
  are compile-asserted to be `Send + Sync`.
- Behavioral pin tests for commitments that freeze at stable: duplicate-
  timestamp upserts, `SameFrameMultiplication`, `max_age` boundary
  semantics (`Duration::ZERO`, inclusive boundary, out-of-order inserts),
  static transforms over custom clocks including range extremes,
  interior-point and near-antipodal slerp, `Point` error paths, mid-tree
  `remove_frame`, exact `NotFoundAt` payloads, and postcard golden-bytes
  tests for both `Stamp` arms freezing the serde wire format for
  non-self-describing formats (struct field order and `Stamp`'s variant
  order are part of the wire contract). Plus the tests a mutation run
  demanded: `inverse` renormalizing a rotation that drifted within
  tolerance, the exact acceptance boundary around `UNIT_NORM_TOLERANCE`,
  slerp's lerp/slerp switchover, `interpolate` returning the earlier
  endpoint when both endpoints share a stamp, the post-truncation chain
  lengths of a deep common trunk, and error formatting under a clock
  whose instants cannot be expressed as seconds.
- Benchmarks for the shapes real users hit: a realistic 6-edge robot tree
  (mixed static/dynamic), a 3-hop interpolating dynamic chain,
  `get_transform_at`, a 100k-resident insert bench pinning the eviction fix
  at depth, a 4-hop chain measured in both lookup directions, and a
  lookup past the newest sample — the failure a consumer running ahead of
  its publisher hits every tick. Dynamic samples rotate about a
  non-axis-aligned axis, so interpolation runs slerp's sin-weighted
  branch — the dominant float cost on a soft-float target.
- CI runs the full verification gate — `tests/test_all.sh` verbatim in a
  `gate` job, making the script the single source of truth: builds,
  tests, clippy and rustdoc at `-D warnings` across all four feature
  combinations, formatting, examples, bench smoke runs, and bare-metal
  builds for `thumbv7em-none-eabihf`, `thumbv6m-none-eabi` and
  `thumbv8m.main-none-eabihf` (CI adds `riscv32imc-unknown-none-elf`,
  a native ARM64 test job, an MSRV check on 1.86, and `cargo audit`).
- `Cargo.lock` is committed, so every checkout resolves the same dependency
  versions. It also ships in the published tarball — `cargo package` includes
  it — where it governs builds of this crate itself and never a downstream
  crate's own resolution.

### Fixed

- `get_transform` verifies that the resolved chain actually connects the two
  requested frames; querying an unknown frame previously returned the
  transform to the tree root instead of an error.
- Static and dynamic transforms can no longer mix within one child
  frame, which previously corrupted interpolation or silently shadowed
  data: in 1.x the most recent insert decided how the whole buffer was
  read, so one query could answer three different ways across three
  inserts. Mixing is rejected with `StaticDynamicConflict`; chaining
  static and dynamic *frames* is unaffected.
- `t = 0` is usable as an ordinary dynamic timestamp: the most natural
  insert loop there is (`for i in 0.. { insert(tf(i * step)) }`) no
  longer turns its first sample into an eternal static transform — in
  1.x the zero sentinel made insert `i = 0` static and served it at
  every instant, each later insert re-deciding the buffer's kind.
  Pinned by a regression test, and the property-test timestamp strategy
  includes zero.
- `Transform` multiplication only accepts valid compositions
  (`t_a_b * t_b_c`); the reversed operand order produced a frame-inconsistent
  result.
- Manual cleanup (`remove_transforms_before`) no longer destroys static
  transforms — a static transform is valid for all time.
- `Registry::remove_transforms_before` resets each frame's `max_age` expiry
  reference along with its samples: previously a wiped buffer kept its
  pre-wipe latest timestamp, so a restarted stream at earlier times was
  evicted by the very insert that added it — the insert reported no
  error and the frame stayed empty.
- `get_transform_at` resolves when `source` equals the fixed frame
  (including all three frames equal) instead of always failing with
  `SameFrameMultiplication`; coinciding-frame legs are short-circuited
  rather than composed with a self-referential identity.
- Error diagnostics survive wall-clock timestamps: messages are formatted via
  the infallible `TimePoint::as_seconds_lossy`, so a conversion error can no
  longer mask the error being reported.
- `no_std` works on real bare-metal targets: float math goes through
  `libm` and dependencies no longer pull in `std`. A heap allocator
  (`alloc`) is required.
- Docs: `Registry::new` states what its lack of a `max_age` costs — not
  only unbounded retention, but an unbounded interpolation gap, since a
  lookup between samples recorded either side of a publisher stall
  interpolates straight across it. `Registry::with_max_age` bounds both,
  and the `Default` impl points at the same explanation.
- Docs: duplicate-timestamp inserts are documented as last-write-wins
  upserts; `remove_frame` documents that it strands descendants of a
  mid-tree frame; interpolation is documented to span interior gaps of any
  size (bounding freshness is the caller's job); the O(log n) lookup claim is
  qualified (per-frame; linear in chain depth; O(frames) failure
  diagnosis); the `approx` 0.5 public-API commitment is recorded;
  allocation-failure behavior and the deterministic-hasher trade-off are
  stated for `no_std`.
- Docs: the scalar type is a commitment, not an accident. f32 and
  mixed-precision arithmetic are Non-Goals (README and crate root, one
  identical list), and the README publishes the envelope that commitment
  implies: measured per-operation cost and allocation counts on x86-64,
  about 320 B of resident heap per stored sample while both frame names are
  32 characters or shorter, and a platform × rate × chain-depth table that
  says which workloads fit an MCU and which run out of SRAM first.
- Docs: `Quaternion::normalize` documents the threshold it actually applies
  — a norm below `f64::EPSILON` — instead of a figure that was wrong by
  eight orders of magnitude in the permissive direction; a doctest pins
  both sides of the boundary.
- Docs: `Transformable` states the map an implementation owes — rotate,
  then translate; orientation composed with the transform's rotation on
  the left; a free vector takes the rotation only — and a `Point` test
  pins the left composition against hand-derived digits from a
  non-commuting starting orientation.
- Docs: the README concurrency snippet uses `RwLock`, matching the `&self`
  read design it exists to demonstrate, and points at `examples/std_full.rs`
  as the compiled version. That example publishes each sample at the
  instant the sample describes and reads at a stamp its publisher already
  covers, which is what no extrapolation requires of a reader.
- Docs: serde feature-gating is stated on every serde-capable type
  (rustdoc cannot banner derive-generated impls — verified against the
  docs.rs configuration, which the gate builds).

## [1.4.1] - 2026-03-20

- Dependency updates.

## [1.4.0] - 2026-03-12

- `get_transform`, `get_transform_for`, and `get_transform_at` take `&self`
  instead of `&mut self`, enabling concurrent reads.

## [1.3.0] - 2026-03-11

- Added the `Localized` trait and `get_transform_for`, resolving a transform
  directly from a value's frame and timestamp.

## [1.2.0] - 2026-03-03

- Core types generic over time via the `TimePoint` trait;
  `std::time::SystemTime` supported out of the box.
- Added `get_transform_at` ("time travel"): query source and target frames at
  different times through a fixed frame.

## [1.1.1] - 2026-01-22

- Republish of 1.1.0 with no code changes. Exists on crates.io only; there
  is no corresponding git tag.

## [1.1.0] - 2026-01-22

- Fixed static (`t=0`) and dynamic transforms not coexisting in the same
  tree; buffer expiration uses the latest inserted timestamp instead of
  wall-clock time.

## [1.0.3] - 2025-12-06

- Documentation updates.

## [1.0.2] - 2025-12-02

- Dependency updates. Tagged in git but never published to crates.io.

## [1.0.1] - 2025-07-28

- Dependency updates.

## [1.0.0] - 2025-07-24

- First stable release: `no_std` support, transform chaining, SLERP
  interpolation, `Transformable` trait, automatic buffer cleanup.

[Unreleased]: https://github.com/deniz-hofmeister/transforms/compare/v3.0.0...HEAD
[3.0.0]: https://github.com/deniz-hofmeister/transforms/compare/v2.4.0...v3.0.0
[2.4.0]: https://github.com/deniz-hofmeister/transforms/compare/v2.3.0...v2.4.0
[2.3.0]: https://github.com/deniz-hofmeister/transforms/compare/v2.2.0...v2.3.0
[2.2.0]: https://github.com/deniz-hofmeister/transforms/compare/v2.1.3...v2.2.0
[2.1.3]: https://github.com/deniz-hofmeister/transforms/compare/v2.1.2...v2.1.3
[2.1.2]: https://github.com/deniz-hofmeister/transforms/compare/v2.1.1...v2.1.2
[2.1.1]: https://github.com/deniz-hofmeister/transforms/compare/v2.1.0...v2.1.1
[2.1.0]: https://github.com/deniz-hofmeister/transforms/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/deniz-hofmeister/transforms/compare/v1.4.1...v2.0.0
[1.4.1]: https://github.com/deniz-hofmeister/transforms/compare/v1.4.0...v1.4.1
[1.4.0]: https://github.com/deniz-hofmeister/transforms/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/deniz-hofmeister/transforms/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/deniz-hofmeister/transforms/compare/v1.1.0...v1.2.0
[1.1.1]: https://crates.io/crates/transforms/1.1.1
[1.1.0]: https://github.com/deniz-hofmeister/transforms/compare/v1.0.3...v1.1.0
[1.0.3]: https://github.com/deniz-hofmeister/transforms/compare/v1.0.2...v1.0.3
[1.0.2]: https://github.com/deniz-hofmeister/transforms/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/deniz-hofmeister/transforms/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/deniz-hofmeister/transforms/releases/tag/v1.0.0
