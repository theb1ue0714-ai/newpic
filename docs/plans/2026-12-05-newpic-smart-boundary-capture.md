# NewPic Smart Boundary Capture Implementation Plan

> **For Claude:** Use `${SUPERPOWERS_SKILLS_ROOT}/skills/collaboration/executing-plans/SKILL.md` to implement this plan task-by-task.

**Goal:** Upgrade NewPic F7 region capture with an original Smart Boundary Assist that detects rectangular visual blocks before the overlay appears, previews the best candidate, and snaps a manual drag to nearby edges without weakening the existing free-selection workflow.

**Architecture:** Capture one transient display frame before revealing the F7 overlay, run a bounded pure-Rust rectangular-boundary detector, and send only physical rectangle candidates to the per-display overlay. The TypeScript overlay converts candidates into display-local logical coordinates and applies deterministic hover/click/drag snapping; `Alt` temporarily disables assistance and every detector or capability failure falls back to the current raw F7 behavior. F8 stores the final confirmed F7 rectangle as today, while F9 and F10 remain unchanged.

**Tech Stack:** Rust 1.99 / Edition 2021 workspace, existing `image` and `newpic-platform` pixel contracts, Tauri 2.12, React 19, TypeScript 7, Vitest 5, Windows Graphics Capture/GDI through the existing adapter, macOS ScreenCaptureKit, Linux X11/Wayland capability reporting.

**Research basis:** `research/picpick/2026-12-05-v7.7-auto-edge-detection.md`

---

## Product position and clean-room boundary

NewPic is not a PicPick fork or reimplementation of proprietary internals. The approved product specification describes a clean-room application that learned from a supplied PicPick workflow, while its Rust/Tauri capture engine, overlay, settings model, branding, and assets are original.

The reference feature was publicly announced in PicPick 7.7.0 as `Auto Edge Detection for region capture`; PicPick 7.7.1 is the current stable release. Public documentation does not disclose the algorithm. This plan therefore defines NewPic behavior independently and prohibits copying PicPick code, resources, screenshots, strings, icons, colors, or inferred internals.

## Approved user behavior

1. F7 still opens immediately as a free rectangular selection overlay.
2. Before dragging, the best rectangular block under the pointer may be shown as a subtle NewPic-blue dashed outline.
3. A click or a drag shorter than 4 logical pixels selects the highlighted candidate when one exists; otherwise it produces the current minimum raw selection behavior.
4. During an ordinary drag, each side of the raw rectangle may snap to a candidate edge within 8 logical pixels. The algorithm must never move an edge farther than the threshold.
5. Candidate choice is deterministic: nearest edge distance, then greater overlap with the raw rectangle, then smaller candidate area, then stable rectangle ordering.
6. Holding `Alt` shows and completes the exact raw rectangle with all snapping disabled. Releasing `Alt` resumes assistance.
7. Pointer-up keeps the existing F7 contract: it immediately completes the adjusted rectangle. No extra confirmation click is added.
8. Escape cancels without capture and without changing F8 history.
9. Candidate detection failure, timeout, unsupported platform, empty result, or stale display topology silently falls back to the existing raw F7 selector and records only a sanitized diagnostic reason.
10. The feature is enabled by default after migration, can be disabled in Capture settings, and honors `prefers-reduced-motion` by using no animated outline transitions.

## Explicit non-goals

- No OCR, semantic understanding, accessibility-tree scraping, object recognition, or AI model.
- No PicPick-compatible threshold or pixel-for-pixel appearance promise.
- No captured pixels, candidate thumbnails, window titles, control text, or application names in IPC, logs, analytics, fixtures, or persistent settings.
- No changes to F9 movable/resizable geometry, F10 active-window capture, editor features, scrolling capture, or recording.
- No new OpenCV/native computer-vision dependency for the first implementation.

## Performance and privacy budgets

