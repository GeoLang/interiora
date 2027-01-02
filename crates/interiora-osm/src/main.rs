use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use interiora_osm::{read_indoor, write_flatgeobuf};

const USAGE: &str = "usage: interiora-osm <input.osm.pbf> <output.fgb>";

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let indoor = read_indoor(Path::new(input))?;
    let mut out = BufWriter::new(File::create(output)?);
    write_flatgeobuf(&indoor, &mut out)?;
    out.flush()?;
    println!(
        "{} objects written, {} left out because parts of them are not in {input}",
        indoor.objects.len(),
        indoor.without_geometry
    );
    Ok(())
}
