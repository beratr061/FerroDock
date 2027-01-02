# ADR 0006: Metrics and request log

Status: accepted (2026-12-03)

## Context

Dokploy runs a separate monitoring service on every server. FerroDock has to show the same basics, processor, memory, disk, network and proxy requests, while the panel itself stays under 30 MiB when idle.

## Decisions

### Server metrics

- **No agent.** Once a minute the panel reads `/proc` and the disk on its own server. On a remote server it runs one read-only command over the SSH connection it already has.
- **Readings are kept for 24 hours.** The charts show the last 1, 6 or 24 hours, averaged by the database over 1, 2 or 5 minutes. Missing readings leave a gap in the line.
- **Host traffic needs two extra folders.** A container sees only its own network counters, so `/sys/class/net` and `/sys/devices` of the host are mounted read-only. The first release mounted `/proc/1/net/dev` instead, which the container runtime on Ubuntu 26.04 refuses, so the panel did not start there. That file is still read on installations that have it; running `install.sh` again replaces it. Without it the network chart stays empty and the rest works.
- **Measuring can be turned off per server.**

### Container metrics

- **Live only.** The panel asks Docker every five seconds, and only while someone has the page open and visible. The browser keeps the last 15 minutes. Nothing is written to the database.

### Alerts

- **Processor and memory alert when the mean of five minutes is above the limit,** so a short build does not send a message. Disk uses the latest reading. A reminder follows every six hours.
- **The disk limit of the panel's own server stays in the cleanup settings,** where it already was. Remote servers have their own disk limit.

### Request log

- **Off by default and switched on per application.** Traefik writes an access log only for the routers that ask for it. Switching changes the dynamic configuration, so the proxy is not restarted.
- **The log goes to the proxy's standard output.** Docker rotates it at three files of 10 MB, and the panel reads the last 20,000 lines through the Docker API, locally and over SSH. No log file is shared with the panel.
- **Only nine fields are kept.** Query strings, headers and cookies are dropped before the line is written. Client addresses are personal data, so reading the log needs the developer role and switching it is recorded in the audit log.

### Memory of the panel

- **Transparent huge pages are turned off for the allocator** (`MIMALLOC_ALLOW_THP=0` in the image). On hosts that always use huge pages, each small allocation area took 2 MiB or more. Resident memory after a start fell from 44 to 26 MiB, of which about 17 MiB is the program file itself. After deployments and open charts it settled at 35 MiB, or 15 MiB as Docker counts it, because the allocator keeps some freed memory.

## Upgrading

A self-update replaces only the panel image. To get the request log and the host network numbers, run `install.sh` again on the panel's server and "Setup" again on each remote server.

## Not done

- History of single containers.
- Metrics export for Prometheus or similar.
- Docker cleanup on remote servers.
