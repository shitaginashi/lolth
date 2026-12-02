# Kuma passive CLI/adapter for Lolth

Kuma is not a service and does not poll or schedule. Run it only explicitly:

```sh
python src/kuma/kuma.py status --data-root /home/kuro/data --format yaml
python src/kuma/kuma.py project --data-root /home/kuro/data --limit 5 --dry-run --format yaml
python src/kuma/kuma.py emit --data-root /home/kuro/data --limit 5 --dry-run --format yaml
```

The database migration is:

```sh
sqlite3 /home/kuro/data/harvester.db < schemas/migrations/001_kuma_observation_projection.up.sql
```

A reversible companion is checked in at `schemas/migrations/001_kuma_observation_projection.down.sql`. Back up `harvester.db` before applying either migration. The down script rebuilds `observations` and discards Kuma-only projection columns.

`project` reads optional coordinate columns added by the migration and applies the supplied 10-bucket formula. Missing inner coordinates become register 9. Missing outer coordinates default to zero heat. `emit` selects only registers 1–8 and writes Stage 1 YAML to `depot/staging`. Both mutating commands require an explicit invocation and make no autonomous scheduling or client registration calls.
