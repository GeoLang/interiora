pub type Tags<'a, 'tags> = &'a mut dyn Iterator<Item = (&'tags str, &'tags str)>;

pub struct Selection {
    pub layer: &'static str,
    pub columns: &'static [&'static str],
    pub includes: fn(Tags) -> bool,
    pub as_points: bool,
}

pub const INDOOR: Selection = Selection {
    layer: "indoor",
    columns: &[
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
    ],
    includes: is_indoor,
    as_points: false,
};

pub const PLACES: Selection = Selection {
    layer: "places",
    columns: &[
        "name",
        "amenity",
        "shop",
        "tourism",
        "historic",
        "leisure",
        "highway",
        "railway",
        "opening_hours",
        "phone",
        "contact:phone",
        "website",
        "contact:website",
        "wikipedia",
        "wikidata",
        "operator",
        "brand",
        "cuisine",
        "wheelchair",
        "access",
        "fee",
        "addr:street",
        "addr:housenumber",
        "addr:postcode",
        "addr:city",
        "capacity",
        "socket:type2",
        "socket:type2_combo",
        "socket:chademo",
    ],
    includes: is_place,
    as_points: true,
};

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

pub fn is_indoor(tags: Tags) -> bool {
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

const AMENITIES: [&str; 32] = [
    "atm",
    "bank",
    "bar",
    "biergarten",
    "cafe",
    "charging_station",
    "cinema",
    "clinic",
    "college",
    "dentist",
    "doctors",
    "drinking_water",
    "fast_food",
    "food_court",
    "fuel",
    "hospital",
    "ice_cream",
    "kindergarten",
    "library",
    "parking",
    "pharmacy",
    "place_of_worship",
    "police",
    "post_box",
    "post_office",
    "pub",
    "restaurant",
    "school",
    "shelter",
    "theatre",
    "toilets",
    "university",
];

const TOURISM: [&str; 12] = [
    "apartment",
    "attraction",
    "camp_site",
    "caravan_site",
    "chalet",
    "gallery",
    "guest_house",
    "hostel",
    "hotel",
    "motel",
    "museum",
    "viewpoint",
];

pub fn is_place(tags: Tags) -> bool {
    let mut is_kind = false;
    for (key, value) in tags {
        match key {
            "access" if value == "private" || value == "no" => return false,
            "amenity" => is_kind |= AMENITIES.contains(&value),
            "tourism" => is_kind |= TOURISM.contains(&value),
            "shop" => is_kind |= value != "vacant" && value != "no",
            "historic" => is_kind |= matches!(value, "castle" | "monument" | "ruins"),
            "leisure" => is_kind |= value == "playground",
            "highway" => is_kind |= value == "bus_stop",
            "railway" => is_kind |= matches!(value, "station" | "halt" | "tram_stop"),
            _ => {}
        }
    }
    is_kind
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(tags: &[(&str, &str)]) -> bool {
        is_indoor(&mut tags.iter().copied())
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

    #[test]
    fn places_are_chosen_by_type_and_private_ones_are_left_out() {
        let chosen = |tags: &[(&str, &str)]| is_place(&mut tags.iter().copied());
        assert!(chosen(&[("amenity", "toilets")]));
        assert!(chosen(&[("shop", "bakery"), ("name", "Ground Bakery")]));
        assert!(chosen(&[("highway", "bus_stop")]));
        assert!(!chosen(&[("amenity", "bench")]));
        assert!(!chosen(&[("shop", "vacant")]));
        assert!(!chosen(&[("highway", "residential")]));
        assert!(!chosen(&[("amenity", "parking"), ("access", "private")]));
    }
}