- Candidate scan input is downscaled so its longest edge is at most 1,920 pixels while preserving aspect ratio.
- Detection returns at most 256 rectangles per display.
- Reject candidates smaller than 16×16 physical pixels or larger than 98% of the display unless it is the only candidate.
- Detector target: p95 under 35 ms for one 1920×1080 display and under 90 ms for one 3840×2160 display on `win-vibe`; these are manual performance gates, not flaky unit-test assertions.
- The pre-overlay frame and intermediate gradient buffers are dropped before overlay reveal. Only validated rectangles remain.
- Failure to meet the time budget must not delay F7 beyond the existing overlay startup watchdog; use an empty candidate list when the bounded task times out.

---

### Task 1: Complete the clean-room behavior gate and amend the approved specification

**Files:**
- Modify: `research/picpick/2026-12-05-v7.7-auto-edge-detection.md`
- Create: `research/fixtures/smart-boundary-test-pattern.html`
- Modify: `docs/superpowers/specs/2026-10-22-newpic-design.md`
- Modify: `docs/testing/manual-release-matrix.md`

**Step 1: Create an independent test pattern**

Use `apply_patch` to create a local HTML fixture containing nested rectangles, cards, buttons, split panes, 1px and 2px borders, low-contrast blocks, shadows, partial off-screen blocks, an image-like gradient, and an empty canvas. Use only NewPic-created CSS and labels.

**Step 2: Run the black-box observation on win-vibe**

Use a legitimately installed official PicPick 7.7.1. Record version, official acquisition URL, installer SHA-256 if a binary is newly obtained, Windows build, DPI, display topology, exact procedure, and sanitized outcomes. Do not commit screenshots, installers, extracted assets, dumps, or copied UI text.

Expected: the research note clearly separates official facts, user observations, measured black-box behavior, inference, and unresolved cases. If PicPick is unavailable, mark the matrix pending and continue from the independently approved behavior above rather than guessing parity.

**Step 3: Amend the product specification**

Add Smart Boundary Assist to F7, including fallback, privacy, modifier, threshold, settings, and platform limitations. Explicitly state that the current request approves only this behavior extension and not PicPick cloning.

**Step 4: Extend the manual matrix before production code**

Add checks for candidate hover, click/small-drag selection, four-edge snapping, `Alt` bypass, nested candidate priority, raw fallback, mixed DPI, negative origins, and zero change to F8/F9 behavior.

**Step 5: Verify repository policy**

Run:

```bash
bash scripts/check-repo-contract.sh
git diff --check
```

Expected: both commands exit 0 and no proprietary material is present.

**Step 6: Commit**

```bash
git add research/picpick research/fixtures docs/superpowers/specs/2026-10-22-newpic-design.md docs/testing/manual-release-matrix.md
git commit -m "docs: specify smart F7 boundary assistance"
```

---

### Task 2: Add the platform-neutral boundary candidate contract

**Files:**
- Modify: `crates/newpic-platform/src/geometry.rs`
- Modify: `crates/newpic-platform/src/lib.rs`
- Modify: `crates/newpic-platform/tests/geometry.rs`

**Step 1: Write failing validation tests**

Add tests for:

```rust
#[test]
fn boundary_candidate_requires_a_non_zero_rect_inside_one_display() {
    let display = display("main", 0, 0, 1920, 1080, 1.0);
    assert!(BoundaryCandidate::new(
        PhysicalRect::new(100, 80, 640, 480).unwrap(),
        &display,
        900,
    ).is_ok());
    assert!(BoundaryCandidate::new(
        PhysicalRect::new(1900, 100, 100, 100).unwrap(),
        &display,
        900,
    ).is_err());
}
```

Also cover negative display origins, score bounds, duplicate rectangles, deterministic sort order, max candidate truncation, overflowing extents, and candidates spanning displays.

**Step 2: Run RED**

```bash
cargo test -p newpic-platform --test geometry boundary_candidate -- --nocapture
```

Expected: compile failure because `BoundaryCandidate` and the normalization helper do not exist.

**Step 3: Implement the minimal contract**

Add validated types:

