# ADR 0008: Teams, templates and organizing

Status: accepted (2026-12-03)

## Context

Until now one person owned a panel. Everything was set up by hand, one application at a time.

## Decisions

### Teams and access

- **An invitation is a link that works once, for three days.** The panel shows it to the person who invites, so no mail server is needed. Only a hash is stored.
- **A member has one role in an organization** and can be limited to chosen projects. The check sits in front of every route: a new route is closed to limited members until it is listed as shared or belongs to a project.
- **The panel itself belongs to the first organization.** Other organizations cannot use the panel's own server, its updates or its backups.
- **Every server belongs to one organization, so the workloads of two organizations never share a Docker.** That is why one workload network per server is enough. Letting organizations share a server would need a network per organization first.
- **API keys carry scopes** (read, read secrets, deploy, write, delete) on top of a role. A key can never create keys or members. The screen warns two weeks before a key expires.
- **Deleting things, exporting the master key and making keys ask for the password again.** The answer is remembered for five minutes in that session.

### Service templates

- **The format is Coolify's**: a compose file with `SERVICE_PASSWORD_*`, `SERVICE_URL_*`, `content:` and `exclude_from_hc`. Every template in the catalogue (359 today) can be read by the panel. The panel downloads the catalogue once a day, keeps the last copy for when the source is down, and ships neither templates nor logos itself. `FERRODOCK_TEMPLATES_URL` points it somewhere else. Coolify is published under the Apache License 2.0, and the screen names it as the source.
- **A template becomes an ordinary application** whose source is a compose file stored in the panel. The same source type is offered for pasting your own file. Reading the file back needs the developer role, because it can contain passwords.
- **Special variables are filled in at deployment time.** Secrets are generated once and kept as encrypted variables, so they survive later deployments. Addresses follow the domains of the application. A value set by the user always wins.
- **The file is rewritten before it runs.** Files given as `content:` go into a folder named after their hash, so a change recreates the container. Relative folders become named volumes. Fixed container names become network aliases. Services without a restart policy get `unless-stopped`, and services that only run once are not waited for.
- **Templates run on their own network and pass the same safety check** as every other stack. About 40 of them ask for the Docker socket, extra capabilities or similar access. They are refused until the owner marks the application as trusted, and the screen says so before installing.

- **Names that belong to the panel are refused in every untrusted stack.** Docker answers to service names, host names and aliases on a network, and the proxy finds the panel and the applications that way. A stack that called a service `ferrodock` could have received sign-ins meant for the panel, so names starting with `ferrodock` or `fd-` are reserved.

### Organizing

- **Copying an application copies how it runs, not what it holds.** Domains, published ports, trust, webhooks, backups and stored data stay behind, and scheduled tasks start switched off. Copying a database starts an empty one with a new password.
- **Moving changes only the environment.** Containers are not touched.
- **Tags belong to applications.** Deploying a tag starts what the member can reach, and reports how many were queued and refused.
- **The maintenance page is a small nginx container per server,** started when the first domain needs it and removed with the last. Traefik has no static response of its own. It answers with status 503, in English or Turkish.

## Not done

- Deleting an application that is in maintenance leaves the maintenance container running until the next change on that server.
- Sending invitations by email, and roles per environment.
- Copying or moving between servers, copying data, and building on a separate server.
- Recording terminal sessions, a file browser for containers and file transfer.
- SQLite instead of PostgreSQL for the panel.
- `ferrodock import dokploy` and a command line client. The HTTP API covers the same ground and is documented in `openapi.json`.
