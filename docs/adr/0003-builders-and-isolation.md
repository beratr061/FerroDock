# ADR 0003: Builders, build detection and compose isolation

Status: accepted (2026-12-02)

## Context

Applications could only be built from a Dockerfile. Dokploy and Coolify also build from plain source code, but ship Railpack, Nixpacks and Node tooling in the panel image or a helper image.

## Decisions

- **Builders run inside BuildKit.** A generated Dockerfile downloads the pinned tool with `ADD --checksum`, runs it on the source and exports only the plan. The panel image gains no tools, no host path is mounted, and the same call works against a remote engine.
- **Versions are pinned.** Railpack 0.44.0 (its frontend by digest) and Nixpacks 1.41.0. Changing a version also raises `BUILDERS_REVISION`, so old images are not reused. Nixpacks is in maintenance mode upstream; Railpack is the suggested default.
- **Railpack images are labelled in a second build.** Its frontend ignores `--label`, and the labels drive build reuse and cleanup.
- **Build secrets stay secrets.** The planner and every generated build step receive them as BuildKit secret mounts. They do not enter arguments, layers or the final environment.
- **Generated builds do not see `.git`.** Repositories and their submodules are checked out without symbolic links, so writing the plan next to the source cannot leave the build directory.
- **Railpack and Nixpacks applications receive `PORT`:** the container port of the first enabled domain, otherwise 3000. An explicit variable wins.
- **Static sites are copied, not built.** nginx serves a directory from the repository on port 80. Sites that need a build step use Railpack.
- **Detection reads the file list only.** It is a treeless-content clone (`--filter=blob:none`) that fetches at most three small Dockerfiles. Stored credentials are used only when the named application already clones from the same URL.
- **Git credentials are bound to the repository's host,** so submodules elsewhere never receive them.
- **Isolated stacks get a network owned by the panel.** It replaces the stack's `default` network and Traefik joins it. The panel reconnects Traefik when either of them restarts. An isolated stack cannot reach other applications or panel databases; that is the point of the option, so it is off by default.
- **Untrusted stacks may only name their own volumes and networks.** An explicit `name:` must start with the stack's project name. Otherwise a stack could mount the volume of another application or of the panel itself.
- **The compose preview never resolves variables,** so it can be shown without revealing secrets.

## Not done

Uploading an archive as a source is left out. It needs its own storage and retention rules and has no webhook, rollback source or history.
