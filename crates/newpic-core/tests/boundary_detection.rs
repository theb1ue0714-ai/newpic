use newpic_core::boundary::{detect_rectangular_boundaries, BoundaryDetectionConfig};
use newpic_platform::capture::{CaptureProvenance, CaptureScaleMetadata, CapturedImage};
use newpic_platform::geometry::{
    Display, DisplayId, DisplayOrientation, PhysicalRect, ScaleFactor,
};

fn display(width: u32, height: u32) -> Display {
    Display::new(
        DisplayId::new("fixture").unwrap(),
        PhysicalRect::new(-100, 40, width, height).unwrap(),
        ScaleFactor::new(1.0).unwrap(),
        true,
        DisplayOrientation::Landscape,
    )
}

fn fixture(width: u32, height: u32, blocks: &[(u32, u32, u32, u32, [u8; 3])]) -> CapturedImage {
    let mut rgba = vec![0_u8; (width * height * 4) as usize];
    for px in rgba.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[8, 9, 10, 255]);
    }
    for &(x, y, w, h, color) in blocks {
        for yy in y..y + h {
            for xx in x..x + w {
                let index = ((yy * width + xx) * 4) as usize;
                rgba[index..index + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
    }
    CapturedImage::new(
        width,
        height,
        (width * 4) as usize,
        rgba,
        CaptureScaleMetadata::uniform(ScaleFactor::new(1.0).unwrap()),
        CaptureProvenance::Display(DisplayId::new("fixture").unwrap()),
    )
    .unwrap()
}

#[test]
fn detects_uniform_rectangular_blocks_in_stable_order() {
    let image = fixture(
        320,
        220,
        &[
            (20, 20, 280, 180, [25, 28, 32]),
            (70, 60, 100, 80, [70, 80, 100]),
            (190, 60, 80, 80, [130, 70, 50]),
        ],
    );
    let found = detect_rectangular_boundaries(
        &image,
        &display(320, 220),
        BoundaryDetectionConfig::default(),
    )
    .unwrap();
    assert!(found
        .iter()
        .any(|candidate| candidate.rect() == PhysicalRect::new(-30, 100, 100, 80).unwrap()));
    assert!(found
        .iter()
        .any(|candidate| candidate.rect() == PhysicalRect::new(90, 100, 80, 80).unwrap()));
    assert_eq!(
        found,
        detect_rectangular_boundaries(
            &image,
            &display(320, 220),
            BoundaryDetectionConfig::default()
        )
        .unwrap()
    );
}

#[test]
fn ignores_noise_and_tiny_components() {
    let mut image = fixture(80, 60, &[]);
    let mut rgba = image.clone().into_rgba();
    for (index, byte) in rgba.iter_mut().enumerate() {
        *byte = ((index * 73) % 251) as u8;
    }
    image = CapturedImage::new(
        80,
        60,
        320,
        rgba,
        CaptureScaleMetadata::uniform(ScaleFactor::new(1.0).unwrap()),
        CaptureProvenance::Display(DisplayId::new("fixture").unwrap()),
    )
    .unwrap();
    let found =
        detect_rectangular_boundaries(&image, &display(80, 60), BoundaryDetectionConfig::default())
            .unwrap();
    assert!(found.len() <= 4);
    assert!(found
        .iter()
        .all(|candidate| candidate.rect().size().width() >= 16));
}
