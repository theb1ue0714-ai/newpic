use std::collections::VecDeque;

use newpic_platform::capture::CapturedImage;
use newpic_platform::geometry::{
    normalize_boundary_candidates, BoundaryCandidate, Display, GeometryError, PhysicalRect,
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundaryDetectionConfig {
    pub minimum_width: u32,
    pub minimum_height: u32,
    pub color_tolerance: u8,
    pub maximum_candidates: usize,
    pub maximum_dimension: u32,
}

impl Default for BoundaryDetectionConfig {
    fn default() -> Self {
        Self {
            minimum_width: 16,
            minimum_height: 16,
            color_tolerance: 12,
            maximum_candidates: 256,
            maximum_dimension: 1920,
        }
    }
}

#[derive(Debug, Error)]
pub enum BoundaryDetectionError {
    #[error("display snapshot dimensions do not match its physical bounds")]
    DisplaySizeMismatch,
    #[error("image layout overflow")]
    LayoutOverflow,
    #[error(transparent)]
    Geometry(#[from] GeometryError),
}

/// Detects large, nearly-uniform connected rectangular surfaces. This is an
/// original, bounded baseline detector: it deliberately favors predictable
/// UI panels over semantic guesses and returns no pixels or text.
pub fn detect_rectangular_boundaries(
    image: &CapturedImage,
    display: &Display,
    config: BoundaryDetectionConfig,
) -> Result<Vec<BoundaryCandidate>, BoundaryDetectionError> {
    if image.width() != display.bounds().size().width()
        || image.height() != display.bounds().size().height()
    {
        return Err(BoundaryDetectionError::DisplaySizeMismatch);
    }
    let longest = image.width().max(image.height());
    let step = longest.div_ceil(config.maximum_dimension.max(1)).max(1);
    let width = usize::try_from(image.width().div_ceil(step))
        .map_err(|_| BoundaryDetectionError::LayoutOverflow)?;
    let height = usize::try_from(image.height().div_ceil(step))
        .map_err(|_| BoundaryDetectionError::LayoutOverflow)?;
    let cells = width
        .checked_mul(height)
        .ok_or(BoundaryDetectionError::LayoutOverflow)?;
    let mut visited = vec![false; cells];
    let pixels = image.rgba();
    let stride = image.row_stride();
    let mut candidates = Vec::new();

    for seed_index in 0..cells {
        if visited[seed_index] {
            continue;
        }
        let seed_x = seed_index % width;
        let seed_y = seed_index / width;
        let seed = rgb_at(
            pixels,
            stride,
            seed_x * step as usize,
            seed_y * step as usize,
        );
        let mut queue = VecDeque::from([(seed_x, seed_y)]);
        visited[seed_index] = true;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (seed_x, seed_x, seed_y, seed_y);
        let mut count = 0_usize;

        while let Some((x, y)) = queue.pop_front() {
            count += 1;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            for (nx, ny) in neighbors(x, y, width, height) {
                let index = ny * width + nx;
                if !visited[index]
                    && similar(
                        seed,
                        rgb_at(pixels, stride, nx * step as usize, ny * step as usize),
                        config.color_tolerance,
                    )
                {
                    visited[index] = true;
                    queue.push_back((nx, ny));
                }
            }
        }

        let sampled_width = max_x - min_x + 1;
        let sampled_height = max_y - min_y + 1;
        let physical_x = min_x * step as usize;
        let physical_y = min_y * step as usize;
        let box_width = ((max_x + 1) * step as usize).min(image.width() as usize) - physical_x;
        let box_height = ((max_y + 1) * step as usize).min(image.height() as usize) - physical_y;
        if box_width < config.minimum_width as usize
            || box_height < config.minimum_height as usize
            || count * 100 < sampled_width * sampled_height * 72
            || sampled_width * sampled_height * 100 >= cells * 98
        {
            continue;
        }
        let origin = display.bounds().origin();
        let x = i64::from(origin.x)
            + i64::try_from(physical_x).map_err(|_| BoundaryDetectionError::LayoutOverflow)?;
        let y = i64::from(origin.y)
            + i64::try_from(physical_y).map_err(|_| BoundaryDetectionError::LayoutOverflow)?;
        let rect = PhysicalRect::new(
            i32::try_from(x).map_err(|_| BoundaryDetectionError::LayoutOverflow)?,
            i32::try_from(y).map_err(|_| BoundaryDetectionError::LayoutOverflow)?,
            u32::try_from(box_width).map_err(|_| BoundaryDetectionError::LayoutOverflow)?,
            u32::try_from(box_height).map_err(|_| BoundaryDetectionError::LayoutOverflow)?,
        )?;
        let fill_score = ((count * 1000) / (sampled_width * sampled_height)).min(1000) as u16;
        candidates.push(BoundaryCandidate::new(rect, display, fill_score)?);
    }

    Ok(normalize_boundary_candidates(
        display,
        candidates,
        config.maximum_candidates,
    )?)
}

fn rgb_at(pixels: &[u8], stride: usize, x: usize, y: usize) -> [u8; 3] {
    let index = y * stride + x * 4;
    [pixels[index], pixels[index + 1], pixels[index + 2]]
}

fn similar(a: [u8; 3], b: [u8; 3], tolerance: u8) -> bool {
    a.into_iter()
        .zip(b)
        .all(|(left, right)| left.abs_diff(right) <= tolerance)
}

fn neighbors(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> impl Iterator<Item = (usize, usize)> {
    let mut points = [(0, 0); 4];
    let mut len = 0;
    if x > 0 {
        points[len] = (x - 1, y);
        len += 1;
    }
    if x + 1 < width {
        points[len] = (x + 1, y);
        len += 1;
    }
    if y > 0 {
        points[len] = (x, y - 1);
        len += 1;
    }
    if y + 1 < height {
        points[len] = (x, y + 1);
        len += 1;
    }
    points.into_iter().take(len)
}
