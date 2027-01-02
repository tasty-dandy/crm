#!/bin/sh
# Makes the base map again, that the CRM serves by itself: `src/map/world.pmtiles`, and where
# each country is: `src/map/countries.json`. Only needed to change what the map shows.
#
# Natural Earth is in the public domain. The towns come from GeoNames (CC BY 4.0), that the
# map has to name.
#
# Usage: web/map/build.sh <empty folder>, with `curl`, `npm` and `tippecanoe`.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
for file in admin_0_countries admin_0_boundary_lines_land admin_1_states_provinces_lines \
    rivers_lake_centerlines lakes urban_areas roads; do
    curl -fsS -o "ne_10m_$file.json" \
        "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_$file.geojson"
done
npm install --no-save --prefix . all-the-cities@3.1.0
node "$here/prepare.mjs"
set --
for layer in countries borders regions rivers lakes urban roads places; do
    set -- "$@" -L "$layer:$layer.ndjson"
done
tippecanoe -q -f -o world.pmtiles -Z0 -z7 -r1 --no-tile-size-limit --no-feature-limit \
    -S4 -D12 "$@"
cp world.pmtiles countries.json "$here/../src/map/"
