# ADR 0005: Remote servers

Status: accepted (2026-12-03)

## Context

Everything ran on the server the panel was installed on. Teams want to keep the panel small and run applications and databases elsewhere, without installing and updating another agent on every machine.

## Decisions

### Connection

- **SSH only, no agent.** The panel keeps one SSH connection per server and forwards the server's Docker socket to a private socket in its data folder. The Docker API, `docker build` and `docker compose` all use that socket, so remote and local deployments share the same code.
- **No registry is needed.** Images are built on the server that runs them.
- **The first host key is remembered.** If it changes, the panel refuses to connect until an owner confirms that the server was reinstalled. The check happens before the login, so a wrong machine never sees a command.
- **Ed25519 and ECDSA keys only.** Keys are created by the panel or imported, encrypted with the master key and never returned.

### Servers

- **The port check before switching traffic only runs on the panel's own server.** Container addresses are private to each Docker, so the same address on the panel's server can belong to another container. On remote servers the health check decides; without one the container has to keep running for five seconds.
- **An empty `server_id` means the panel's own server.** A workload gets its server when it is created and keeps it.
- **Checking changes nothing.** Setup is a separate step that the owner starts. It installs Docker with the official script if it is missing, and adds the network, the folders and the proxy. It runs as root or through `sudo` without a password.
- **The proxy on a server uses the settings of the panel's proxy,** and can be turned off per server.
- **Removing a server never touches it.** The panel only forgets it.
- **Compose files are checked on the panel,** then the checked files are copied to the server. Files that a container wrote as root are removed by a short-lived helper container.
- **Lost connections are noticed within a few minutes.** The panel watches the events of servers in use. After three failures it marks the server and publishes one `server.unreachable` notice, then recovers by itself.

### Access

- **Server shells and server commands are off by default and need two permissions:** the owner role and a switch on that server. One function decides this for terminals, scheduled commands and runs that are already planned.
- **On the panel's own server they run through a privileged helper container,** because the panel itself is unprivileged. Admins cannot open a shell in helper containers.
- **The security check is read-only** and reports the firewall, SSH settings, intrusion blocking, updates and open ports.
- **Only owners see server details.** Developers see names and states so that they can choose a server.

## Not done

- A separate build server with registry management.
- Moving a workload to another server.
- Docker cleanup and disk warnings on remote servers. Both still cover only the panel's own server.
- Fixing what the security check finds.
