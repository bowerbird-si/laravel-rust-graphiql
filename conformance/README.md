# Conformance fixtures

PHP parity fixtures generated directly from `mll-lab/laravel-graphiql` v4.2.0
(commit `b70645ca18eb90fda7cb3b6791d8de0e379b18ed`) using Orchestra Testbench and
Laravel 13 without making any network requests.

## Layout

- `conformance/php/composer.json` and `composer.lock`: pinned PHP environment.
- `conformance/php/generate.php`: boots real Laravel applications with
  `MLL\GraphiQL\GraphiQLServiceProvider` and writes deterministic JSON facts.
- `conformance/fixtures/`: generated fixture files (`config.json`, `assets.json`,
  `routes.json`, `render.json`) and `manifest.json` provenance.

## Case count rule

`[fixtures] count` in `parity.toml` equals the total number of entries across the
top-level `cases` arrays of every fixture file listed in `conformance/fixtures/manifest.json`
(currently 31 cases across 4 files).

## Regenerating

In CI or any environment with the pinned PHP image:

```sh
scripts/kit parity regenerate
```

The regeneration command is deterministic and touches no files outside
`conformance/fixtures/`.
