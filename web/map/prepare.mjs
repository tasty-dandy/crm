// Prepares the free data of the base map, for `build.sh`. Reads the files of Natural Earth in
// the current folder, and writes one file for each layer.
import fs from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(`${process.cwd()}/`);
const read = (file) => JSON.parse(fs.readFileSync(`ne_10m_${file}.json`, "utf8")).features;
const lines = (features) => features.map((feature) => JSON.stringify(feature)).join("\n");
const write = (layer, features) => fs.writeFileSync(`${layer}.ndjson`, lines(features));
const within = (least, most, zoom) => Math.min(most, Math.max(least, Math.round(zoom)));
const plain = (feature, { properties = {}, minzoom } = {}) => ({
  type: "Feature",
  properties,
  geometry: feature.geometry,
  ...(minzoom !== undefined && { tippecanoe: { minzoom } }),
});
const drawn = ({ geometry }) => geometry !== null;

const countries = read("admin_0_countries");
const codeOf = ({ properties }) => properties.ISO_A2_EH;
write("countries", countries.map((one) => plain(one, { properties: { iso: codeOf(one) } })));
write("borders", read("admin_0_boundary_lines_land").map((one) => plain(one)));
write("regions", read("admin_1_states_provinces_lines").filter(drawn).map((one) => plain(one, { minzoom: 4 })));
write(
  "rivers",
  read("rivers_lake_centerlines")
    .filter(drawn)
    .map((one) => plain(one, { minzoom: within(3, 7, one.properties.min_zoom ?? 5) })),
);
write("lakes", read("lakes").map((one) => plain(one)));
write("urban", read("urban_areas").map((one) => plain(one, { minzoom: 6 })));
write(
  "roads",
  read("roads")
    .filter((one) => drawn(one) && !/ferry/i.test(one.properties.type ?? ""))
    .map((one) => plain(one, { minzoom: within(5, 7, one.properties.min_zoom ?? 7) })),
);

const FIRST_ZOOMS = [
  [1e6, 3],
  [3e5, 4],
  [1e5, 5],
  [3e4, 6],
];
const zoomOf = (people) => FIRST_ZOOMS.find(([least]) => people >= least)?.[1] ?? 7;
write(
  "places",
  require("all-the-cities")
    // The districts of a town are not towns.
    .filter(({ featureCode }) => featureCode !== "PPLX")
    .map(({ name, population, loc }) => ({
      type: "Feature",
      // The greatest have their name first.
      properties: { name, rank: Math.round(Math.log10(Math.max(1, population)) * 10) },
      geometry: loc,
      tippecanoe: { minzoom: zoomOf(population) },
    })),
);

// Where a map opens for each country: its largest land, with what is near. French Guiana is
// not in the way of whoever opens France.
const NEAR = 4;
const box = (ring) => {
  const [x, y] = [0, 1].map((axis) => ring.map((point) => point[axis]));
  return [x.reduce((a, b) => Math.min(a, b)), y.reduce((a, b) => Math.min(a, b)),
    x.reduce((a, b) => Math.max(a, b)), y.reduce((a, b) => Math.max(a, b))];
};
const area = ([west, south, east, north]) =>
  (east - west) * (north - south) * Math.cos((((south + north) / 2) * Math.PI) / 180);
const isNear = (one, other) =>
  one[0] <= other[2] + NEAR && one[2] >= other[0] - NEAR &&
  one[1] <= other[3] + NEAR && one[3] >= other[1] - NEAR;
const around = (one, other) => [
  Math.min(one[0], other[0]), Math.min(one[1], other[1]),
  Math.max(one[2], other[2]), Math.max(one[3], other[3]),
];
const places = {};
const mains = {};
for (const country of countries) {
  const code = codeOf(country);
  if (!/^[A-Z]{2}$/.test(code)) continue;
  const { type, coordinates } = country.geometry;
  const lands = type === "Polygon" ? [coordinates] : coordinates;
  const boxes = lands.map(([outside]) => box(outside)).sort((a, b) => area(b) - area(a));
  const main = boxes[0];
  // Clipperton has the code of France.
  if (mains[code] && area(mains[code]) > area(main)) continue;
  mains[code] = main;
  const all = boxes.filter((one) => isNear(one, main)).reduce(around);
  places[code] = all.map((degrees) => Math.round(degrees * 100) / 100);
}
const sorted = Object.keys(places).sort().map((code) => `  "${code}": [${places[code].join(", ")}]`);
fs.writeFileSync("countries.json", `{\n${sorted.join(",\n")}\n}\n`);
