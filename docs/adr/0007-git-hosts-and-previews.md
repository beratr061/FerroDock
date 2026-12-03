# ADR 0007: Git connections, previews and automatic deployments

Status: accepted (2026-12-03)

## Context

Until now an application knew only a repository address. Each one needed its own deploy key and its own webhook, and pull requests could not be tried before merging.

## Decisions

### Git connections

- **A connection belongs to the organization.** Admins add and remove it, developers pick repositories and branches from it. Credentials are stored encrypted and never returned.
- **GitHub is connected through a private GitHub App** made from a manifest, so nobody copies keys. The setup state is random, stored as a hash, tied to the user and the organization, used once and valid for an hour. The app asks for reading code and for writing pull requests and commit statuses, nothing else. Each clone uses a token for that one repository. Only github.com is supported.
- **GitLab, Gitea and Forgejo use an access token.** The plan was OAuth, but that means registering an application on every server by hand and refreshing tokens, and gives the same access in the end.
- **One webhook address per connection.** GitHub calls it through the app. On the other hosts the panel adds the hook to the repository when an application starts to use it. Deliveries are signed and matched to applications by repository.
- **The panel does not follow redirects of a Git host** and reads at most 8 MB per answer, so a token is sent only to the address that was entered.

### Previews

- **A preview is an application of its own** that points to its parent. Deployments, logs, usage and routing work without special cases. It is hidden from the project and has no settings of its own.
- **Production does not leak into it.** A preview gets only the preview variables. Host ports, host folders, container files and the trust of a compose file are left out, and volumes start empty.
- **Pull requests from forks are never deployed.** Anyone can open one, and a build runs their code on the server. Who can push to the repository can read the preview variables, and the screen says so.
- **Closing, merging or removing the required label deletes the preview** with its containers, volumes and images. Removal is a job in the same queue as the deployments of that preview, so the two cannot overlap.
- **One comment per pull request, edited in place,** and a commit status. Commit statuses work the same on every host, so GitHub deployments are not used.
- **The address comes from a pattern** with `{{pr}}`, or from sslip.io when it is empty.

### What starts a deployment

- **An application deploys on pushes, on tags that match a pattern, or only by hand.** A tag is refused when a branch has the same name, because Git would check out the branch.
- **`[skip ci]` and `[ci skip]` are honoured.** Pull request events do not contain the commit message, so the panel asks the host for it.
- **Image applications have a webhook too.** Registries cannot sign requests, so the address itself contains the secret. It is shown once, compared in constant time and can be replaced. An announced tag must match the tag of the application.

## Not done

- GitHub Enterprise Server, and pull requests from Bitbucket.
- Previews for applications without a connection.
- A compose file with fixed host ports conflicts with its own previews.
- Deleting an application removes its previews, but leaves their last comment as it is.