```rust
pub struct BoundaryCandidate {
    rect: PhysicalRect,
    score_millis: u16,
}

pub fn normalize_boundary_candidates(
    display: &Display,
    candidates: impl IntoIterator<Item = BoundaryCandidate>,
    limit: usize,
) -> Result<Vec<BoundaryCandidate>, GeometryError>;
```

Keep detection provenance out of the public DTO. The overlay needs only geometry and a normalized score. Sort by score descending, area ascending, then `(x, y, width, height)`.

**Step 4: Run GREEN**

```bash
cargo test -p newpic-platform --test geometry
cargo test -p newpic-platform
```

Expected: all pass.

**Step 5: Commit**

```bash
git add crates/newpic-platform
git commit -m "feat: model F7 boundary candidates"
```

---

### Task 3: Build a bounded pure-Rust rectangular edge detector

**Files:**
- Create: `crates/newpic-core/src/boundary.rs`
- Modify: `crates/newpic-core/src/lib.rs`
- Create: `crates/newpic-core/tests/boundary_detection.rs`
- Create: `crates/newpic-core/tests/fixtures/boundary_patterns.rs`

**Step 1: Write synthetic-image tests first**

Generate RGBA fixtures in code rather than committing captured pixels. Test a single bordered panel, nested cards, adjacent panes, low contrast, shadow-only edges, noisy photo-like pixels, partial rectangles, one-pixel lines, negative virtual origins, and 125%/150% scale mapping.

Core acceptance example:

```rust
#[test]
fn detects_nested_rectangles_and_orders_the_tighter_block_first() {
    let image = nested_cards_rgba(800, 600);
    let found = detect_rectangular_boundaries(&image, BoundaryDetectionConfig::default()).unwrap();
    assert_eq!(found[0].rect(), rect(220, 140, 240, 160));
    assert!(found.iter().any(|candidate| candidate.rect() == rect(100, 80, 600, 420)));
}
```

**Step 2: Run RED**

```bash
cargo test -p newpic-core --test boundary_detection -- --nocapture
```

Expected: compile failure because the detector module does not exist.

**Step 3: Implement the detector without a new CV dependency**

Implement these bounded stages:

1. Validate RGBA stride and dimensions through existing `CapturedImage` accessors.
2. Downscale luminance to the configured maximum edge while retaining physical scale metadata.
3. Compute horizontal and vertical local contrast with integer gradients.
4. Merge contiguous line runs with a small gap tolerance.
5. Pair compatible horizontal and vertical runs into closed rectangular candidates.
6. Score closure, average contrast, edge coverage, and size; penalize nearly-full-display and duplicate/nested noise.
7. Scale rectangles back to physical display coordinates with outward rounding.
8. Normalize and cap through the platform contract.

Check a cancellation/deadline token between stages. Return `Ok(Vec::new())` for a deadline expiration; do not block F7.

**Step 4: Run GREEN and deterministic repetition**

```bash
cargo test -p newpic-core --test boundary_detection
cargo test -p newpic-core
for i in 1 2 3; do cargo test -p newpic-core --test boundary_detection; done
```

Expected: all pass with identical candidate ordering.

**Step 5: Commit**

```bash
git add crates/newpic-core
git commit -m "feat: detect rectangular capture boundaries"
```

---

### Task 4: Add settings migration and capability diagnostics

**Files:**
- Modify: `crates/newpic-core/src/settings.rs`
- Create: `crates/newpic-core/tests/fixtures/settings-schema-2.json`
- Modify: `crates/newpic-core/tests/settings.rs`
- Modify: `crates/newpic-platform/src/capabilities.rs`
- Modify: `apps/newpic/src/api/newpic.ts`
- Modify: `apps/newpic/src/pages/CapturePage.tsx`
- Modify: `apps/newpic/src/App.test.tsx`
- Modify: `apps/newpic/src-tauri/src/diagnostics.rs`

**Step 1: Write failing migration and UI tests**

Require schema v3 to add:

```rust
pub struct BoundaryAssistSettings {
    pub enabled: bool,
}
```

