# Pinned Soulsteads Platform source

The fixed `platform/` Git submodule is the reviewed source of truth:
[Soulsteads Platform at 46b6f52](https://github.com/soulsteads/soulsteads-platform/tree/46b6f52cf56e80fc1bd312604eeb3c8795de116d).
Only the selected generated source snapshots are retained for reproducible
builds and standalone source archives.

- `python-release` supplies the release build helper; its source bytes are unchanged.
- The settings store uses Platform's reviewed CLI, common SQLite and PostgreSQL drivers, and owner browser controls.

The bundle manifest SHA-256 is `30176374fb7cf22d9ace982751d25be40a9926f94ee1edc8d9a6015141d6d640`.
The root LICENSE covers the same Apache-2.0 terms and the root NOTICE
retains the exact Platform attribution. Each is distributed once.
The HTTP client uses reqwest with default features disabled. Existing operations need no additional service.

## Verify a fresh Git checkout

From the repository root, with the reviewed Gitlink and no initialized
submodule, run the same preflight as CI. It checks the exact canonical
declaration and pinned commit before initializing only `platform/`
(nonrecursive), then verifies the snapshot against committed Platform source.

```bash
bash scripts/verify-platform.sh
```

For an already initialized clean checkout, or when refreshing the reviewed
pin, follow the [canonical component distribution guide](https://github.com/soulsteads/soulsteads-platform/blob/46b6f52cf56e80fc1bd312604eeb3c8795de116d/docs/component-distribution.md).
Update the exact Gitlink, selected bundle, independent manifest pin, and
companion checksums together. Keep product-specific native packaging,
provenance, digest and publication gates in place.

## Verify a standalone source archive

A source archive includes the generated snapshot, not the submodule checkout.
No network or Git history is required to use these build inputs. Verify the
committed fallback bytes and consolidated root LICENSE/NOTICE pins before release tests:

```bash
(cd vendor && shasum -a 256 -c soulsteads-platform.sha256)
```

Do not use the archive-only check as a substitute for the Git checkout
source-verification gate in CI.

The build also includes the exact `rust-strict-json` component for bounded parsing with duplicate-key rejection. The optional `rust-local-decision` client uses it for local Vela choices. Operator consent, allowed inputs, and execution policy stay in this product.
The browser viewer uses `ui-theme` for shared color, focus, and spacing tokens.

The optional settings storage uses the reviewed Platform configuration store, common database drivers, CLI, browser reviews, and storage UI components.
