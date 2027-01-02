# ADR 0009: Overview and service state

Status: accepted (2027-01-02)

## Context

Databases showed whether they were running, applications did not. Answering "is everything up?" meant opening every application. Starting or stopping an application meant finding its container on the server page. The project page stacked applications, databases, environments, variables and settings on one screen, with two separate environment switches.

## Decisions

### One state per service

- **`GET /services` returns every application and database the caller may see, with one state**: running, deploying, unhealthy, stopped, failed, not deployed or unreachable. Lists, headers, the overview and the command palette all read this one answer, so they cannot disagree.
- **The state is read from Docker, not remembered.** The panel lists the containers of every server once per request and matches them by label. Nothing new is stored, and there is no background poller.
- **A server that does not answer within six seconds makes its services "unreachable"**, not "stopped". The panel does not guess.
- **A running service whose last deployment failed stays "running"** and is marked as needing attention: the old version still serves traffic.
- **Previews are left out.** They belong to their application and have their own tab.
- **Limited members see only their projects**, in the same query that lists services and recent deployments.

### Start, stop and restart

- **The actions work on the containers that exist.** They do not build, pull or change configuration. That remains a deployment.
- **They are refused while a deployment runs**, because both would change the same containers.
- **They need the developer role, and the deploy permission for API keys**, and are written to the audit log.

### Interface

- **The first page is an overview**: counts, what needs attention, and the latest deployments. A new panel shows the first three steps instead.
- **Projects, applications, databases and servers use the same tab strip, breadcrumb and danger zone.** Deleting is always the last thing on the settings tab.
- **One environment switch per project**, kept in the address, so a link opens the same view. A chosen deployment is kept in the address too.
- **Usage and requests became one Monitoring tab.** Links to the old tabs still work.
- **Settings are grouped** into your account, organization and panel.
- **Successful changes are confirmed by a short message that is announced to screen readers.** Errors stay next to the thing that failed and do not disappear.

## Not done

- A drawn map of services and their connections. The list shows the same state and works on a phone and with a keyboard.
- Recent deployments of databases on the overview. Only applications keep a deployment history.
- Starting or stopping several services at once.