Migration from schema v2 must preserve all existing values and default `enabled` to `true`. UI tests must find a Korean-labelled `스마트 경계 맞춤` switch and explanatory text that raw F7 remains available with `Alt`.

**Step 2: Run RED**

```bash
cargo test -p newpic-core --test settings boundary_assist -- --nocapture
npm test --workspace=@newpic/desktop -- App.test.tsx
```

Expected: Rust schema assertions and UI queries fail.

**Step 3: Implement minimal migration, UI, and diagnostics**

- Bump `CURRENT_SCHEMA_VERSION` from 2 to 3.
- Add schema-2 migration fixture and validate unknown-future-schema preservation.
- Add the Capture page switch using existing `SettingRow` and `Switch`; do not introduce new styling.
- Report `supported` on Windows when the pre-overlay display snapshot is available, `limited` on macOS/X11 until native manual checks pass, and `unsupported` on Wayland sessions that require an interactive portal per capture.
- Do not expose candidate rectangles or captured content in Diagnostics.

**Step 4: Run GREEN**

```bash
cargo test -p newpic-core --test settings
npm test --workspace=@newpic/desktop
npm run typecheck --workspace=@newpic/desktop
```

Expected: all pass.

**Step 5: Commit**

```bash
git add crates/newpic-core crates/newpic-platform apps/newpic/src apps/newpic/src-tauri/src/diagnostics.rs
git commit -m "feat: configure smart boundary assistance"
```

---

### Task 5: Prepare candidates before revealing an F7 overlay

**Files:**
- Modify: `apps/newpic/src-tauri/src/app_state.rs`
- Modify: `apps/newpic/src-tauri/src/commands.rs`
- Modify: `apps/newpic/src-tauri/src/overlay.rs`
- Modify: `apps/newpic/src-tauri/src/lib.rs`
- Modify: `apps/newpic/src-tauri/tests/overlay_state.rs`
- Modify: `apps/newpic/src-tauri/tests/overlay_windowing.rs`

**Step 1: Write failing coordinator tests**

Cover:

- F7 with enabled assistance captures each display before overlay construction and attaches only that display's candidates.
- F7 fallback from invalid F8 also gets candidates.
- Disabled assistance makes no pre-capture request.
- F9 never requests candidates.
- Detector error and timeout still reveal the overlay with an empty list.
- Candidate coordinates with negative origins remain physical until `OverlayInfo` serialization.
- Overlay startup watchdog still owns the overall timeout.

**Step 2: Run RED**

```bash
cargo test -p newpic-desktop --test overlay_state boundary -- --nocapture
cargo test -p newpic-desktop --test overlay_windowing boundary -- --nocapture
```

Expected: failures because selection requests and overlay info contain no candidate data.

**Step 3: Implement the bounded pre-overlay path**

- Add `snap_enabled` and per-display `Vec<BoundaryCandidate>` to the in-memory selection session, not persistent F8/F9 state.
- Obtain raw display captures through a dedicated internal AppState method that bypasses file/clipboard delivery.
- Run detector work on a blocking worker with a cancellation deadline.
- Drop frames and gradient buffers before `reveal_overlays`.
- Extend `OverlayInfo` with `snap_enabled` and `snap_candidates: Vec<PhysicalRectDto>`.
- Do not add a command that returns pixels to JavaScript.
- Keep the ready barrier and orphaned-overlay recovery unchanged.

**Step 4: Run GREEN**

```bash
cargo test -p newpic-desktop --test overlay_state
cargo test -p newpic-desktop --test overlay_windowing
cargo test -p newpic-desktop
```

Expected: all pass.

**Step 5: Commit**

```bash
git add apps/newpic/src-tauri
git commit -m "feat: prepare F7 snap candidates before overlay"
```

---

### Task 6: Implement deterministic hover and drag snapping in the overlay

