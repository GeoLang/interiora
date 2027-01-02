use std::error::Error;
use std::io::Write;

use flatgeobuf::geozero::error::Result as GeozeroResult;
use flatgeobuf::geozero::{ColumnValue, FeatureProcessor, GeomProcessor, PropertyProcessor};
use flatgeobuf::{ColumnType, FgbCrs, FgbWriter, FgbWriterOptions, GeometryType};

use crate::geometry::{Geometry, Position};
use crate::read::IndoorObjects;
use crate::select::COLUMNS;

const LAYER: &str = "indoor";
const LICENCE: &str = "© OpenStreetMap contributors, Open Database License 1.0, \
    https://www.openstreetmap.org/copyright. Made with interiora-osm, \
    https://github.com/GeoLang/interiora";

fn write_positions(writer: &mut FgbWriter, positions: &[Position]) -> GeozeroResult<()> {
    for (index, position) in positions.iter().enumerate() {
        writer.xy(position.lon, position.lat, index)?;
    }
    Ok(())
}

fn write_geometry(writer: &mut FgbWriter, geometry: &Geometry) -> GeozeroResult<()> {
    match geometry {
        Geometry::Point(position) => {
            writer.point_begin(0)?;
            writer.xy(position.lon, position.lat, 0)?;
            writer.point_end(0)
        }
        Geometry::Line(positions) => {
            writer.linestring_begin(true, positions.len(), 0)?;
            write_positions(writer, positions)?;
            writer.linestring_end(true, 0)
        }
        Geometry::Polygons(polygons) => {
            writer.multipolygon_begin(polygons.len(), 0)?;
            for (at, rings) in polygons.iter().enumerate() {
                writer.polygon_begin(false, rings.len(), at)?;
                for (index, ring) in rings.iter().enumerate() {
                    writer.linestring_begin(false, ring.len(), index)?;
                    write_positions(writer, ring)?;
                    writer.linestring_end(false, index)?;
                }
                writer.polygon_end(false, at)?;
            }
            writer.multipolygon_end(0)
        }
    }
}

pub fn write_flatgeobuf(indoor: &IndoorObjects, out: impl Write) -> Result<(), Box<dyn Error>> {
    let metadata = indoor
        .data_seconds
        .map(|seconds| format!("{{\"data_seconds\":{seconds}}}"));
    let options = FgbWriterOptions {
        write_index: true,
        // flatgeobuf writes the type of each feature of a mixed layer only with detection off
        detect_type: false,
        promote_to_multi: false,
        crs: FgbCrs {
            code: 4326,
            ..Default::default()
        },
        description: Some(LICENCE),
        metadata: metadata.as_deref(),
        ..Default::default()
    };
    let mut writer = FgbWriter::create_with_options(LAYER, GeometryType::Unknown, options)?;
    let names = || COLUMNS.iter().copied().chain(["osm"]);
    for name in names() {
        writer.add_column(name, ColumnType::String, |_, _| {});
    }
    for (index, object) in indoor.objects.iter().enumerate() {
        write_geometry(&mut writer, &object.geometry)?;
        let values = object.tags.iter().map(Option::as_deref);
        for (column, (name, value)) in names()
            .zip(values.chain([Some(object.osm.as_str())]))
            .enumerate()
        {
            if let Some(value) = value {
                writer.property(column, name, &ColumnValue::String(value))?;
            }
        }
        writer.feature_end(index as u64)?;
    }
    writer.write(out)?;
    Ok(())
}
