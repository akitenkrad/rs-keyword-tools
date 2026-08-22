# Changelog

## 1.0.0

The first stable release. No public function signature changed since 0.1.0, but matching results and the minimum toolchain did, so pin `0.1` if you depend on the old behaviour.

### Breaking

- **Minimum supported Rust version is now 1.88**, raised by transitive dependencies (`time` via `vibrato`, the `icu_*` crates via `reqwest`).
- **`reqwest` 0.13 makes rustls the TLS backend** instead of native-tls. The platform verifier still reads the OS trust store, so custom CAs keep working, and Linux builds no longer need OpenSSL.
- **Keyword patterns now escape regular expression metacharacters.** The `.` in a keyword such as `GPT-5.4` used to match any character, so "GPT-5x4" counted as a hit; it now matches a literal dot. Texts that relied on the looser behaviour will report fewer keywords.
- **Many scores changed.** Short acronyms that collide with ordinary words (`APT`, `SOAR`, `AGI`, `PPO`, `IPA`, `MDR`, `NDR`, `Akira`, `Kimi`, `理研`) dropped to 1, with the weight moved onto the unambiguous long form. Totals computed from the bundled database will differ.

### Fixed

- Japanese tokenisation no longer deadlocks under a current-thread async runtime. The dictionary download ran as a task spawned onto the caller's runtime while the same thread blocked waiting for it, so the task was never polled and the call waited out a 300-second timeout with no explanation.
- A failed download now reports the HTTP status or IO error that caused it. Without `error_for_status()` an error response body went to the xz decoder and surfaced as "failed to iterate over archive"; the async path lost the cause entirely with its `JoinHandle`.
- The dictionary is unpacked into a staging directory and renamed into place, so an interrupted run no longer leaves a half-written dictionary that the next start accepts because the path exists. A leftover directory is now replaced rather than trusted, and staging directories abandoned by killed runs are swept away.
- 31 duplicate entries that scored the same text twice were removed, along with `Weymo`, a misspelling of `Waymo` that could never match.

### Added

- 401 keyword entries covering 2025-2026 developments — frontier models, world models, interpretability, agent security, SOC tooling, semiconductors, and Japanese institutions — plus shopping and gadget noise terms at negative scores. The database now holds 1,864 entries, up from 1,491.
- `Network Detection and Response`, `Managed Detection and Response`, `Security Orchestration`, `Akira Ransomware`, and `Advanced Persistent Threat` as unambiguous long forms for acronyms that were scored down.
- Documentation: a restructured README in English and Japanese, `docs/` covering the library API, the keyword database format, and how matching works, and rustdoc across the public API.

### Changed

- Dependency requirements use caret rather than `>=` bounds, so a future breaking release of a dependency no longer enters downstream builds unannounced.
- The score scale is documented as what it is: an interest weight from -30 to 10, where negative values mark terms to suppress. It was previously described as a 1-10 importance rating.

## 0.1.0

Initial release.
