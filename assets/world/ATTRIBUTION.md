# Geographic sources and derived assets

Copernicus DEM GLO-90 regional elevation, resampled to 256 samples/degree:
produced using Copernicus WorldDEM™-90 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH
2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved.

The organisations in charge of the Copernicus programme by law or by delegation do not incur
any liability for any use of the Copernicus WorldDEM™-90.
Full licence: [Copernicus licences](licenses/Copernicus-GLO90-license.pdf), GLO-90-F section,
articles 4 and 6. This is a surface model including vegetation/buildings, not a surveyed bare-earth DEM.

© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium.
WorldCover 2021 v200, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
[dataset DOI](https://doi.org/10.5281/zenodo.7254221),
[official access and licence](https://esa-worldcover.org/en/data-access).
Categorical samples are resampled with mode aggregation; no claim of per-field accuracy is made.

Mineral Resources Data System, U.S. Geological Survey (mrds-csv.zip, 2022). Global occurrence records
locate mineral sites; the East Africa window keeps its own subset.
[USGS data policy](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted).
Every occurrence retains its USGS record ID and source URL. Processing plants were excluded.
Quantities, quality and extraction difficulty are deterministic GAMEPLAY ESTIMATES, not measured
reserves, assays or official USGS estimates. No governmental or provider endorsement is implied.

U.S. Geological Survey, 2025, Mineral Commodity Summaries 2025 data release, world production,
[doi:10.5066/P13XCP3R](https://doi.org/10.5066/P13XCP3R), CC0 1.0. Country shares of 2024 mine
production size resource sites in resource-sites.json. Fuel and uranium shares in
energy-shares.json are authored approximations, not copied from a dataset.

Global relief: NOAA NGDC ETOPO1, sampled at half-degree spacing through Marine Institute ERDDAP.
See elevation-provenance.json for citation, access URL, units and hash. GEBCO terms were reviewed;
no GEBCO tiles are included in this slice. Port suitability is a coastal terrain proxy without
surveyed harbour bathymetry; it is not navigational information.

The user supplied fictional-nation GeoJSON is retained byte-for-byte. The initial political
catalog normalizes Capeland to Azania at import. Natural Earth/GSHHS ancestry is recorded in the
source properties. The original HTML embedded raster was used as a development reference only. The
packaged global raster now comes directly from Natural Earth I 1:50m v3.2.0, whose
raster/vector data are public domain. See earth-raster-provenance.json and
https://www.naturalearthdata.com/about/terms-of-use/ for licence, URL, hashes and processing.

The supplied Zanzibar polygons identify GSHHS as their coastline source. GSHHG
(the combined GSHHS/WDBII distribution), by Paul Wessel and Walter H. F. Smith,
is distributed under LGPL v3. Retained notices: [LGPL](licenses/GSHHG-LGPL-3.0.txt)
and its incorporated [GPL](licenses/GSHHG-GPL-3.0.txt). Upstream source and licence:
https://github.com/GenericMappingTools/gshhg-gmt . The supplied GeoJSON, derived
province catalog and importer source remain available for modification; the
native bundle includes these geographic source files and licence notices. No
upstream coastline version was specified by the supplied file, so its exact
version is not asserted. National grouping and province clipping are StateCraft
modifications, not upstream geographic claims.

Province borders: Natural Earth 1:10m Cultural Vectors, Admin 1 – States, Provinces,
v5.1.2 (https://github.com/nvkelso/natural-earth-vector, file
`geojson/ne_10m_admin_1_states_provinces.geojson`, SHA-256 in provenance.json). Natural Earth
data are public domain (https://www.naturalearthdata.com/about/terms-of-use/). Units are clipped
to the supplied fictional national outlines, small units and slivers are merged, and interior
borders are simplified; see scripts/import-earth.py. Province names are Natural Earth names.

## African rare-earth deposits

`assets/world/african-rare-earths.json` is authored for StateCraft. It holds published
mineral resource and reserve figures for 16 African rare-earth deposits, with one
source URL per deposit (company announcements as reported by trade press, November
2026). Positions are approximate. The numbers are facts quoted with citations; no
third-party text or data files are copied.

## African deposit locations

`assets/world/african-deposits.json` is authored for StateCraft. It lists the names
and approximate positions of widely documented African mines and districts, with
the USGS Minerals Yearbook Africa area reports as the general reference. No
third-party data file is copied. `energy-shares.json` now holds authored
approximations of reserve shares (EI Statistical Review, EIA, OECD-NEA/IAEA Red
Book 2022) rather than production shares.

## Settlements

Starting cities and towns: Natural Earth 10m Cultural Vectors, Populated Places,
simple version (public domain; `geojson/ne_10m_populated_places_simple.geojson` from
github.com/nvkelso/natural-earth-vector, SHA-256 in scripts/import-settlements.py).
Populations are scaled to the authored calibration profiles in
development-profiles.json; see docs/archive/world-development.md. Settlement names are Natural
Earth ASCII names.