**Files:**
- Create: `apps/newpic/src/overlay/snapping.ts`
- Create: `apps/newpic/src/overlay/snapping.test.ts`
- Modify: `apps/newpic/src/overlay/selection.ts`
- Modify: `apps/newpic/src/overlay/selection.test.ts`
- Modify: `apps/newpic/src/overlay/Overlay.tsx`
- Modify: `apps/newpic/src/overlay/Overlay.test.tsx`
- Modify: `apps/newpic/src/overlay/overlay.css`

**Step 1: Write pure snapping tests**

Test:

- no candidates returns the exact raw rectangle
- one edge within 8 logical pixels snaps and an edge at 9 does not
- four edges can snap independently to the same candidate
- nested candidate tie-breaking follows the approved deterministic order
- `Alt` returns raw geometry and clears the highlighted candidate
- candidates on another display never participate
- reverse-direction drags normalize before snapping
- click/short drag selects the pointer-containing candidate
- physical/logical conversion at 125%, 150%, and 200% DPI has outward-safe rounding

**Step 2: Run RED**

```bash
npm test --workspace=@newpic/desktop -- snapping.test.ts selection.test.ts
```

Expected: compile failure because `snapping.ts` and reducer actions do not exist.

**Step 3: Implement the pure helper**

Expose functions equivalent to:

```ts
rankCandidateAtPoint(point, candidates): BoundaryCandidate | undefined;
snapFreeRect(raw, candidates, threshold, disabled): SnapResult;
```

Keep them independent of React and Tauri so every geometry rule is unit tested.

**Step 4: Integrate overlay interaction**

- Convert physical candidates to display-local logical rectangles once during `LOAD_OVERLAY`.
- Track raw and adjusted rectangles separately; the dimension badge displays adjusted physical size.
- Show one dashed hint outline before drag and one solid NewPic-blue selection outline during drag.
- Add `keydown`/`keyup` handling for `Alt`; prevent no browser shortcuts other than the existing overlay-scoped behavior.
- Keep pointer-up completion and Escape cancellation exactly as before.
- Add semantic status text for keyboard/screen-reader users without announcing every pointer-move rectangle.
- Use no animation when reduced motion is requested.

**Step 5: Run GREEN**

```bash
npm test --workspace=@newpic/desktop
npm run typecheck --workspace=@newpic/desktop
npm run build --workspace=@newpic/desktop
```

Expected: all pass and the overlay bundle builds.

**Step 6: Commit**

```bash
git add apps/newpic/src/overlay
git commit -m "feat: snap F7 selection to detected boundaries"
```

---

### Task 7: Protect F8/F9 contracts and privacy under integration tests

**Files:**
- Modify: `apps/newpic/src-tauri/tests/overlay_state.rs`
- Modify: `apps/newpic/src-tauri/tests/overlay_windowing.rs`
- Modify: `crates/newpic-core/tests/pipeline.rs`
- Modify: `scripts/check-repo-contract.sh`
- Modify: `docs/architecture/clean-room-policy.md`

**Step 1: Add failing regression tests**

Prove that:

- F7 stores the final snapped rectangle as F8 history only after successful completion.
- `Alt` completion stores the raw rectangle.
- Escape stores neither raw nor candidate geometry.
- F9 state and schema remain unchanged by candidate generation and F7 completion.
- overlay failure releases transient frames and candidates.
- logs and serialized settings never contain pixel buffers or candidate lists.

**Step 2: Run RED**

```bash
cargo test -p newpic-desktop --test overlay_state snap_history -- --nocapture
cargo test -p newpic-core --test pipeline boundary_privacy -- --nocapture
```

Expected: at least the new privacy/history assertions fail before guards are added.

**Step 3: Add minimal guards and contract checks**

- Add explicit redaction/Debug rules where transient frame structs cross task boundaries.
- Extend the repository contract script to reject committed PicPick binaries, common installer extensions under `research/picpick`, and any raw capture fixture outside generated test pixels.
- Clarify that sanitized rectangle coordinates from a synthetic fixture are allowed, but coordinates from private user content must not be committed.

