# Sources for `kode_wilayah_override.csv`

Manual overrides mapping a BPS domain code to the geoBoundaries ADM2 `shapeName` when
normalized-name matching fails (F49). Columns: `bps_code,map_name,note`.

- BPS codes come from the WebAPI domain list (`domain/type/kabby`, requires a key).
- Map names come from the geoBoundaries IDN ADM2 file (CC BY 4.0, attribution required).
- The file ships with only a header: build rows from data you are allowed to redistribute.
