//! Budgeted path construction for untrusted page content streams.

use crate::geom::Point;
use crate::path::Path;
use crate::{Error, Result};
use core::ops::{Deref, DerefMut};

/// Most subpaths or segments one content-stream path may retain before painting.
pub(crate) const MAX_PATH_SUBPATHS: usize = 65_536;
pub(crate) const MAX_PATH_SEGMENTS: usize = 65_536;

/// A content-stream path with O(1) budget checks. The public [`Path`] remains
/// an infallible geometry value for fonts and other internal constructors.
pub(crate) struct ContentPath {
    path: Path,
    segments: usize,
}

impl ContentPath {
    pub(crate) fn new() -> Self {
        Self {
            path: Path::new(),
            segments: 0,
        }
    }

    fn check_subpath(&self) -> Result<()> {
        if self.path.subpaths.len() >= MAX_PATH_SUBPATHS {
            return Err(Error::TooMany {
                what: "path subpaths",
                limit: MAX_PATH_SUBPATHS,
            });
        }
        Ok(())
    }

    fn check_segments(&self, additional: usize) -> Result<()> {
        if self
            .segments
            .checked_add(additional)
            .is_none_or(|total| total > MAX_PATH_SEGMENTS)
        {
            return Err(Error::TooMany {
                what: "path segments",
                limit: MAX_PATH_SEGMENTS,
            });
        }
        Ok(())
    }

    pub(crate) fn move_to(&mut self, point: Point) -> Result<()> {
        self.check_subpath()?;
        self.path.move_to(point);
        Ok(())
    }

    fn check_segment(&self) -> Result<()> {
        self.check_segments(1)?;
        if self
            .path
            .subpaths
            .last()
            .is_none_or(|subpath| subpath.closed)
        {
            self.check_subpath()?;
        }
        Ok(())
    }

    pub(crate) fn line_to(&mut self, point: Point) -> Result<()> {
        self.check_segment()?;
        self.path.line_to(point);
        self.segments += 1;
        Ok(())
    }

    pub(crate) fn curve_to(&mut self, c1: Point, c2: Point, to: Point) -> Result<()> {
        self.check_segment()?;
        self.path.curve_to(c1, c2, to);
        self.segments += 1;
        Ok(())
    }

    pub(crate) fn add_rect(&mut self, x: f64, y: f64, width: f64, height: f64) -> Result<()> {
        self.check_subpath()?;
        self.check_segments(4)?;
        self.path.add_rect(x, y, width, height);
        self.segments += 4;
        Ok(())
    }
}

impl Deref for ContentPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl DerefMut for ContentPath {
    fn deref_mut(&mut self) -> &mut Path {
        &mut self.path
    }
}
