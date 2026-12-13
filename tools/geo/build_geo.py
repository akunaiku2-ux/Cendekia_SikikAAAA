#!/usr/bin/env python3
"""Convert a GeoJSON of Indonesian administrative boundaries into the compact
`.cndm` binary used by Cendekia (see core/cendekia-data/src/mapdata.rs).

The format: "CNDM", version byte, u32 region count, then per region:
  u8 code-len, code bytes, u16 name-len, name bytes,
  f32 centroid-lat, f32 centroid-lon, u32 point-count, then (f32 lon, f32 lat)*

Usage:
  python3 tools/geo/build_geo.py boundaries.geojson app/src/main/assets/geo/indonesia_adm2.cndm
  python3 tools/geo/build_geo.py --source geoboundaries app/src/main/assets/geo/indonesia_adm2.cndm

The boundaries file is NOT redistributed in this repository (licensing and size);
download it from geoBoundaries (CC-BY 4.0) or BPS and keep the attribution below.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import struct
import urllib.request

SOURCE_URLS = {
    "geoboundaries": "https://www.geoboundaries.org/api/current/gbOpen/IDN/ADM2/",
}

ATTRIBUTION = "Batas wilayah: geoBoundaries (CC-BY 4.0) — https://www.geoboundaries.org"


def simplify(points: list[tuple[float, float]], tolerance: float = 0.01) -> list[tuple[float, float]]:
    """Radial-distance simplification: cheap, deterministic, good enough at country zoom."""
    out: list[tuple[float, float]] = []
    for lon, lat in points:
        if not out:
            out.append((lon, lat))
            continue
        px, py = out[-1]
        if math.hypot(lon - px, lat - py) >= tolerance:
            out.append((lon, lat))
    if len(out) < 4:
        return points
    if out[0] != points[-1]:
        out.append(points[0])
    return out


def polygon_rings(geometry: dict) -> list[list[tuple[float, float]]]:
    kind = geometry.get("type")
    coords = geometry.get("coordinates") or []
    rings: list[list[tuple[float, float]]] = []
    if kind == "Polygon":
        for ring in coords:
            rings.append([(float(p[0]), float(p[1])) for p in ring])
    elif kind == "MultiPolygon":
        for poly in coords:
            for ring in poly:
                rings.append([(float(p[0]), float(p[1])) for p in ring])
    return rings


def ring_area_centroid(ring: list[tuple[float, float]]) -> tuple[float, tuple[float, float]]:
    if len(ring) < 3:
        return 0.0, (0.0, 0.0)
    area = 0.0
    cx = 0.0
    cy = 0.0
    for i in range(len(ring) - 1):
        x0, y0 = ring[i]
        x1, y1 = ring[i + 1]
        cross = x0 * y1 - x1 * y0
        area += cross
        cx += (x0 + x1) * cross
        cy += (y0 + y1) * cross
    area *= 0.5
    if abs(area) < 1e-12:
        xs = [p[0] for p in ring]
        ys = [p[1] for p in ring]
        return 0.0, (sum(xs) / len(xs), sum(ys) / len(ys))
    return abs(area), (cx / (6 * area), cy / (6 * area))


def load_geojson(path: str | None, source: str | None) -> dict:
    if path:
        with open(path, encoding="utf-8") as fh:
            return json.load(fh)
    meta = json.load(urllib.request.urlopen(SOURCE_URLS[source or "geoboundaries"], timeout=60))
    url = meta.get("simplifiedGeometryGeoJSON") or meta.get("gjDownloadURL")
    if not url:
        raise SystemExit("geoBoundaries: no GeoJSON URL in metadata")
    with urllib.request.urlopen(url, timeout=180) as resp:
        return json.load(resp)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("geojson", nargs="?", help="local GeoJSON file")
    parser.add_argument("out", help="output .cndm path")
    parser.add_argument("--source", choices=sorted(SOURCE_URLS), help="download instead of local file")
    parser.add_argument("--tolerance", type=float, default=0.01, help="simplification in degrees")
    args = parser.parse_args()
    if not args.geojson and not args.source:
        parser.error("provide a GeoJSON path or --source geoboundaries")

    data = load_geojson(args.geojson, args.source)
    features = data.get("features") or []
    regions = []
    for feature in features:
        props = feature.get("properties") or {}
        name = (
            props.get("shapeName")
            or props.get("NAME_2")
            or props.get("name")
            or props.get("ADM2_EN")
            or ""
        )
        code = str(props.get("shapeISO") or props.get("ADM2_PCODE") or name)[:8]
        rings = polygon_rings(feature.get("geometry") or {})
        if not rings:
            continue
        # keep the largest ring (mainland) plus any ring with >= 12 points
        rings.sort(key=lambda r: ring_area_centroid(r)[0], reverse=True)
        main = simplify(rings[0], args.tolerance)
        area, (cx, cy) = ring_area_centroid(main)
        regions.append(
            {
                "code": code,
                "name": name,
                "polygon": main,
                "centroid": (cy, cx),  # encoded as lat, lon
            }
        )

    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)
    buf = bytearray()
    buf += b"CNDM"
    buf += struct.pack("<B", 1)
    buf += struct.pack("<I", len(regions))
    for region in regions:
        code = region["code"].encode("utf-8")[:255]
        name = region["name"].encode("utf-8")[:65535]
        buf += struct.pack("<B", len(code)) + code
        buf += struct.pack("<H", len(name)) + name
        buf += struct.pack("<ff", region["centroid"][0], region["centroid"][1])
        poly = region["polygon"]
        buf += struct.pack("<I", len(poly))
        for lon, lat in poly:
            buf += struct.pack("<ff", lon, lat)
    with open(args.out, "wb") as fh:
        fh.write(buf)
    print(f"wrote {len(regions)} regions, {len(buf)} bytes -> {args.out}")
    print(ATTRIBUTION)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
