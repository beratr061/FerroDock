# ADR 0004: Notifications, scheduled tasks and Docker cleanup

Status: accepted (2026-12-03)

## Context

The panel knew about failed deployments, missing backups and crashing containers, but told nobody. Recurring commands and disk cleanup had to be set up by hand on the server.

## Decisions

### Notifications

- **Features publish, channels subscribe.** Deployments, backups, tasks and monitors put a notice on the event bus. Only the dispatcher knows about channels, so features never call each other.
- **Each channel picks its events and its language.** Slack, Discord, Telegram, email, ntfy, Gotify and a signed webhook are supported.
- **Secrets stay with their destination.** Slack and Discord addresses and all tokens are encrypted and never returned. Changing the server of a channel requires its secret again, so a stored token cannot be sent elsewhere. Redirects are not followed.
- **Repeating conditions are throttled in the database,** so a restart does not repeat them: crash loops every 6 hours per container, disk warnings every 12 hours.
- **Only admins and owners manage channels.** A webhook may point at a private address on purpose; the panel reports only whether the delivery worked, never the response.

### Scheduled tasks

- **Commands run inside the application's container,** never on the host. Commands on servers belong to the remote server work.
- **Stopping a command stops what it started.** Docker cannot end an exec, so every run carries a marker in its environment. On timeout or cancel the panel signals every process with that marker, first TERM and then KILL.
- **Runs of one task never overlap.** A run that is due while the previous one is active is recorded as skipped.
- **Tasks are not repeated after a restart.** The panel cannot know how far a command got, so the run is marked as interrupted.
- **Tasks and cleanup use a separate maintenance queue,** so a long task does not block a deployment.

### Cleanup

- **Off by default, owner only.** It affects the whole server, including containers the panel did not create.
- **Objects are chosen by the panel, not by `docker prune`.** Prune cannot express the rules: nothing labelled by FerroDock, no image kept for a rollback, no container that stopped less than an hour ago, no network that a stopped container still refers to, and no named volume.
- **Cleanup waits for exclusive access.** Every deployment, backup and database job holds a shared lock. Cleanup gives up after two hours and records why.
- **A full disk can trigger it,** at most once every 6 hours.
- **The number of images kept per application is a setting** (default 5).

### Backups

- **Retention has three limits:** count, age and total size. The newest successful backup is never removed by age or size.
- **MySQL and MariaDB dumps are compressed.** Older uncompressed dumps can still be restored.
- **An overdue backup raises its own event,** because a schedule that stopped running produces no failure.

### Logs

- **A daily sweep deletes logs whose deployment or task run no longer exists,** for example after an application was deleted.

## Not done

Teams, Mattermost and Pushover channels, and a "server unreachable" event, which needs remote servers first.
