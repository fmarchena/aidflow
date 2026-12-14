# Deploying the simulation API

These manifests assume a K3s cluster with Traefik, host-based TLS already configured, local-path storage, CoreDNS and network policy support. The example routes only /api/aidflow. Configure rate limiting for the actual trusted proxy. CF-Connecting-IP is appropriate when the tunnel is the only ingress path.

1. Apply postgres.yaml in a new dedicated namespace. Supply a secret named database with a random admin password under admin. Wait for the database to be ready.
2. In database aidflow, create a separate login and grant USAGE and CREATE on the public schema for migrations. Supply a secret named api with DATABASE_URL and APP_KEY, using the PostgreSQL service and a random base64-encoded 32-byte key with the base64: prefix. Never commit either secret.
3. Build the Dockerfile from the api directory for linux/amd64. Use a unique immutable tag and distribute to all nodes or use a private registry. The lab uses the same locked code cross-compiled with cargo zigbuild for x86_64-unknown-linux-gnu.2.31. The release stage is built with the resulting binary and imported on each node.
4. Render AIDFLOW_IMAGE and AIDFLOW_ORIGIN in migrate.yaml and set RELEASE_ID to a unique DNS-safe release identifier. Apply the Job and wait for completion. It runs migrations once with a database readiness check.
5. Render AIDFLOW_IMAGE and INGRESS_HOST in api.yaml. The latter must match the host header the reverse proxy sends to the ingress and the TLS name already served there. The public URL may differ. Apply and wait for deployment/api to become available. Verify the ready endpoint and run the integration test against the public prefix.
6. To roll back the API use the previous image or kubectl rollout undo deployment/api -n aidflow after checking schema compatibility. Keep the database and PVC in place. This simulation uses a single local storage volume and disposable data.
