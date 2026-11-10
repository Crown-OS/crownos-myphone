use super::time::UnixMillis;

/// Where the phone was at its last position fix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy_m: u32,
    pub altitude_m: Option<i32>,
    pub fixed_at: UnixMillis,
}

const MAP_ZOOM: u8 = 17;

impl Location {
    /// The position on OpenStreetMap, for the desktop's browser.
    #[must_use]
    pub fn map_url(&self) -> String {
        format!(
            "https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map={MAP_ZOOM}/{lat:.6}/{lon:.6}",
            lat = self.latitude,
            lon = self.longitude,
        )
    }

    /// "51.50073° N, 0.12463° W".
    #[must_use]
    pub fn coordinates(&self) -> String {
        let (north, east) = (self.latitude >= 0.0, self.longitude >= 0.0);
        format!(
            "{:.5}° {}, {:.5}° {}",
            self.latitude.abs(),
            if north { 'N' } else { 'S' },
            self.longitude.abs(),
            if east { 'E' } else { 'W' },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG_BEN: Location = Location {
        latitude: 51.500_729,
        longitude: -0.124_631,
        accuracy_m: 12,
        altitude_m: None,
        fixed_at: UnixMillis(0),
    };

    #[test]
    fn the_map_link_centres_on_the_fix() {
        assert_eq!(
            BIG_BEN.map_url(),
            "https://www.openstreetmap.org/?mlat=51.500729&mlon=-0.124631#map=17/51.500729/-0.124631"
        );
    }

    #[test]
    fn coordinates_read_with_hemispheres() {
        assert_eq!(BIG_BEN.coordinates(), "51.50073° N, 0.12463° W");
    }
}