**Step 4: Run GREEN and repository policy**

```bash
cargo test -p newpic-desktop --test overlay_state
cargo test -p newpic-core --test pipeline
bash scripts/check-repo-contract.sh
```

Expected: all pass.

**Step 5: Commit**

```bash
git add apps/newpic/src-tauri/tests crates/newpic-core/tests scripts/check-repo-contract.sh docs/architecture/clean-room-policy.md
git commit -m "test: guard smart boundary capture contracts"
```

---

### Task 8: Run native acceptance, performance, and release gates

**Files:**
- Modify: `docs/testing/manual-release-matrix.md`
- Create: `docs/testing/smart-boundary-acceptance.md`
- Modify: `README.md`
- Modify: `docs/release/known-platform-limitations.md`

**Step 1: Run the full automated suite**

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
npm test --workspace=@newpic/desktop
npm run typecheck --workspace=@newpic/desktop
npm run build --workspace=@newpic/desktop
bash scripts/check-repo-contract.sh
git diff --check
```

Expected: every command exits 0.

**Step 2: Run Windows 11 acceptance on win-vibe**

Build/install the unsigned development artifact and test at least:

- 20 consecutive F7 starts and cancels with no orphaned overlay
- 20 captures across native Settings/File Explorer/browser synthetic fixture
- click, short drag, ordinary drag, reverse drag, four-edge snap, and `Alt` bypass
- high/low contrast and photo-like areas
- 100%, 125%, and 150% scaling
- two-monitor mixed-DPI and negative-origin layouts if available
- F8 repeats the final F7 rectangle
- F9 saved position/size remains unchanged
- no candidate or pixel data in logs/settings
- p95 detector and overlay startup measurements against the performance budget

Record only sanitized geometry, timing, pass/fail, OS build, artifact SHA-256, and tester/date.

**Step 3: Run macOS and Linux gates without overclaiming**

- CI must build on Windows, macOS Intel/Apple Silicon, and Ubuntu.
- Run native interactive checks only where a graphical host is available.
- Mark macOS/X11/Wayland manual rows pending when not executed; do not claim cross-platform runtime support from compilation alone.
- On unsupported Wayland paths, confirm F7 raw portal behavior still works and Diagnostics explains Smart Boundary Assist as unavailable.

**Step 4: Update user documentation**

Document Smart Boundary Assist, `Alt` bypass, supported platforms, privacy behavior, and raw fallback. Do not mention PicPick in marketing copy; the comparison belongs only in clean-room research and development history.

**Step 5: Final verification and commit**

```bash
git status --short
git diff --check
git diff --name-only
```

Expected: only planned NewPic source, tests, and documentation are changed; no installers, captured pixels, signing files, secrets, or REA artifacts are tracked.

```bash
git add README.md docs/testing docs/release/known-platform-limitations.md
git commit -m "docs: document smart F7 boundary capture"
```

---

## Final acceptance criteria

- F7 opens reliably and raw free selection still works when assistance is disabled, unavailable, empty, or timed out.
- A nearby rectangular block is previewed and selected deterministically without moving any edge more than the approved threshold.
- Holding `Alt` produces the exact unsnapped rectangle.
- Pointer-up remains the only F7 confirmation gesture; Escape remains cancellation.
- F8 repeats the final completed F7 rectangle, whether snapped or raw.
- F9 persistence, move/resize, Enter confirmation, and F8/F9 history separation remain unchanged.
- No pixel buffer or private screen content leaves the native process, is logged, or is persisted.
- Automated checks pass; Windows 11 manual acceptance passes before a release tag is created.
- Platforms not manually tested remain explicitly pending or limited.

## Execution handoff

Plan complete and saved to `docs/plans/2026-12-05-newpic-smart-boundary-capture.md`.

Recommended execution: create a dedicated `feature/newpic-smart-boundary` worktree, execute tasks sequentially with TDD and per-task commits, and pause after Task 1 if the PicPick 7.7.1 black-box observation contradicts the independently approved behavior in this plan.

