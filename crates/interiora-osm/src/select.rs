pub const COLUMNS: [&str; 17] = [
    "name",
    "ref",
    "level",
    "repeat_on",
    "indoor",
    "room",
    "highway",
    "conveying",
    "shop",
    "amenity",
    "door",
    "railway",
    "public_transport",
    "area",
    "opening_hours",
    "wheelchair",
    "website",
];

const INDOOR_VALUES: [&str; 6] = ["room", "area", "corridor", "level", "wall", "door"];

const STREET_FURNITURE: [&str; 7] = [
    "bench",
    "waste_basket",
    "vending_machine",
    "clock",
    "recycling",
    "bicycle_parking",
    "parking_space",
];

pub fn is_indoor<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> bool {
    let mut has_level = false;
    let mut needs_level = false;
    for (key, value) in tags {
        match key {
            "indoor" if INDOOR_VALUES.contains(&value) => return true,
            "highway" if value == "corridor" => return true,
            "level" => has_level = true,
            "highway" => needs_level |= value == "steps" || value == "elevator",
            "amenity" => needs_level |= !STREET_FURNITURE.contains(&value),
            "railway" | "public_transport" => needs_level |= value == "platform",
            "shop" | "door" => needs_level = true,
            _ => {}
        }
    }
    has_level && needs_level
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(tags: &[(&str, &str)]) -> bool {
        is_indoor(tags.iter().copied())
    }

    #[test]
    fn rooms_need_no_level() {
        assert!(selected(&[("indoor", "room")]));
        assert!(selected(&[("highway", "corridor")]));
        assert!(!selected(&[("indoor", "yes"), ("level", "1")]));
        assert!(!selected(&[("indoor", "no"), ("level", "1")]));
    }

    #[test]
    fn shops_stairs_and_platforms_need_a_level() {
        for tag in [
            ("shop", "bakery"),
            ("amenity", "cafe"),
            ("highway", "steps"),
            ("railway", "platform"),
            ("door", "hinged"),
        ] {
            assert!(!selected(&[tag]), "{tag:?}");
            assert!(selected(&[("level", "-1"), tag]), "{tag:?}");
        }
    }

    #[test]
    fn benches_and_footways_are_left_out() {
        assert!(!selected(&[("amenity", "bench"), ("level", "0")]));
        assert!(!selected(&[("highway", "footway"), ("level", "0")]));
    }
}
