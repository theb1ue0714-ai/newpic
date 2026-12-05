use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DisplayId(String);

impl DisplayId {
    pub fn new(value: impl Into<String>) -> Result<Self, GeometryError> {
        let value = value.into();
        let normalized = value.trim();
        if normalized.is_empty() {
            return Err(GeometryError::EmptyDisplayId);
        }
        Ok(Self(normalized.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

impl PhysicalPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

impl LogicalPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    width: u32,
    height: u32,
}

impl PhysicalSize {
    pub fn new(width: u32, height: u32) -> Result<Self, GeometryError> {
        if width == 0 || height == 0 {
            return Err(GeometryError::ZeroSize { width, height });
        }
        Ok(Self { width, height })
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    fn revalidate(self) -> Result<Self, GeometryError> {
        Self::new(self.width, self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    origin: PhysicalPoint,
    size: PhysicalSize,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Result<Self, GeometryError> {
        Self::from_origin_size(x, y, PhysicalSize::new(width, height)?)
    }

    pub fn from_origin_size(x: i32, y: i32, size: PhysicalSize) -> Result<Self, GeometryError> {
        let size = size.revalidate()?;
        validate_extent(x, y, size)?;
        Ok(Self {
            origin: PhysicalPoint::new(x, y),
            size,
        })
    }

    pub const fn origin(self) -> PhysicalPoint {
        self.origin
    }

    pub const fn size(self) -> PhysicalSize {
        self.size
    }

    pub const fn left(self) -> i64 {
        self.origin.x as i64
    }

    pub const fn top(self) -> i64 {
        self.origin.y as i64
    }

    pub const fn right(self) -> i64 {
        self.left() + self.size.width as i64
    }

    pub const fn bottom(self) -> i64 {
        self.top() + self.size.height as i64
    }

    pub fn contains(self, point: PhysicalPoint) -> bool {
        let x = i64::from(point.x);
        let y = i64::from(point.y);
        x >= self.left() && x < self.right() && y >= self.top() && y < self.bottom()
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let left = self.left().max(other.left());
        let top = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if left >= right || top >= bottom {
            return None;
        }

        let x = i32::try_from(left).ok()?;
        let y = i32::try_from(top).ok()?;
        let width = u32::try_from(right - left).ok()?;
        let height = u32::try_from(bottom - top).ok()?;
        Self::new(x, y, width, height).ok()
    }
}

/// A validated rectangular visual boundary discovered for one display.
/// Scores are normalized to 0..=1000 so platform implementations never
/// expose detector-specific confidence values to the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundaryCandidate {
    rect: PhysicalRect,
    score_millis: u16,
}

impl BoundaryCandidate {
    pub fn new(
        rect: PhysicalRect,
        display: &Display,
        score_millis: u16,
    ) -> Result<Self, GeometryError> {
        if score_millis > 1000 {
            return Err(GeometryError::InvalidBoundaryScore(score_millis));
        }
        if rect.intersection(display.bounds()) != Some(rect) {
            return Err(GeometryError::BoundaryOutsideDisplay);
        }
        Ok(Self { rect, score_millis })
    }

    pub const fn rect(self) -> PhysicalRect {
        self.rect
    }

    pub const fn score_millis(self) -> u16 {
        self.score_millis
    }
}

pub fn normalize_boundary_candidates(
    display: &Display,
    candidates: impl IntoIterator<Item = BoundaryCandidate>,
    limit: usize,
) -> Result<Vec<BoundaryCandidate>, GeometryError> {
    let mut result = Vec::new();
    for candidate in candidates {
        let validated = BoundaryCandidate::new(candidate.rect, display, candidate.score_millis)?;
        if !result
            .iter()
            .any(|existing: &BoundaryCandidate| existing.rect == validated.rect)
        {
            result.push(validated);
        }
    }
    result.sort_by_key(|candidate| {
        (
            std::cmp::Reverse(candidate.score_millis),
            u64::from(candidate.rect.size().width()) * u64::from(candidate.rect.size().height()),
            candidate.rect.origin().x,
            candidate.rect.origin().y,
            candidate.rect.size().width(),
            candidate.rect.size().height(),
        )
    });
    result.truncate(limit);
    Ok(result)
}

fn validate_extent(x: i32, y: i32, size: PhysicalSize) -> Result<(), GeometryError> {
    let maximum_exclusive = i64::from(i32::MAX) + 1;
    let right = i64::from(x) + i64::from(size.width());
    let bottom = i64::from(y) + i64::from(size.height());
    if right > maximum_exclusive || bottom > maximum_exclusive {
        return Err(GeometryError::CoordinateExtentOverflow {
            x,
            y,
            width: size.width(),
            height: size.height(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleFactor(u32);

impl ScaleFactor {
    pub fn new(value: f64) -> Result<Self, GeometryError> {
        const UNITS_PER_ONE: f64 = 1_000_000.0;
        if !value.is_finite() || value <= 0.0 || value > f64::from(u32::MAX) / UNITS_PER_ONE {
            return Err(GeometryError::InvalidScaleFactor(value));
        }
        let normalized = (value * UNITS_PER_ONE).round() as u32;
        if normalized == 0 {
            return Err(GeometryError::InvalidScaleFactor(value));
        }
        Ok(Self(normalized))
    }

    pub const fn get(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    id: DisplayId,
    bounds: PhysicalRect,
    scale_factor: ScaleFactor,
    primary: bool,
    orientation: DisplayOrientation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

impl Display {
    pub const fn new(
        id: DisplayId,
        bounds: PhysicalRect,
        scale_factor: ScaleFactor,
        primary: bool,
        orientation: DisplayOrientation,
    ) -> Self {
        Self {
            id,
            bounds,
            scale_factor,
            primary,
            orientation,
        }
    }

    pub const fn id(&self) -> &DisplayId {
        &self.id
    }

    pub const fn bounds(&self) -> PhysicalRect {
        self.bounds
    }

    pub const fn scale_factor(&self) -> ScaleFactor {
        self.scale_factor
    }

    pub const fn is_primary(&self) -> bool {
        self.primary
    }

    pub const fn orientation(&self) -> DisplayOrientation {
        self.orientation
    }

    /// Converts a display-local logical point into virtual-desktop physical pixels.
    pub fn logical_to_physical(&self, point: LogicalPoint) -> Result<PhysicalPoint, GeometryError> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Err(GeometryError::NonFiniteLogicalPoint);
        }
        let delta_x = (point.x * self.scale_factor.get()).round();
        let delta_y = (point.y * self.scale_factor.get()).round();
        if delta_x < i64::MIN as f64
            || delta_x > i64::MAX as f64
            || delta_y < i64::MIN as f64
            || delta_y > i64::MAX as f64
        {
            return Err(GeometryError::CoordinateOutOfRange);
        }
        let x = i64::from(self.bounds.origin().x)
            .checked_add(delta_x as i64)
            .and_then(|value| i32::try_from(value).ok())
            .ok_or(GeometryError::CoordinateOutOfRange)?;
        let y = i64::from(self.bounds.origin().y)
            .checked_add(delta_y as i64)
            .and_then(|value| i32::try_from(value).ok())
            .ok_or(GeometryError::CoordinateOutOfRange)?;
        Ok(PhysicalPoint::new(x, y))
    }
}

/// Capture-time topology for a display that contributed pixels to an F7 region.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedDisplayTopology {
    id: DisplayId,
    bounds: PhysicalRect,
    scale_factor: ScaleFactor,
    orientation: DisplayOrientation,
    logical_intersection: LogicalRect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LogicalRect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl SavedDisplayTopology {
    pub const fn id(&self) -> &DisplayId {
        &self.id
    }

    pub const fn bounds(&self) -> PhysicalRect {
        self.bounds
    }

    pub const fn scale_factor(&self) -> ScaleFactor {
        self.scale_factor
    }

    pub const fn orientation(&self) -> DisplayOrientation {
        self.orientation
    }
}

/// A completed F7 region together with enough display topology to safely
/// decide whether F8 may reuse or translate it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedRegion {
    rect: PhysicalRect,
    participating_displays: Vec<SavedDisplayTopology>,
    full_topology: Vec<DisplayFingerprint>,
    fully_display_covered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DisplayFingerprint {
    id: DisplayId,
    bounds: PhysicalRect,
    scale_factor: ScaleFactor,
    orientation: DisplayOrientation,
}

/// A persistent F9 rectangle and the exact display geometry against which it
/// was confirmed. Unlike `SavedRegion`, this contract deliberately represents
/// a rectangle contained by one display only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFixedRegion {
    rect: PhysicalRect,
    display: DisplayFingerprint,
}

impl SavedFixedRegion {
    pub fn capture(rect: PhysicalRect, displays: &[Display]) -> Result<Self, GeometryError> {
        ensure_unique_display_ids(displays)?;
        let mut containing = displays
            .iter()
            .filter(|display| rect_is_contained_by(rect, display.bounds()));
        let display = containing
            .next()
            .ok_or(GeometryError::RegionNotContainedBySingleDisplay)?;
        if containing.next().is_some() {
            return Err(GeometryError::RegionNotContainedBySingleDisplay);
        }

        Ok(Self {
            rect,
            display: DisplayFingerprint::from(display),
        })
    }

    pub fn capture_for_display(
        rect: PhysicalRect,
        display_id: &DisplayId,
        displays: &[Display],
    ) -> Result<Self, GeometryError> {
        ensure_unique_display_ids(displays)?;
        let display = displays
            .iter()
            .find(|display| display.id() == display_id)
            .ok_or_else(|| GeometryError::DisplayNotFound(display_id.clone()))?;
        if !rect_is_contained_by(rect, display.bounds()) {
            return Err(GeometryError::RegionNotContainedBySingleDisplay);
        }
        Ok(Self {
            rect,
            display: DisplayFingerprint::from(display),
        })
    }

    pub const fn rect(&self) -> PhysicalRect {
        self.rect
    }

    pub const fn display_id(&self) -> &DisplayId {
        &self.display.id
    }

    pub fn resolve(&self, current: &[Display]) -> Result<PhysicalRect, GeometryError> {
        ensure_unique_display_ids(current)?;
        if let Some(display) = current
            .iter()
            .find(|display| DisplayFingerprint::from(*display) == self.display)
        {
            return region_on_selected_display(self.rect, display);
        }

        let primary = unique_primary_display(current)?;
        let rect = centered_rect(self.rect.size(), primary.bounds())?;
        region_on_selected_display(rect, primary)
    }

    pub fn resolve_display_id(&self, current: &[Display]) -> Result<DisplayId, GeometryError> {
        ensure_unique_display_ids(current)?;
        if let Some(display) = current
            .iter()
            .find(|display| DisplayFingerprint::from(*display) == self.display)
        {
            return Ok(display.id().clone());
        }
        Ok(unique_primary_display(current)?.id().clone())
    }

    /// Applies a Settings size edit. While the stable display ID remains, the
    /// stored top-left is retained when possible and moved only as far as
    /// necessary to fit its current bounds. If that display disappears, the
    /// resolved primary-display position becomes the new anchor.
    pub fn with_size(
        &self,
        size: PhysicalSize,
        displays: &[Display],
    ) -> Result<Self, GeometryError> {
        ensure_unique_display_ids(displays)?;
        let matching_id = displays
            .iter()
            .find(|display| display.id() == &self.display.id);
        let (display, origin) = match matching_id {
            Some(display) => (display, self.rect.origin()),
            None => {
                let display = unique_primary_display(displays)?;
                (display, self.resolve(displays)?.origin())
            }
        };
        let rect = clamp_rect(origin, size, display.bounds())?;
        let rect = region_on_selected_display(rect, display)?;

        Ok(Self {
            rect,
            display: DisplayFingerprint::from(display),
        })
    }

    fn from_persisted(
        rect: PhysicalRect,
        display: DisplayFingerprint,
    ) -> Result<Self, GeometryError> {
        if !rect_is_contained_by(rect, display.bounds) {
            return Err(GeometryError::RegionNotContainedBySingleDisplay);
        }
        Ok(Self { rect, display })
    }
}

#[derive(Serialize)]
struct SavedFixedRegionSerializeDto<'a> {
    rect: RectSerializeDto,
    display: DisplayFingerprintSerializeDto<'a>,
}

#[derive(Serialize)]
struct RectSerializeDto {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl From<PhysicalRect> for RectSerializeDto {
    fn from(rect: PhysicalRect) -> Self {
        Self {
            x: rect.origin().x,
            y: rect.origin().y,
            width: rect.size().width(),
            height: rect.size().height(),
        }
    }
}

#[derive(Serialize)]
struct DisplayFingerprintSerializeDto<'a> {
    id: &'a str,
    bounds: RectSerializeDto,
    scale_factor: f64,
    orientation: DisplayOrientation,
}

impl Serialize for SavedFixedRegion {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        SavedFixedRegionSerializeDto {
            rect: self.rect.into(),
            display: DisplayFingerprintSerializeDto {
                id: self.display.id.as_str(),
                bounds: self.display.bounds.into(),
                scale_factor: self.display.scale_factor.get(),
                orientation: self.display.orientation,
            },
        }
        .serialize(serializer)
    }
}

#[derive(Deserialize)]
struct SavedFixedRegionDeserializeDto {
    rect: RectDeserializeDto,
    display: DisplayFingerprintDeserializeDto,
}

#[derive(Deserialize)]
struct RectDeserializeDto {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl RectDeserializeDto {
    fn validate(self) -> Result<PhysicalRect, GeometryError> {
        PhysicalRect::new(self.x, self.y, self.width, self.height)
    }
}

#[derive(Deserialize)]
struct DisplayFingerprintDeserializeDto {
    id: String,
    bounds: RectDeserializeDto,
    scale_factor: f64,
    orientation: DisplayOrientation,
}

impl<'de> Deserialize<'de> for SavedFixedRegion {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = SavedFixedRegionDeserializeDto::deserialize(deserializer)?;
        let rect = value.rect.validate().map_err(D::Error::custom)?;
        let display = DisplayFingerprint {
            id: DisplayId::new(value.display.id).map_err(D::Error::custom)?,
            bounds: value.display.bounds.validate().map_err(D::Error::custom)?,
            scale_factor: ScaleFactor::new(value.display.scale_factor).map_err(D::Error::custom)?,
            orientation: value.display.orientation,
        };
        Self::from_persisted(rect, display).map_err(D::Error::custom)
    }
}

impl SavedRegion {
    pub fn capture(rect: PhysicalRect, displays: &[Display]) -> Result<Self, GeometryError> {
        ensure_unique_display_ids(displays)?;
        let participating_displays: Vec<_> = displays
            .iter()
            .filter_map(|display| {
                let intersection = rect.intersection(display.bounds())?;
                let scale = display.scale_factor().get();
                Some(SavedDisplayTopology {
                    id: display.id().clone(),
                    bounds: display.bounds(),
                    scale_factor: display.scale_factor(),
                    orientation: display.orientation(),
                    logical_intersection: LogicalRect {
                        left: (intersection.left() - display.bounds().left()) as f64 / scale,
                        top: (intersection.top() - display.bounds().top()) as f64 / scale,
                        right: (intersection.right() - display.bounds().left()) as f64 / scale,
                        bottom: (intersection.bottom() - display.bounds().top()) as f64 / scale,
                    },
                })
            })
            .collect();
        if participating_displays.is_empty() {
            return Err(GeometryError::RegionOutsideDisplays);
        }
        let original_pieces: Vec<_> = displays
            .iter()
            .filter_map(|display| rect.intersection(display.bounds()))
            .collect();
        let fully_display_covered = exact_rectangular_union(&original_pieces) == Some(rect);
        let full_topology = normalized_topology(displays);
        Ok(Self {
            rect,
            participating_displays,
            full_topology,
            fully_display_covered,
        })
    }

    pub const fn rect(&self) -> PhysicalRect {
        self.rect
    }

    pub fn participating_displays(&self) -> &[SavedDisplayTopology] {
        &self.participating_displays
    }

    /// Reuses unchanged topology, or translates by a common physical-origin
    /// delta. Any semantic topology change deterministically requests F7.
    pub fn revalidate(&self, current: &[Display]) -> SavedRegionDecision {
        if ensure_unique_display_ids(current).is_err() {
            return SavedRegionDecision::FallbackToSelection(
                SavedRegionInvalidation::DuplicateDisplayId,
            );
        }
        let current_topology = normalized_topology(current);
        if current_topology == self.full_topology {
            return SavedRegionDecision::Reuse(self.rect);
        }
        if !self.fully_display_covered {
            return SavedRegionDecision::FallbackToSelection(
                SavedRegionInvalidation::UncoveredPixelsCannotTransform,
            );
        }
        let mut pieces = Vec::with_capacity(self.participating_displays.len());
        for saved in &self.participating_displays {
            let Some(display) = current.iter().find(|display| display.id() == saved.id()) else {
                return SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::DisplayRemoved(saved.id.clone()),
                );
            };
            if display.orientation() != saved.orientation {
                return SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::OrientationChanged(saved.id.clone()),
                );
            }
            let scale = display.scale_factor().get();
            let logical = saved.logical_intersection;
            let coordinates = (
                display.bounds().left() + (logical.left * scale).round() as i64,
                display.bounds().top() + (logical.top * scale).round() as i64,
                display.bounds().left() + (logical.right * scale).round() as i64,
                display.bounds().top() + (logical.bottom * scale).round() as i64,
            );
            let (Ok(left), Ok(top)) = (i32::try_from(coordinates.0), i32::try_from(coordinates.1))
            else {
                return SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::TranslatedRegionOutOfRange,
                );
            };
            let Ok(piece) = PhysicalRect::new(
                left,
                top,
                u32::try_from(coordinates.2 - coordinates.0).unwrap_or(0),
                u32::try_from(coordinates.3 - coordinates.1).unwrap_or(0),
            ) else {
                return SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::TranslatedRegionOutOfRange,
                );
            };
            if piece.intersection(display.bounds()) != Some(piece) {
                return SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::DisplayBoundsInsufficient(saved.id.clone()),
                );
            }
            pieces.push(piece);
        }
        exact_rectangular_union(&pieces).map_or_else(
            || {
                SavedRegionDecision::FallbackToSelection(
                    SavedRegionInvalidation::NonRectangularReconstruction,
                )
            },
            |candidate| {
                let mut saved_ids: Vec<_> = self
                    .participating_displays
                    .iter()
                    .map(|display| display.id.as_str())
                    .collect();
                let mut current_ids: Vec<_> = current
                    .iter()
                    .filter(|display| candidate.intersection(display.bounds()).is_some())
                    .map(|display| display.id().as_str())
                    .collect();
                saved_ids.sort_unstable();
                current_ids.sort_unstable();
                if saved_ids == current_ids {
                    SavedRegionDecision::Reuse(candidate)
                } else {
                    SavedRegionDecision::FallbackToSelection(
                        SavedRegionInvalidation::ParticipantSetChanged,
                    )
                }
            },
        )
    }
}

impl From<&Display> for DisplayFingerprint {
    fn from(display: &Display) -> Self {
        Self {
            id: display.id().clone(),
            bounds: display.bounds(),
            scale_factor: display.scale_factor(),
            orientation: display.orientation(),
        }
    }
}

fn normalized_topology(displays: &[Display]) -> Vec<DisplayFingerprint> {
    let mut topology: Vec<_> = displays.iter().map(DisplayFingerprint::from).collect();
    topology.sort_unstable_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
    topology
}

fn ensure_unique_display_ids(displays: &[Display]) -> Result<(), GeometryError> {
    for (index, display) in displays.iter().enumerate() {
        if displays[..index]
            .iter()
            .any(|earlier| earlier.id() == display.id())
        {
            return Err(GeometryError::DuplicateDisplayId(display.id().clone()));
        }
    }
    Ok(())
}

fn unique_primary_display(displays: &[Display]) -> Result<&Display, GeometryError> {
    let mut primary = displays.iter().filter(|display| display.is_primary());
    let display = primary
        .next()
        .ok_or(GeometryError::PrimaryDisplayUnavailable)?;
    if primary.next().is_some() {
        return Err(GeometryError::MultiplePrimaryDisplays);
    }
    Ok(display)
}

fn rect_is_contained_by(rect: PhysicalRect, bounds: PhysicalRect) -> bool {
    rect.left() >= bounds.left()
        && rect.top() >= bounds.top()
        && rect.right() <= bounds.right()
        && rect.bottom() <= bounds.bottom()
}

fn region_on_selected_display(
    rect: PhysicalRect,
    display: &Display,
) -> Result<PhysicalRect, GeometryError> {
    if rect_is_contained_by(rect, display.bounds()) {
        Ok(rect)
    } else {
        Err(GeometryError::RegionNotContainedBySingleDisplay)
    }
}

fn centered_rect(size: PhysicalSize, bounds: PhysicalRect) -> Result<PhysicalRect, GeometryError> {
    let width = size.width().min(bounds.size().width());
    let height = size.height().min(bounds.size().height());
    let x = bounds.left() + (bounds.right() - bounds.left() - i64::from(width)) / 2;
    let y = bounds.top() + (bounds.bottom() - bounds.top() - i64::from(height)) / 2;
    clamp_rect(
        PhysicalPoint::new(
            i32::try_from(x).map_err(|_| GeometryError::CoordinateOutOfRange)?,
            i32::try_from(y).map_err(|_| GeometryError::CoordinateOutOfRange)?,
        ),
        PhysicalSize::new(width, height)?,
        bounds,
    )
}

fn clamp_rect(
    origin: PhysicalPoint,
    size: PhysicalSize,
    bounds: PhysicalRect,
) -> Result<PhysicalRect, GeometryError> {
    let width = size.width().min(bounds.size().width());
    let height = size.height().min(bounds.size().height());
    let max_x = bounds.right() - i64::from(width);
    let max_y = bounds.bottom() - i64::from(height);
    let x = i64::from(origin.x).clamp(bounds.left(), max_x);
    let y = i64::from(origin.y).clamp(bounds.top(), max_y);
    PhysicalRect::new(
        i32::try_from(x).map_err(|_| GeometryError::CoordinateOutOfRange)?,
        i32::try_from(y).map_err(|_| GeometryError::CoordinateOutOfRange)?,
        width,
        height,
    )
}

fn exact_rectangular_union(pieces: &[PhysicalRect]) -> Option<PhysicalRect> {
    pieces.first()?;
    let left = pieces.iter().map(|piece| piece.left()).min()?;
    let top = pieces.iter().map(|piece| piece.top()).min()?;
    let right = pieces.iter().map(|piece| piece.right()).max()?;
    let bottom = pieces.iter().map(|piece| piece.bottom()).max()?;
    for (index, piece) in pieces.iter().enumerate() {
        if pieces[..index]
            .iter()
            .any(|earlier| earlier.intersection(*piece).is_some())
        {
            return None;
        }
    }
    let covered: u128 = pieces
        .iter()
        .map(|piece| u128::from(piece.size().width()) * u128::from(piece.size().height()))
        .sum();
    let bounding_area = u128::try_from(right - left).ok()? * u128::try_from(bottom - top).ok()?;
    if covered != bounding_area {
        return None;
    }
    PhysicalRect::new(
        i32::try_from(left).ok()?,
        i32::try_from(top).ok()?,
        u32::try_from(right - left).ok()?,
        u32::try_from(bottom - top).ok()?,
    )
    .ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedRegionDecision {
    Reuse(PhysicalRect),
    FallbackToSelection(SavedRegionInvalidation),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedRegionInvalidation {
    DisplayRemoved(DisplayId),
    OrientationChanged(DisplayId),
    DisplayBoundsInsufficient(DisplayId),
    DuplicateDisplayId,
    NonRectangularReconstruction,
    UncoveredPixelsCannotTransform,
    ParticipantSetChanged,
    TranslatedRegionOutOfRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayIntersection {
    display_id: DisplayId,
    rect: PhysicalRect,
}

impl DisplayIntersection {
    pub const fn display_id(&self) -> &DisplayId {
        &self.display_id
    }

    pub const fn rect(&self) -> PhysicalRect {
        self.rect
    }
}

/// Returns the non-empty pieces of `region` covered by attached displays.
/// Input display order is preserved so platform adapters can use stable order.
pub fn intersections_with_displays(
    region: PhysicalRect,
    displays: &[Display],
) -> Vec<DisplayIntersection> {
    displays
        .iter()
        .filter_map(|display| {
            region
                .intersection(display.bounds)
                .map(|rect| DisplayIntersection {
                    display_id: display.id.clone(),
                    rect,
                })
        })
        .collect()
}

/// Validation failures for physical display and capture geometry.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum GeometryError {
    #[error("physical size must be non-zero, got {width} by {height}")]
    ZeroSize { width: u32, height: u32 },
    #[error(
        "physical rectangle extent exceeds the coordinate range: ({x}, {y}) {width} by {height}"
    )]
    CoordinateExtentOverflow {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    #[error("scale factor must be finite and greater than zero, got {0}")]
    InvalidScaleFactor(f64),
    #[error("logical point coordinates must be finite")]
    NonFiniteLogicalPoint,
    #[error("coordinate is outside the supported physical range")]
    CoordinateOutOfRange,
    #[error("saved region does not intersect an attached display")]
    RegionOutsideDisplays,
    #[error("display identifier cannot be empty")]
    EmptyDisplayId,
    #[error("display identifier appears more than once: {0:?}")]
    DuplicateDisplayId(DisplayId),
    #[error("fixed region must be fully contained by exactly one display")]
    RegionNotContainedBySingleDisplay,
    #[error("current topology does not contain a primary display")]
    PrimaryDisplayUnavailable,
    #[error("current topology contains more than one primary display")]
    MultiplePrimaryDisplays,
    #[error("display was not found: {0:?}")]
    DisplayNotFound(DisplayId),
    #[error("boundary candidate is outside its display")]
    BoundaryOutsideDisplay,
    #[error("boundary score must be between 0 and 1000, got {0}")]
    InvalidBoundaryScore(u16),
}
