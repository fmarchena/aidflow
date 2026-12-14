# AidFlow

A bilingual training simulator for community relief coordinators. Three communities share one supply hub. See how changing the allocation rule changes the lowest coverage even when the overall total stays the same.

[Amplify Your Ideas](https://builder.aws.com/build/hackathons/f6996585-e410-3e91-911c-cffaf779e7ae/amplify-your-ideas) · **#social-good** · [MIT](LICENSE)

## Try the flood scenario

1. Choose drinking water. The communities have 100, 200 and 0 liters against needs of 500, 300 and 200. The hub holds 400 more.
2. Compare equal shares with the proposed allocation. Equal turns, capped by need, give 150, 100 and 150 liters. The lowest coverage reaches 50%. AidFlow proposes 250, 10 and 140 liters. The lowest coverage reaches 70%.
3. Review and dispatch. Actual coverage stays at 30% until the deliveries are confirmed. Confirm each receipt and watch the map update.
4. Add a donation, increase a request or change the resource. Inspect the activity log and export the CSV. Choosing another scenario creates a new session.

These are illustrative quantities. The map, locations and events are fictional. This application does not collect money, schedule real shipments or make emergency decisions. It ignores road conditions, risk and differences in urgency. Use it for discussion and training only.

## Run locally

Use Rust 1.100.1, Node 24, npm, and an empty PostgreSQL 17 database. With Docker available you can create a disposable local database bound only to localhost. Keep the same terminal for the API commands.

```sh
export PGPASSWORD="$(openssl rand -hex 24)"
docker run -d --name aidflow-dev -p 127.0.0.1:55432:5432 -e POSTGRES_PASSWORD="$PGPASSWORD" -e POSTGRES_DB=aidflow postgres:17-alpine
cd api
export DATABASE_URL="postgres://postgres:$PGPASSWORD@127.0.0.1:55432/aidflow"
export APP_ENV=local APP_URL=http://localhost:8000 CACHE_STORE=memory DB_CONNECTION=postgres
export APP_KEY="base64:$(openssl rand -base64 32)"
cargo run --locked -- migrate
cargo run --locked
```

In another terminal from the repository root, point the web client at the local API. When omitted, the client connects to the public simulation API. If changing to a different origin, also update the connect-src directive in web/index.html.

```sh
cd web
npm ci
VITE_API_URL=http://localhost:8000/api/aidflow npm run dev
```

Open the Vite URL on localhost. Use a modern browser with local storage enabled. English and Spanish follow the browser language and can be toggled in the header.

## Verify

```sh
cd api
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
node tests/flow.mjs
cd ../web
npm run build
```

The Node test runs against the local server. Set API to the full API prefix to test a deployed instance. The test creates two temporary simulations. It checks missing and invalid tokens, simultaneous dispatches, retries, invalid input, completed receipts and session isolation.

## Architecture and limits

- Vue, TypeScript and Vite build a static site. The original SVG terrain is schematic. Font and icon notices are included in web/public.
- Laravel Rust 0.3.0 serves JSON and computes the allocations. Each step assigns one whole unit to the lowest covered eligible community, using integer cross multiplication. Ties follow the displayed order. An active shipment must finish before a second one for the same resource.
- PostgreSQL holds one bounded snapshot plus event history per operation. A conditional update on the revision prevents double commitment. An identical event UUID and payload may be replayed. Conflicting requests return HTTP 409.
- Each browser gets a temporary bearer capability. Only a hash is stored in PostgreSQL. No accounts or personal data are needed. Access expires after 24 hours and expired rows are pruned on creation of the next simulation. The limit is 150 changes per session and 10,000 units per resource in stock or per site in demand. Browser tabs use BroadcastChannel plus a 15-second foreground refresh. Anyone with access to that browser profile shares its simulation.
- Two API pods share a single PostgreSQL instance on a local persistent volume. A single physical host failure can take the demo offline. An etcd snapshot does not back up the database volume. Real humanitarian use would need verified organizations, independent backups, access controls, audit retention, privacy review and field validation.

## Deployment

See [Kubernetes](infra/README.md) and [AWS Agent Toolkit evidence](docs/amplify.md). Keep the API reachable throughout judging. The app is original work for this competition. Demo results are simulated, not field impact.
