use std::path::Path;

use flatgeobuf::{FallibleStreamingIterator, FeatureProperties, FgbReader, GeometryType};
use interiora_osm::{Geometry, INDOOR, OsmObjects, PLACES, read_objects, write_flatgeobuf};

const STATION: &str = "tests/fixtures/station.osm.pbf";

fn station() -> OsmObjects {
    read_objects(Path::new(STATION), &INDOOR).unwrap()
}

#[test]
fn indoor_objects_are_read_and_others_are_not() {
    let indoor = station();
    let names: Vec<&str> = indoor
        .objects
        .iter()
        .map(|object| object.osm.as_str())
        .collect();
    assert_eq!(names, ["node/9", "relation/30", "way/20"]);
    assert_eq!(indoor.without_geometry, 1);
    assert_eq!(indoor.data_seconds, Some(1_798_761_600));
}

#[test]
fn an_area_is_joined_from_its_ways_and_keeps_its_hole() {
    let indoor = station();
    let Geometry::Polygons(polygons) = &indoor.objects[1].geometry else {
        panic!("relation/30 is no area");
    };
    assert_eq!(polygons.len(), 1);
    assert_eq!(polygons[0].len(), 2);
    assert_eq!(polygons[0][0].len(), 5);
}

#[test]
fn the_file_gives_the_objects_of_a_box_with_their_tags() {
    let mut file = Vec::new();
    write_flatgeobuf(&station(), &INDOOR, &mut file).unwrap();

    let reader = FgbReader::open(std::io::Cursor::new(&file)).unwrap();
    assert!(reader.header().metadata().unwrap().contains("1798761600"));
    assert!(
        reader
            .header()
            .description()
            .unwrap()
            .contains("OpenStreetMap")
    );

    let mut found = reader
        .select_bbox(12.9995, 51.9995, 13.0015, 52.0015)
        .unwrap();
    let mut rooms = Vec::new();
    while let Some(feature) = found.next().unwrap() {
        rooms.push((
            feature.property::<String>("osm").unwrap(),
            feature.property::<String>("name").ok(),
            feature.geometry().unwrap().type_(),
        ));
    }
    rooms.sort();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[0].0, "relation/30");
    assert_eq!(rooms[0].2, GeometryType::MultiPolygon);
    assert_eq!(rooms[1].0, "way/20");
    assert_eq!(rooms[1].1.as_deref(), Some("Bäckerei"));
    assert_eq!(rooms[1].2, GeometryType::LineString);
}

#[test]
fn places_are_points_with_the_columns_of_places() {
    let places = read_objects(Path::new(STATION), &PLACES).unwrap();
    let names: Vec<&str> = places
        .objects
        .iter()
        .map(|place| place.osm.as_str())
        .collect();
    assert_eq!(names, ["node/9", "way/20"]);

    let mut file = Vec::new();
    write_flatgeobuf(&places, &PLACES, &mut file).unwrap();
    let mut found = FgbReader::open(std::io::Cursor::new(&file))
        .unwrap()
        .select_bbox(13.0014, 52.0014, 13.0016, 52.0016)
        .unwrap();
    let bakery = found.next().unwrap().unwrap();
    assert_eq!(bakery.property::<String>("shop").unwrap(), "bakery");
    assert_eq!(bakery.geometry().unwrap().type_(), GeometryType::Point);
    assert!(found.next().unwrap().is_none());
}
