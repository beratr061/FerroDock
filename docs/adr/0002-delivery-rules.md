# ADR 0002: Delivery rules, shared variables and container options

Status: accepted (2026-12-02)

## Context

The roadmap drawn from Dokploy and Coolify asks for a more mature deploy engine without adding agents, queues or services.

## Decisions

- **One waiting deployment per application.** A new deployment cancels the one that is still queued. The clone always takes the branch head, so the newer one covers the older. This bounds the queue by the number of applications, so there is no separate queue limit.
- **Watch paths fail open.** A push is skipped only when the provider lists every changed file. Force pushes, first pushes, truncated payloads and Bitbucket always deploy. Skipped pushes stay in the history with the reason.
- **Build reuse by label.** An image is reused when its application, commit and build fingerprint labels match. The fingerprint covers the source, the Dockerfile, the context, build arguments and the names of build secrets, not their values, which matches how BuildKit caches. "Rebuild" skips both reuse and cache.
- **Pre-deploy runs in the new image.** Migrations need the new code, so the command runs in a one-off container before the old one stops, and a failure aborts. Post-deploy runs in the live container and cannot undo a release. Rollbacks skip both.
- **Drain before stop.** Traefik applies file changes with a delay, so blue-green waits (5 seconds by default) before it stops the old container.
- **Secrets never become build arguments.** A variable marked secret, or one that refers to a secret, is passed with `--secret` from an indexed environment variable. User-chosen names never enter the environment of the Docker CLI.
- **References are strict.** `${{scope.KEY}}` fails the deployment when the name does not exist. Shared values are literal; only an application's own variables expand.
- **Files are uploaded, not bind-mounted.** They are stored encrypted and written into the created container before it starts, so no host path is involved and the same call works against a remote engine.
- **Typed container options only.** There is no free-form `docker run` string. Granted capabilities come from a short list and need the admin role; devices and privileged mode are not offered.
- **Crash loops are read, not enforced.** The panel reports repeated restarts and leaves the restart policy to Docker.
