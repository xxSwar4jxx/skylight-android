//! Screen geometry of the island on a phone. Kept apart so the tests can run
//! on a computer as well as on a device.

/// What the narrowest screen has to show: an open card and a little air.
pub const CARD: f32 = crate::views::EXPANDED_WIDTH + 16.0;
/// Air above the island when it floats. A notch has none.
pub const TOP: f32 = 8.0;
/// How far an island that may not lie over the status bar still reaches into it,
/// in DIPs. Seen, but not touched there, so most of a closed one stays below.
pub const REACH: f32 = 10.0;

/// The screen as Android tells about it, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub size: (i32, i32),
    pub density: f32,
    /// Height of the status bar, or 0 while there is none.
    pub status: i32,
    /// The camera in the middle of the top edge: how wide it is, where its middle
    /// is from the top, and how far down it goes. All 0 without one there.
    pub hole: (i32, i32, i32),
    /// The window may lie over the status bar too.
    pub over: bool,
    pub rate: f32,
    /// The narrowest this phone gets, in dp. One that folds has two screens, and
    /// what is drawn fits both.
    pub narrow: f32,
    /// How large the user wants it, where 1 is usual.
    pub zoom: f32,
}

impl Display {
    /// Pixels for one DIP: as many as for everything else on the phone, or fewer
    /// where an open card would not fit.
    pub fn scale(&self) -> f32 {
        let side = self.size.0.min(self.size.1) as f32;
        let most = side.min(self.narrow * self.density) / CARD;
        (self.density * self.zoom).min(most).max(0.5)
    }

    /// Width of the screen in DIPs, as it is held now.
    pub fn wide(&self) -> f32 {
        self.size.0 as f32 / self.scale()
    }

    /// Behind a camera housing this wide nothing of the island could be read.
    pub fn broad(&self) -> bool {
        self.hole.0 as f32 > 72.0 * self.density
    }

    /// The camera to put things beside, where the window lies around it.
    pub fn camera(&self) -> Option<crate::views::Camera> {
        let dips = |v: i32| v as f32 / self.scale();
        // With some black around the glass, as phones have it too.
        (self.over && self.hole.2 > 0).then(|| crate::views::Camera { width: (dips(self.hole.0) + 14.0).max(44.0), height: dips(self.hole.2) + 4.0 })
    }

    /// Where the window starts, from the top of the screen.
    pub fn down(&self, notch: bool) -> i32 {
        let px = |v: f32| (v * self.scale()).round() as i32;
        // As high as it goes without being cut off.
        let least = -px(TOP - 2.0);
        match (self.over, notch) {
            (true, false) if self.broad() => self.hole.2 - px(TOP - 3.0),
            (true, true) => 0,
            // In the middle of the camera, so it looks like a part of the island.
            (true, false) if self.hole.1 > 0 => (self.hole.1 - px(TOP + crate::views::PILL / 2.0)).max(least),
            (true, false) => ((self.status - px(crate::views::PILL)) / 2 - px(TOP)).max(least),
            (false, true) => self.status,
            (false, false) => (self.status - px(TOP + REACH)).max(least),
        }
    }
}

/// Pictures a second on a display with this rate, so that each stays equally long.
pub fn beat(rate: f32) -> f32 {
    let rate = if rate.is_finite() && rate >= 30.0 { rate } else { 60.0 };
    if rate > 100.0 { rate / (rate / 72.0).ceil() } else { rate }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone(size: (i32, i32), density: f32) -> Display {
        let narrow = size.0.min(size.1) as f32 / density;
        Display { size, density, status: (24.0 * density) as i32, hole: (0, 0, 0), over: true, rate: 60.0, narrow, zoom: 1.0 }
    }

    #[test]
    fn a_card_fits_every_screen() {
        for (size, density) in [
            ((320, 480), 1.0), ((480, 800), 1.5), ((720, 1280), 2.0), ((1080, 1920), 3.0), ((1080, 2400), 2.625),
            ((1440, 3200), 4.0), ((1080, 2640), 3.0), ((800, 1280), 1.0), ((1600, 2560), 2.0), ((2208, 1840), 2.5),
        ] {
            let mut d = phone(size, density);
            for zoom in [0.7, 1.0, 1.4] {
                d.zoom = zoom;
                assert!(d.wide() >= CARD - 0.01, "{size:?} {zoom}");
                assert!(d.scale() <= density * zoom + 0.01);
            }
        }
    }

    #[test]
    fn a_fold_keeps_its_scale() {
        let mut d = phone((904, 2316), 2.6);
        let before = d.scale();
        d.size = (1812, 2176);
        assert_eq!(d.scale(), before);
    }

    #[test]
    fn it_stays_on_the_screen() {
        let mut d = phone((1080, 2400), 2.625);
        let top = |d: &Display| d.down(false) as f32 + TOP * d.scale();
        for hole in [0, 20, 40, 70] {
            d.hole = (60, hole, hole * 2);
            assert!(top(&d) >= 0.0, "{hole}");
            assert_eq!(d.camera().is_some(), hole > 0);
        }
        // Clear of a wide one.
        d.hole = (400, 45, 90);
        assert!(top(&d) >= 90.0);
        let camera = d.camera().unwrap();
        assert!(camera.width * d.scale() >= 400.0 && camera.height * d.scale() >= 90.0);
        // Below the status bar there is none.
        d.over = false;
        assert!(d.camera().is_none());
        // Up into the status bar, with enough below it to touch.
        assert!(top(&d) >= 0.0 && top(&d) < d.status as f32);
        assert!(top(&d) + crate::views::PILL * d.scale() - d.status as f32 >= 20.0 * d.scale());
    }

    #[test]
    fn beats_are_even() {
        for (rate, want) in [(60.0, 60.0), (90.0, 90.0), (120.0, 60.0), (144.0, 72.0), (165.0, 55.0), (0.0, 60.0), (24.0, 60.0)] {
            assert_eq!(beat(rate), want);
        }
    }
}
