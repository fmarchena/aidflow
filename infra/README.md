# Deploying the AidFlow API

These manifests assume a K3s cluster with Traefik, host-based TLS already configured, local-path storage, CoreDNS and network policy support. The example routes only /api/aidflow. Configure rate limiting for the actual trusted proxy. CF-Connecting-IP is appropriate when the tunnel is the only ingress path.

1. Apply postgres.yaml in a new dedicated namespace. Supply a secret named database with a random admin password under admin. Wait for the database to be ready.
2. In database aidflow, create a separate login and grant USAGE and CREATE on the public schema for migrations. Supply a secret named api with DATABASE_URL and APP_KEY, using the PostgreSQL service and a random base64-encoded 32-byte key with the base64: prefix. Never commit either secret.
3. Build the Dockerfile from the api directory for linux/amd64. Use a unique immutable tag and distribute to all nodes or use a private registry. The lab uses the same locked code cross-compiled with cargo zigbuild for x86_64-unknown-linux-gnu.2.31. The release stage is built with the resulting binary and imported on each node.
4. Render AIDFLOW_IMAGE and AIDFLOW_ORIGIN in migrate.yaml and set RELEASE_ID to a unique DNS-safe release identifier. Apply the Job and wait for completion. It runs migrations once with a database readiness check.
5. Render AIDFLOW_IMAGE and INGRESS_HOST in api.yaml. The latter must match the host header the reverse proxy sends to the ingress and the TLS name already served there. The public URL may differ. Apply and wait for deployment/api to become available. Verify the ready endpoint and run the integration test against the public prefix.
6. To roll back the API use the previous image or kubectl rollout undo deployment/api -n aidflow after checking schema compatibility. Keep the database and PVC in place. Field operations persist in this database. Protect the PVC and verify encrypted backups and restores separately before relying on it for field work.

## Field access and collector

Provision the first account using the [local bootstrap procedure](../docs/usuarios.md). Keep its private files outside the checkout. The API accepts a feed only with the separate `aidflow-intake` secret, key `token`. Generate at least 32 random bytes and create this secret in namespace `aidflow` before rolling out the API. Never put its value into the web bundle. Treat the cluster network as trusted or use service-to-service TLS.

Create the `aidflow-feeds` ConfigMap in this namespace from `feeds/collector.py` and `api/src/places.json`. Substitute the same canonical `INGRESS_HOST` in `feeds.yaml` used by the API and apply it. Test the import with a one-off Job from the CronJob. A separate one-time Job with `AIDFLOW_PRIME=1` populates the regional catalog. Avoid repeating it and check provider quotas first. Verify updates at `GET /api/aidflow/signals` and check the status of each provider separately. See [provider documentation](../feeds/README.md).

The optional `aidflow-traffic` secret is read at the next scheduled run. Use key `token` with a licensed TomTom API key from your secrets manager. The optional key `places` selects up to four comma-separated public catalog IDs for a local deployment. When the token is absent the collector reports `unconfigured` and makes no TomTom requests. Restrict access to both secrets and to pods, exec and Job creation in this namespace.

## Temporary HTTPS frontend on K3s

This optional frontend uses the existing ingress hostname under `/aidflow/`. The pilot image contains the built Vue app and a read-only Nginx configuration. It receives no application secrets and its network policy permits traffic only from Traefik, with no outbound connections. The browser connects directly to the same-origin API. The setup is independent of the Amplify build.

From the repository root, prepare a clean external build directory in `PILOT_DIR` and choose a unique immutable image tag in `PILOT_IMAGE`.

```sh
test -n "$PILOT_DIR" && test -n "$PILOT_IMAGE"
mkdir -p "$PILOT_DIR"
(cd web && npm ci && VITE_API_URL=/api/aidflow npm run build -- --base=/aidflow/ --outDir "$PILOT_DIR/dist")
cp infra/pilot.Dockerfile infra/nginx.conf "$PILOT_DIR/"
docker buildx build --platform linux/amd64 --load -t "$PILOT_IMAGE" -f "$PILOT_DIR/pilot.Dockerfile" "$PILOT_DIR"
```

Use an absolute path for the staging directory. Distribute the image to all eligible nodes or a private registry. Substitute `PILOT_IMAGE` and `INGRESS_HOST` in `pilot.yaml`, apply the rendered resources and verify the rollout. Visit `/aidflow/#campo` via the public HTTPS hostname and confirm unauthenticated requests to `/api/aidflow/field/list` receive HTTP 401. Do not use real coordinates for automated tests.

The deployment, service, ingress and network policy are named `pilot` in the `aidflow` namespace. For retirement after the frontend moves, remove only those four pilot resources. Preserve the API, collector, PostgreSQL and all persistent storage.
