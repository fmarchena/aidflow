# AidFlow

A bilingual training simulator and private operations workspace for community relief coordinators. Build a fictional response, allocate limited supplies and compare coverage across communities. Test how a route closure, a smaller fleet or a different priority rule affects the first delivery.

[Amplify Your Ideas](https://builder.aws.com/build/hackathons/f6996585-e410-3e91-911c-cffaf779e7ae/amplify-your-ideas) · **#social-good** · [MIT](LICENSE)

## Public help map

Open **Give aid** or `#ayudar` to find published requests by locality, offer goods as an individual or business, or register for volunteer work. Keep the private code for tracking. Explore the fictional preview when no calls are open. Registration does not grant access to Field.

In **Field → Public calls**, managers choose which needs to publish, review submissions and plan travel, including spare seats in a volunteer's vehicle. Donation tracking follows physical lots through inspection, transfers, partial delivery and losses. See the [public map and coordinator guide](docs/ayudar.md).

## Site capacity, dispatch and cold chain

Open **Strategy → Sites and cold chain** for a simulated refrigerated shipment from Panama City to Colón. Change the receiving window, storage capacity, protection and reserve, then add a delay. In **Field → Sites & cold chain**, managers configure site access, unloading bays, hours, cold storage and product-specific limits. **Shipments** adds waybills, actual manual temperature readings and documented holds. GPS does not measure temperature. See the [walkthrough, limitations and references in Spanish](docs/cadena-frio.md).

## Environmental sensors

In **Strategy → Sites and cold chain**, exercise heat, high humidity or signal loss on a cold trip. In **Field → Sensors**, pair a removable logger with a cold room, vehicle or shipment container. The dashboard polls the private feed every 15 seconds. Vehicle positions require separate GPS consent. The API records excursions and gaps at arrival and keeps the quality hold even after readings recover. See the [setup, HTTP contract and limitations](docs/sensores.md) and [RuuviTag RAWv2 bridge](tools/ruuvi_bridge.py). Run the decoder tests with `python3 -B -m unittest discover -s tools`.

## Field operations and external conditions

In **Field → Network**, select a destination to inspect and edit requests. **Donations** tracks an offer through review, inspection and a single stock credit. Managers can require supervised intake, an independent reviewer, expiry margins, domestic sources or a cap based on outstanding network demand. See the [donation workflow](docs/donaciones.md) and [country-specific references](docs/marco-donaciones.md).

An administrator approves new accounts manually. Users set a private password at first sign-in and can enroll a TOTP authenticator under **Security**. Keep recovery codes separate from the phone. See [accounts](docs/usuarios.md) and [encrypted backups](infra/README.md#encrypted-recovery).

In **Field → Network → Road reports**, submit a delay or closure with a short lifetime. A different authorized reviewer must verify it before a city-level summary can reach a linked exercise. Independent earthquake catalogs are grouped to avoid duplicate effects. [Coverage and caveats](feeds/README.md) explain the limits of each source.

Open **Field** or visit `#campo` to sign in. A coordinator can start an empty, persistent operation, assign a team, register supply hubs and delivery sites, and track each shipment through reservation, departure, arrival and acceptance. The nine roles are enforced by the API. See [first login and accounts](docs/usuarios.md), [field operations](docs/campo.md) and [consented GPS sharing](docs/gps.md). The public exercise runs without an account. Its invitation links grant no access to the field workspace.

In **Strategy**, expand the external conditions panel and select **Link to exercise**. Fresh observations can change travel times and trigger nearby scenarios. The separate [collector](feeds/README.md) uses public city coordinates. Provider status, location coverage and age are shown in the application. Real operations use these observations for context. Field crews confirm each movement themselves.

## Real-time strategy

Choose **Panama → Costa Rica** to [practice a request for international assistance](docs/costa-rica.md). Select a community on the map to adjust demand or prepare a delivery. Compare sponsored purchases with in-kind pledges, run a flight through simulated clearance and review coverage at the deadline. The model uses fictional quantities and delays. It issues no payments, permits or real-world dispatches.

Open **Strategy** to manage three supply hubs and three communities in the Panama exercise. Transfer 50 L from Panama City to Santiago. Use the second truck to deliver 90 L from Santiago to Chitré. Register a volunteer with a car and another 10 L, then complete the delivery. A closed road to La Palma gives you a choice of air or water transport. First aid requests require an assigned responder. Only use fictional data.

Each session has a dedicated strategy inventory. The API tracks shifts, cargo, vehicle availability, delays, arrivals and returns. The clock can run at 1×, 60×, 300× or 900×. Pause to stop it while away. The classic exercise remains available under **Operations**. Read the [walkthrough](docs/estrategia.md) and [ten case studies](docs/aprendizajes.md) in Spanish.

In **Emergencies**, schedule a bridge closure 15 minutes into the trip. Choose **Relay** for a second leg from Santiago to Chitré. The first truck can take a detour and the second departs only after the first shipment arrives and passes its checks. Use **Planner** to compare alternatives or start a seeded series of surprise events. Forecasts never dispatch vehicles.

Simulate shelter and hospital capacity, ambulance admissions, refrigerated stock, generator fuel, crew rest, inspections, limited loading bays and partial receipts. Invite coordinators or observers to an exercise. Pending changes after a connection loss require server validation. The shared exercise expires after 24 hours. For reproducible drills see [incidents](docs/simulacros.md), [care and power](docs/centros.md), [cooperation](docs/coordinacion.md) and [outcomes](docs/resultados.md).

Strategy includes 506 directed road paths in Panama and Costa Rica, with alternate segments on 479 of them. Vehicle positions are simulated. **The code is MIT licensed.** Road data in `web/src/roads.json`, `api/src/distances.json` and `api/src/detours.json` is derived from [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright) and distributed under [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). See [coverage and regeneration](docs/rutas.md).

## From Panama to Latin America

Select **Operations → Panama network**. Order supplies, review routes from Panama City to David, Santiago and La Palma, pack a shipment and record a delay. Close each stop with delivered and lost quantities. The rest returns to stock. Export a CSV manifest to reconcile cargo, batches and freight charges.

Use **Catalogs → Logistics** to change the country, configure individual destinations or import [Andean corridor](docs/andes.json). Try sending chilled food from Bogotá to Lima, Cali and Barranquilla. Check which vehicle needs refrigeration. The [Spanish walkthrough](docs/logistica.md) explains the estimates and includes a worked example.

## Try the flood scenario

Choose **River flooding** in the scenario selector to use the simplified exercise.

1. Choose drinking water. The communities have 100, 200 and 0 liters against needs of 500, 300 and 200. The hub holds 400 more.
2. Compare equal shares with the proposed allocation. Equal turns, capped by need, give 150, 100 and 150 liters. The lowest coverage reaches 50%. AidFlow proposes 250, 10 and 140 liters. The lowest coverage reaches 70%.
3. Review and dispatch. Actual coverage stays at 30% until the deliveries are confirmed. Confirm each receipt and watch the map update.
4. Add a donation, increase a request or change the resource. Inspect the activity log and export the CSV. Choosing another scenario creates a new session.

The simulation uses real place names and can import external observations. Its resources, outcomes and movements are exercises. Verify alerts, roads and availability with the responsible authorities before making any field decision.

## Design a simulation

Open **Catalogs** and choose a template, copy the current operation or import [Operación Montaña](docs/montana.json). The example has four communities, one closed route and four resources. Start with drinking water. Of 400 L in stock, 80 L are held in reserve. One active vehicle can move 100 kg on each of two trips. With a weight of 1 kg/L the first shipment is 200 L. Turn the other truck on and the limit shifts to 320 L. Deactivate the hub and allocation falls to zero.

- Edit needs and previous receipts from either the community or the resource. Deleting a row removes its corresponding quantities from the draft. A blocked route retains its demand in the regional total.
- Preview one resource at a time. Each preview assumes the full fleet is available. Starting a simulation creates an independent session with a fixed configuration. The scenario selector can resume up to ten recent sessions in this browser until each expires. To carry current inventory and receipts into another scenario, finish deliveries and assigned shifts and use **Load scenario → With current progress**.
- The latest validated draft stays in this browser. Export JSON to keep multiple configurations or reuse them on another device. Only the configuration travels in the file. Session keys and activity stay out of the export. Use fictional data only. The API receives the draft for each calculation.

See the [simulation guide in Spanish](docs/simulacion.md) for catalog limits, policies and examples.

## Try a shelter shift

Open **Catalogs → Try shelter** or import [the sample scenario](docs/refugio.json). The built-in example starts on the current calendar day in Panama. The file has fixed dates for repeatable exercises. The simulated clock advances manually. Session expiry still follows real time.

- **Food** starts with 90 boxes. Ten have expired and fifteen fall short of the two-day margin. Expand the batch summary to inspect the 65 eligible boxes. Allocation consumes the earliest eligible dates first and then quantities marked as having no expiry. Remove expired quantities explicitly to record a write-off. Stock reserve applies only to eligible physical supplies.
- **Companionship** has four volunteers for three hours each. Allocate twelve hours while food is in transit. Confirming the work raises coverage from 12% to 50%. Hours are debited at assignment and renew on the next simulated day. The model tracks team capacity by specialty, with a single demand resource per specialty.
- **Advance one day** after confirming all pending shipments and assignments. The application rechecks expiry, retains confirmed receipts and makes a new shift available. The exercise models whole days and aggregate hours. It does not schedule individual volunteers or verify product safety.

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

In another terminal from the repository root, point the web client at the local API. When omitted, the client connects to the hosted API. If changing to a different origin, also update the connect-src directive in web/index.html.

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
node tests/dynamic.mjs
node tests/cooperation.mjs
cd ../web
npm run build
```

The Node tests run against the local server. Set API to the full API prefix to test a deployed instance. The test creates temporary sessions. It checks missing and invalid tokens, simultaneous dispatches, retries, input validation, completed receipts, session isolation, previews, custom catalogs, shared fleet constraints, expiry, write-offs, service assignments shift renewal, purchasing, dispatch, losses and returns.

## Architecture and limits

- Vue, TypeScript and Vite build a static site. The SVG map uses simplified [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) data, with 623 selectable places in 24 countries and territories. The classic map and estimates outside the strategy road network use illustrative paths. Font and icon notices are included in web/public.
- Laravel Rust 0.3.0 serves JSON and computes the allocations. The default policy assigns each whole unit to the eligible community with the lowest fraction of demand covered. Urgency, per-capita and equal-turn policies are also available. The server compares ratios by integer cross multiplication. Ties follow catalog order. Each physical dispatch carries one resource and occupies the fleet until receipt. Human support can run independently of freight and other specialties.
- PostgreSQL holds one bounded snapshot plus event history per operation. A conditional update on the revision prevents double commitment. An identical event UUID and payload may be replayed. Conflicting requests return HTTP 409.
- For the simulator each browser gets a temporary bearer capability. Only a hash is stored in PostgreSQL. No accounts or personal data are needed. Access expires after 24 hours and expired rows are pruned on creation of the next simulation. Strategy has its own revision and a limit of 500 commands. The classic limit is 150 changes per session and 10,000 units per resource in stock or per site in demand. Browser tabs use BroadcastChannel plus a 15-second foreground refresh. Anyone with access to that browser profile shares its simulation.
- Two API pods share a single PostgreSQL instance on a local persistent volume. A single physical host failure can take the demo offline. An etcd snapshot does not back up the database volume. Real humanitarian use would need verified organizations, independent backups, access controls, audit retention, privacy review and field validation.

## Deployment

See [Kubernetes](infra/README.md) and [AWS Agent Toolkit evidence](docs/amplify.md). Keep the API reachable throughout judging. The app is original work for this competition. Demo results are simulated, not field impact.
