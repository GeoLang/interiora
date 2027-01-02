use std::collections::{HashMap, HashSet};
use std::path::Path;

use osmpbf::{BlobDecode, BlobReader, Element, ElementReader, RelMemberType};

use crate::geometry::{Geometry, Position, joined_rings, polygons};
use crate::select::Selection;

type ColumnIndex = usize;
pub type TagsByColumn = Vec<(ColumnIndex, Box<str>)>;

pub struct OsmObject {
    /// openstreetmap type and number, such as way/123
    pub osm: String,
    pub tags: TagsByColumn,
    pub geometry: Geometry,
}

pub struct OsmObjects {
    pub objects: Vec<OsmObject>,
    pub without_geometry: usize,
    pub data_seconds: Option<i64>,
}

#[derive(Default)]
struct Selected {
    nodes: Vec<(i64, TagsByColumn, Position)>,
    ways: Vec<(i64, TagsByColumn, Vec<i64>)>,
    relations: Vec<Relation>,
}

struct Relation {
    id: i64,
    tags: TagsByColumn,
    outer: Vec<i64>,
    inner: Vec<i64>,
}

impl Selected {
    fn merged(mut self, mut other: Self) -> Self {
        self.nodes.append(&mut other.nodes);
        self.ways.append(&mut other.ways);
        self.relations.append(&mut other.relations);
        self
    }
}

fn column_values<'a>(
    columns: &[&str],
    tags: impl Iterator<Item = (&'a str, &'a str)>,
) -> TagsByColumn {
    let mut values: TagsByColumn = tags
        .filter_map(|(key, value)| {
            let column = columns.iter().position(|name| *name == key)?;
            Some((column, value.into()))
        })
        .collect();
    values.sort_by_key(|(column, _)| *column);
    values
}

fn select(element: Element, selection: &Selection) -> Selected {
    let Selection {
        columns, includes, ..
    } = selection;
    let mut selected = Selected::default();
    match element {
        Element::Node(node) if includes(&mut node.tags()) => {
            let position = Position {
                lon: node.lon(),
                lat: node.lat(),
            };
            let tags = column_values(columns, node.tags());
            selected.nodes.push((node.id(), tags, position));
        }
        Element::DenseNode(node) if includes(&mut node.tags()) => {
            let position = Position {
                lon: node.lon(),
                lat: node.lat(),
            };
            let tags = column_values(columns, node.tags());
            selected.nodes.push((node.id(), tags, position));
        }
        Element::Way(way) if includes(&mut way.tags()) => {
            let tags = column_values(columns, way.tags());
            selected.ways.push((way.id(), tags, way.refs().collect()));
        }
        Element::Relation(relation) if includes(&mut relation.tags()) => {
            let members = |role: &str| {
                relation
                    .members()
                    .filter(|member| {
                        member.member_type == RelMemberType::Way
                            && matches!(member.role(), Ok(name) if name == role)
                    })
                    .map(|member| member.member_id)
                    .collect()
            };
            selected.relations.push(Relation {
                id: relation.id(),
                tags: column_values(columns, relation.tags()),
                outer: members("outer"),
                inner: members("inner"),
            });
        }
        _ => {}
    }
    selected
}

fn append<T>(mut list: Vec<T>, mut more: Vec<T>) -> Vec<T> {
    list.append(&mut more);
    list
}

fn read_way_nodes(path: &Path, wanted: &HashSet<i64>) -> osmpbf::Result<HashMap<i64, Vec<i64>>> {
    if wanted.is_empty() {
        return Ok(HashMap::new());
    }
    let ways = ElementReader::from_path(path)?.par_map_reduce(
        |element| match element {
            Element::Way(way) if wanted.contains(&way.id()) => {
                vec![(way.id(), way.refs().collect::<Vec<i64>>())]
            }
            _ => Vec::new(),
        },
        Vec::new,
        append,
    )?;
    Ok(ways.into_iter().collect())
}

fn read_positions(path: &Path, wanted: &HashSet<i64>) -> osmpbf::Result<HashMap<i64, Position>> {
    let positions = ElementReader::from_path(path)?.par_map_reduce(
        |element| {
            let (id, lon, lat) = match element {
                Element::Node(node) => (node.id(), node.lon(), node.lat()),
                Element::DenseNode(node) => (node.id(), node.lon(), node.lat()),
                _ => return Vec::new(),
            };
            if wanted.contains(&id) {
                vec![(id, Position { lon, lat })]
            } else {
                Vec::new()
            }
        },
        Vec::new,
        append,
    )?;
    Ok(positions.into_iter().collect())
}

fn read_data_seconds(path: &Path) -> osmpbf::Result<Option<i64>> {
    for blob in BlobReader::from_path(path)? {
        if let BlobDecode::OsmHeader(header) = blob?.decode()? {
            return Ok(header.osmosis_replication_timestamp());
        }
    }
    Ok(None)
}

pub fn read_objects(path: &Path, selection: &Selection) -> osmpbf::Result<OsmObjects> {
    let data_seconds = read_data_seconds(path)?;
    let selected = ElementReader::from_path(path)?.par_map_reduce(
        |element| select(element, selection),
        Selected::default,
        Selected::merged,
    )?;
    let member_ways: HashSet<i64> = selected
        .relations
        .iter()
        .flat_map(|relation| relation.outer.iter().chain(&relation.inner))
        .copied()
        .collect();
    let way_nodes = read_way_nodes(path, &member_ways)?;
    let wanted_nodes: HashSet<i64> = selected
        .ways
        .iter()
        .map(|(_, _, nodes)| nodes)
        .chain(way_nodes.values())
        .flatten()
        .copied()
        .collect();
    let positions = read_positions(path, &wanted_nodes)?;

    // extracts of a region lack the nodes of objects that cross their border
    let line = |nodes: &[i64]| -> Option<Vec<Position>> {
        nodes
            .iter()
            .map(|node| positions.get(node).copied())
            .collect()
    };
    let rings = |ways: &[i64]| -> Option<Vec<Vec<Position>>> {
        let parts: Option<Vec<&[i64]>> = ways
            .iter()
            .map(|way| way_nodes.get(way).map(Vec::as_slice))
            .collect();
        joined_rings(parts?).iter().map(|ring| line(ring)).collect()
    };

    let mut without_geometry = 0;
    let mut objects = Vec::new();
    let mut add = |osm: String, tags, geometry: Option<Geometry>| match geometry {
        Some(geometry) => objects.push(OsmObject {
            osm,
            tags,
            geometry: if selection.as_points {
                Geometry::Point(geometry.centre_of_box())
            } else {
                geometry
            },
        }),
        None => without_geometry += 1,
    };
    for (id, tags, position) in selected.nodes {
        add(format!("node/{id}"), tags, Some(Geometry::Point(position)));
    }
    for (id, tags, nodes) in selected.ways {
        let positions = line(&nodes).filter(|positions| positions.len() > 1);
        add(format!("way/{id}"), tags, positions.map(Geometry::Line));
    }
    for relation in selected.relations {
        let polygons = rings(&relation.outer)
            .zip(rings(&relation.inner))
            .map(|(outer, inner)| polygons(outer, inner))
            .filter(|polygons| !polygons.is_empty());
        add(
            format!("relation/{}", relation.id),
            relation.tags,
            polygons.map(Geometry::Polygons),
        );
    }
    objects.sort_by(|a, b| a.osm.cmp(&b.osm));
    Ok(OsmObjects {
        objects,
        without_geometry,
        data_seconds,
    })
}
