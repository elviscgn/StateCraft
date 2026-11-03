//! Compact offline grids and geographical suitability; no renderer or ownership state.
const GLOBAL: &[u8] = include_bytes!("../../../assets/world/etopo1-30min.bin");
const REGIONAL_HEIGHT: &[u8] = include_bytes!("../../../assets/world/east-africa/height.i16");
const COVER: &[u8] = include_bytes!("../../../assets/world/east-africa/landcover.u8");
const PROVINCES: &[u8] = include_bytes!("../../../assets/world/east-africa/province.u16");
pub const REGION_BOUNDS: [f64; 4] = [36., -9., 41., -3.];
pub const REGION_WIDTH: usize = 1280;
pub const REGION_HEIGHT: usize = 1536;
pub const SAMPLES_PER_DEGREE: usize = 256;
fn sample16(data: &[u8], w: usize, h: usize, x: usize, y: usize) -> i16 {
    let i = (y.min(h - 1) * w + x.min(w - 1)) * 2;
    i16::from_le_bytes([data[i], data[i + 1]])
}
fn bilinear(data: &[u8], w: usize, h: usize, x: f64, y: f64) -> f64 {
    let x = x.clamp(0., (w - 1) as f64);
    let y = y.clamp(0., (h - 1) as f64);
    let a = x.floor() as usize;
    let b = y.floor() as usize;
    let u = x - a as f64;
    let v = y - b as f64;
    let at = |x, y| f64::from(sample16(data, w, h, x, y));
    (at(a, b) * (1. - u) + at(a + 1, b) * u) * (1. - v)
        + (at(a, b + 1) * (1. - u) + at(a + 1, b + 1) * u) * v
}
pub fn regional_xy(lon: f64, lat: f64) -> Option<(f64, f64)> {
    if !(36. ..41.).contains(&lon) || !(-9. ..-3.).contains(&lat) {
        return None;
    }
    Some(((lon - 36.) * 256. - 0.5, (-3. - lat) * 256. - 0.5))
}
pub fn global_metres(lon: f64, lat: f64) -> f64 {
    bilinear(GLOBAL, 721, 361, (lon + 180.) * 2., (lat + 90.) * 2.)
}
pub fn metres(lon: f64, lat: f64) -> f64 {
    regional_xy(lon, lat).map_or_else(
        || global_metres(lon, lat),
        |(x, y)| bilinear(REGIONAL_HEIGHT, REGION_WIDTH, REGION_HEIGHT, x, y),
    )
}
pub fn landcover(lon: f64, lat: f64) -> Option<u8> {
    let (x, y) = regional_xy(lon, lat)?;
    Some(cover_cell(x.round() as i32, y.round() as i32))
}
fn cover_cell(x: i32, y: i32) -> u8 {
    COVER[y.clamp(0, REGION_HEIGHT as i32 - 1) as usize * REGION_WIDTH
        + x.clamp(0, REGION_WIDTH as i32 - 1) as usize]
}
pub fn province(lon: f64, lat: f64) -> Option<crate::ProvinceId> {
    let (x, y) = regional_xy(lon, lat)?;
    let i = (y.round().clamp(0., 1535.) as usize * REGION_WIDTH
        + x.round().clamp(0., 1279.) as usize)
        * 2;
    let id = u16::from_le_bytes([PROVINCES[i], PROVINCES[i + 1]]);
    (id != u16::MAX).then_some(crate::ProvinceId(id))
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeographicInputs {
    pub elevation_metres: f64,
    pub slope_permille: u16,
    pub forest_cover_permille: u16,
    pub cropland_cover_permille: u16,
    pub water_cover_permille: u16,
    /// Suitability indices, not yields, irradiance, wind speeds or hydro flow.
    pub agriculture: u16,
    pub forestry: u16,
    pub solar: u16,
    pub wind_exposure: u16,
    pub hydro_relief: u16,
    pub port_suitability: u16,
}
pub fn inputs(lon: f64, lat: f64) -> Option<GeographicInputs> {
    let (x, y) = regional_xy(lon, lat)?;
    let e = metres(lon, lat);
    let step = 1. / 256.;
    let m_lat = 111_320. * step;
    let m_lon = m_lat * lat.to_radians().cos();
    let slope = (((metres(lon + step, lat) - metres(lon - step, lat)) / (2. * m_lon)).powi(2)
        + ((metres(lon, lat + step) - metres(lon, lat - step)) / (2. * m_lat)).powi(2))
    .sqrt();
    let mut trees = 0;
    let mut crops = 0;
    let mut water = 0;
    let mut shore = false;
    for dy in -2..=2 {
        for dx in -2..=2 {
            match cover_cell(x.round() as i32 + dx, y.round() as i32 + dy) {
                10 | 95 => trees += 1,
                40 => crops += 1,
                80 => water += 1,
                _ => {}
            }
        }
    }
    for dy in [-8, 0, 8] {
        for dx in [-8, 0, 8] {
            if cover_cell(x.round() as i32 + dx, y.round() as i32 + dy) == 80 {
                shore = true;
            }
        }
    }
    let land = landcover(lon, lat)? != 80;
    let score = |v: f64| v.clamp(0., 1000.).round() as u16;
    Some(GeographicInputs {
        elevation_metres: e,
        slope_permille: score(slope * 1000.),
        forest_cover_permille: trees * 40,
        cropland_cover_permille: crops * 40,
        water_cover_permille: water * 40,
        agriculture: if land {
            score((1. - slope * 4.).max(0.) * (0.3 + crops as f64 / 25. * 0.7) * 1000.)
        } else {
            0
        },
        forestry: trees * 40,
        solar: if land {
            score(lat.to_radians().cos().abs() * (1. - trees as f64 / 75.) * 800.)
        } else {
            0
        },
        wind_exposure: if land {
            score(300. + slope * 1500. + if shore { 200. } else { 0. })
        } else {
            0
        },
        hydro_relief: if land {
            score(slope * 1000. * water as f64 / 25.)
        } else {
            0
        },
        port_suitability: if land && shore && e < 80. {
            score((1. - slope * 12.).max(0.) * (1. - e / 100.) * 1000.)
        } else {
            0
        },
    })
}
