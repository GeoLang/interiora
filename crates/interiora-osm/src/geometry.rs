#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub lon: f64,
    pub lat: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    Point(Position),
    Line(Vec<Position>),
    /// each polygon has its outer ring first
    Polygons(Vec<Vec<Vec<Position>>>),
}

impl Geometry {
    fn positions(&self) -> Box<dyn Iterator<Item = Position> + '_> {
        match self {
            Self::Point(position) => Box::new(std::iter::once(*position)),
            Self::Line(positions) => Box::new(positions.iter().copied()),
            Self::Polygons(polygons) => Box::new(polygons.iter().flatten().flatten().copied()),
        }
    }

    pub fn centre_of_box(&self) -> Position {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for Position { lon, lat } in self.positions() {
            low = [low[0].min(lon), low[1].min(lat)];
            high = [high[0].max(lon), high[1].max(lat)];
        }
        Position {
            lon: f64::midpoint(low[0], high[0]),
            lat: f64::midpoint(low[1], high[1]),
        }
    }
}

fn is_ring<T: PartialEq>(line: &[T]) -> bool {
    line.len() > 3 && line.first() == line.last()
}

pub(crate) fn joined_rings(ways: Vec<&[i64]>) -> Vec<Vec<i64>> {
    let (closed, mut open): (Vec<_>, Vec<_>) = ways
        .into_iter()
        .filter(|way| way.len() > 1)
        .map(<[i64]>::to_vec)
        .partition(|way| is_ring(way));
    let mut rings = closed;
    while let Some(mut line) = open.pop() {
        while !is_ring(&line) {
            let end = line.last().copied();
            let Some(at) = open
                .iter()
                .position(|way| way.first().copied() == end || way.last().copied() == end)
            else {
                break;
            };
            let mut next = open.swap_remove(at);
            if next.first().copied() != end {
                next.reverse();
            }
            line.extend(next.into_iter().skip(1));
        }
        if is_ring(&line) {
            rings.push(line);
        }
    }
    rings
}

fn contains(ring: &[Position], point: Position) -> bool {
    ring.windows(2)
        .filter(|side| {
            let (a, b) = (side[0], side[1]);
            (a.lat > point.lat) != (b.lat > point.lat)
                && point.lon < (b.lon - a.lon) * (point.lat - a.lat) / (b.lat - a.lat) + a.lon
        })
        .count()
        % 2
        == 1
}

pub(crate) fn polygons(
    outer: Vec<Vec<Position>>,
    inner: Vec<Vec<Position>>,
) -> Vec<Vec<Vec<Position>>> {
    let mut polygons: Vec<Vec<Vec<Position>>> = outer.into_iter().map(|ring| vec![ring]).collect();
    for hole in inner {
        // a hole may share one corner with its outer ring
        if let Some(polygon) = polygons.iter_mut().find(|polygon| {
            let inside = hole
                .iter()
                .filter(|corner| contains(&polygon[0], **corner))
                .count();
            inside * 2 > hole.len()
        }) {
            polygon.push(hole);
        }
    }
    polygons
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(from: f64, to: f64) -> Vec<Position> {
        [(from, from), (to, from), (to, to), (from, to), (from, from)]
            .map(|(lon, lat)| Position { lon, lat })
            .to_vec()
    }

    #[test]
    fn ways_join_into_a_ring_in_either_direction() {
        let rings = joined_rings(vec![&[1, 2, 3], &[1, 5, 4], &[3, 4], &[7, 8]]);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].len(), 6);
        assert_eq!(rings[0].first(), rings[0].last());
    }

    #[test]
    fn a_hole_goes_to_the_polygon_around_it() {
        let polygons = polygons(
            vec![square(0.0, 4.0), square(10.0, 14.0)],
            vec![square(11.0, 12.0)],
        );
        assert_eq!(polygons[0].len(), 1);
        assert_eq!(polygons[1].len(), 2);
    }
}
