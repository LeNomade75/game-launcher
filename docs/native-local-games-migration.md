# Native local game discovery roadmap

This branch resumes the migration away from Playnite as a runtime dependency.

## Current baseline

- The application already discovers installed games directly from Steam, Epic, Heroic (Linux), and supported storefront launcher manifests.
- Custom local games are stored in the application's own settings and can be launched directly.
- The legacy Playnite exporter/importer still exists to preserve migration of custom entries and metadata.
- Imported Playnite records currently retain a `playnite_` identity prefix and are treated as a distinct source for lifetime playtime aggregation.

## Migration invariants

1. Do not delete or rewrite existing custom-game records, IDs, playtime, favorites, sessions, launch arguments, working directories, or artwork.
2. Keep the legacy JSON importer available during the transition; removing it would strand users who still need a one-time migration.
3. New locally discovered games must use stable IDs derived from normalized installation paths (or a provider's stable app ID where one exists).
4. Treat filesystem paths as untrusted input: do not follow symlinks during recursive scans, cap recursion depth/file counts, and avoid scanning broad user directories by default.
5. Scanner errors for one directory must not prevent results from other directories.
6. Do not silently auto-import every executable found on disk. Use known launcher manifests, user-selected scan roots, and explicit confirmation for candidate games.

## Phases

### Phase 1 — Inventory and compatibility
- Document existing provider scanners and launcher metadata formats.
- Identify all Playnite-only code paths, settings fields, UI actions, CI packaging, and save-manager downloads.
- Preserve existing records while normalizing new local-game identity and source metadata.

### Phase 2 — Native custom-game foundation
- Add user-configured scan roots and supported executable discovery by platform.
- Ignore common redistributables, uninstallers, crash reporters, anti-cheat helpers, launchers, and nested runtime binaries.
- Produce candidates separately from the library so users can review and select them.
- Deduplicate by canonical path first, then conservative title matching.

### Phase 3 — Metadata and launch
- Extract metadata from executable/app bundle when possible.
- Reuse the existing IGDB lookup and artwork model.
- Store executable, launch arguments, working directory, install directory, and metadata natively.
- Keep paths portable only where a reliable cross-device mapping exists; do not sync machine-specific executable paths blindly.

### Phase 4 — Cutover and deprecation
- Add a guided Playnite compatibility import with explicit progress and a report.
- Retain the importer for at least one compatibility cycle.
- Remove the exporter download/build workflow only after the native discovery path covers the supported migration use cases.
- Update docs and settings copy so Playnite is described as optional migration compatibility, not a required component.

## Existing compatibility helpers

The Rust helpers below are retained temporarily because they migrate identifiers and metadata safely. They should only be removed once the compatibility importer is deliberately retired.
fn normalize_game_title(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn is_shared_lifetime_total(game_id: &str, source: Option<&str>) -> bool {
    game_id.parse::<u32>().is_ok()
        || game_id.starts_with("playnite_")
        || source.map(|value| {
            value.eq_ignore_ascii_case("steam") || value.eq_ignore_ascii_case("playnite")
        }).unwrap_or(false)
}


fn infer_custom_game_install_dir(exe_path: &str) -> Option<String> {
    let path = Path::new(exe_path);
    if path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("app")).unwrap_or(false) {
        return Some(path.to_string_lossy().to_string());
    }
    path.parent().map(|parent| parent.to_string_lossy().to_string())
}

