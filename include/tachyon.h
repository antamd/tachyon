/*
 * Tachyon embedded C-ABI header (MIT Licence).
 *
 * Embeds Tachyon in-process in mobile (iOS/Swift, Android/Kotlin) and desktop
 * (macOS/Linux/Windows C++/Qt/Rust/Electron/Tauri) apps without running an HTTP server.
 *
 * Build the library with:
 *   cargo rustc --lib --release --features ffi --crate-type staticlib --crate-type cdylib
 */

#ifndef TACHYON_H
#define TACHYON_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Opaque, thread-safe handle to one or more memory-mapped `.idx` shards. */
typedef struct TachyonWorld TachyonWorld;

/**
 * Open a directory of `.idx` shards (may be empty before offline packs are downloaded)
 * or a single `.idx` shard file.
 *
 * @param path             UTF-8 directory or shard file path.
 * @param expand_cache_mb  Per-instance word-expansion cache budget in MB (0 = default 8 MB).
 * @return Non-null handle on success, or NULL on error.
 */
TachyonWorld *tachyon_open(const char *path, size_t expand_cache_mb);

/**
 * Hot-reload the shard directory after offline packs are downloaded, updated, or removed.
 * Unchanged `.idx` files keep their existing mmap without re-reading.
 *
 * IMPORTANT: Because `.idx` files are memory-mapped, callers MUST update them atomically
 * (write to a temporary file in the same filesystem and rename over the target path; on
 * Windows use versioned filenames or close before replacing). Overwriting or truncating a
 * mapped `.idx` file in place can cause SIGBUS or undefined behaviour.
 *
 * @return Number of loaded shards (>= 0) on success, or -1 on error.
 */
int tachyon_reload(TachyonWorld *world);

/**
 * Forward geocoding and autocomplete search returning a Photon-compatible GeoJSON string.
 *
 * Pass NAN for unused lon/lat/zoom, 0 for default limit (10), and NULL or "" for unused
 * lang, bbox ("minlon,minlat,maxlon,maxlat"), layer (comma-separated), or osm_tag (comma-separated).
 * Invalid UTF-8 in lang/filter/bbox strings or malformed bbox strings fail closed and return an
 * empty FeatureCollection.
 *
 * @return Newly allocated UTF-8 JSON string (free with tachyon_string_free()), or NULL if
 *         world is NULL or an internal error occurred.
 */
char *tachyon_search(
    const TachyonWorld *world,
    const char *q,
    double lon,
    double lat,
    double zoom,
    uint32_t limit,
    const char *lang,
    const char *bbox,
    const char *layer,
    const char *osm_tag
);

/**
 * Reverse geocoding around (lon, lat) returning a Photon-compatible GeoJSON string.
 *
 * Pass 0 for default limit (5), NAN or <= 0 for default radius_km (1.0), and NULL or ""
 * for unused lang, layer, or osm_tag. Invalid UTF-8 in lang/filter strings fails closed and
 * returns an empty FeatureCollection.
 *
 * @return Newly allocated UTF-8 JSON string (free with tachyon_string_free()), or NULL if
 *         world is NULL or an internal error occurred.
 */
char *tachyon_reverse(
    const TachyonWorld *world,
    double lon,
    double lat,
    uint32_t limit,
    double radius_km,
    const char *lang,
    const char *layer,
    const char *osm_tag
);

/**
 * Return a JSON array describing every loaded offline shard (cc, file, entries,
 * house_numbers, bytes, format, rev, built, data_date, bbox).
 *
 * @return Newly allocated UTF-8 JSON string (free with tachyon_string_free()), or NULL if
 *         world is NULL or an internal error occurred.
 */
char *tachyon_info(const TachyonWorld *world);

/** Free a string returned by tachyon_search, tachyon_reverse, or tachyon_info. Safe with NULL. */
void tachyon_string_free(char *s);

/**
 * Close and free a handle returned by tachyon_open. Safe with NULL.
 *
 * IMPORTANT: Callers must ensure no concurrent tachyon_search(), tachyon_reverse(),
 * tachyon_info(), or tachyon_reload() calls are still executing on `world`.
 */
void tachyon_close(TachyonWorld *world);

#ifdef __cplusplus
}
#endif

#endif /* TACHYON_H */
