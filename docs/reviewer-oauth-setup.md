# Dedicated Reviewer Access Setup (GitHub OAuth & Private Issue Repo)

This guide describes how to deploy an isolated Togusa review instance (initially for **Cedric Hoarau**, `hoaruc@hotmail.com`) with GitHub OAuth login and direct issue creation into a private GitHub repository (`JZacharie/togusa-cedric-review`).

## Overview

- **Instance URL**: `https://togusa-cedric.p.zacharie.org`
- **Namespace**: `togusa-cedric` (isolated from the main `togusa` production instance)
- **Authentication**: GitHub OAuth (`scope=read:user user:email`) with strict email allowlist (`GITHUB_OAUTH_ALLOWED_EMAILS=hoaruc@hotmail.com`)
- **Issue Creation Target**: Private repository `JZacharie/togusa-cedric-review`
- **Observability**: Structured JSON audit logs (`audit: true`) + Prometheus counters on `/metrics`:
  - `togusa_oauth_login_total{status="success|denied|error"}`
  - `togusa_oauth_logout_total`
  - `togusa_issue_create_total{status="success|error|unauthorized"}`

## 1. Create the Private Review Repository

```bash
gh repo create JZacharie/togusa-cedric-review --private \
  --description "Private UX review feedback issues from Cedric Hoarau"
```

Invite Cedric as a collaborator with **write (`push`)** access:
- Either via GitHub UI (*Settings → Collaborators*), or
- Using the workflow `.github/workflows/invite-reviewer.yml` (`workflow_dispatch`) with secret `REVIEW_REPO_ADMIN_TOKEN`.

## 2. Create a GitHub OAuth App

In GitHub (*Settings → Developer settings → OAuth Apps → New OAuth App*):

- **Application name**: `Togusa Cedric Review`
- **Homepage URL**: `https://togusa-cedric.p.zacharie.org`
- **Authorization callback URL**: `https://togusa-cedric.p.zacharie.org/api/auth/github/callback`

Save the generated `Client ID` and `Client Secret`.

## 3. Store OAuth Secrets in Vault

Write the secrets to Vault at path `secret/togusa/cedric-oauth` (referenced by `ExternalSecret` `togusa-cedric-secrets`):

```bash
vault kv put secret/togusa/cedric-oauth \
  GITHUB_OAUTH_CLIENT_ID="<client-id>" \
  GITHUB_OAUTH_CLIENT_SECRET="<client-secret>"
```

Ensure `secret/ai/amaraki` contains `GITHUB_TOKEN` with `repo` scope able to create issues in `JZacharie/togusa-cedric-review` (or replace the `remoteRef` in `deploy/cedric-review/manifests.yaml` with a scoped PAT).

## 4. Deploy to Kubernetes (`togusa-cedric`)

Ensure the TLS secret `tls-zacharie-org` and `regcred` image pull secret are replicated into `togusa-cedric`, then apply:

```bash
kubectl apply -f deploy/cedric-review/manifests.yaml
kubectl wait --for=condition=ready pod -l app=togusa-cedric -n togusa-cedric --timeout=180s
```

## 5. Verify Endpoints & Audit Logs

1. `GET https://togusa-cedric.p.zacharie.org/api/auth/status` returns `oauthEnabled: true`, `issueCreationEnabled: true`, `targetIssueRepo: "JZacharie/togusa-cedric-review"`.
2. Open the UI and click **Connexion GitHub** (`/api/auth/github/login`).
3. Verify login with `hoaruc@hotmail.com` succeeds; any email outside `GITHUB_OAUTH_ALLOWED_EMAILS` receives `403 Forbidden`.
4. Open the **Issues** view, click **Nouvelle issue**, enter a title, description, and optional labels, and confirm the issue is created in `JZacharie/togusa-cedric-review`.
5. Check structured logs for `audit: true` entries (`auth.oauth.login`, `issue.create`) and `/metrics` counters.

## Environment Variables Reference

| Variable | Default | Description |
|---|---|---|
| `GITHUB_OAUTH_ENABLED` | auto (true if ID & secret set) | Enables GitHub OAuth login flow and session enforcement on `POST /api/issues` |
| `GITHUB_OAUTH_CLIENT_ID` | — | GitHub OAuth App Client ID |
| `GITHUB_OAUTH_CLIENT_SECRET` | — | GitHub OAuth App Client Secret |
| `GITHUB_OAUTH_REDIRECT_URI` | `{BASE_URL}/api/auth/github/callback` | OAuth callback URL |
| `GITHUB_OAUTH_BASE_URL` | `https://github.com` | Override for local mock OAuth testing |
| `GITHUB_OAUTH_ALLOWED_EMAILS` | empty (allow any verified email) | Comma-separated allowlist of verified emails |
| `GITHUB_ISSUE_TARGET_REPO` | — | Fixed `owner/repo` target for `POST /api/issues` |
| `GITHUB_ISSUE_CREATION_ENABLED` | auto (true if target repo set) | Shows the **Nouvelle issue** button in the Issues UI |

## Adding Future Reviewers

1. Copy `deploy/cedric-review/manifests.yaml` for a new namespace/instance or append the reviewer's verified email to `GITHUB_OAUTH_ALLOWED_EMAILS`.
2. Run `.github/workflows/invite-reviewer.yml` with the reviewer's GitHub username and `permission=push`.
