use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use interiora_osm::{INDOOR, PLACES, read_objects, write_flatgeobuf};

const USAGE: &str = "usage: interiora-osm <indoor|places> <input.osm.pbf> <output.fgb>";

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [layer, input, output] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let Some(selection) = [INDOOR, PLACES]
        .into_iter()
        .find(|known| known.layer == layer)
    else {
        return Err(USAGE.into());
    };
    let read = read_objects(Path::new(input), &selection)?;
    let mut out = BufWriter::new(File::create(output)?);
    write_flatgeobuf(&read, &selection, &mut out)?;
    out.flush()?;
    println!(
        "{} objects written, {} left out because parts of them are not in {input}",
        read.objects.len(),
        read.without_geometry
    );
    Ok(())
}
