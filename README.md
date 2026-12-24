# Togusa (`togusa.p.zacharie.org`)

Cockpit Section 9 ultra-rapide en **Rust (Axum + Tokio)** et **ES Modules natifs**, conçu selon les **12-Factor App** pour la planification agentique, la supervision des Pull Requests, des Issues GitHub, l'intégration Jira Cloud (Atlassian Connect) et l'orchestration Amaraki sur le cluster Kubernetes `jo3`.

## Architecture

```text
src/
├── main.rs            # Démarrage, logs structurés (stdout), graceful shutdown SIGTERM/SIGINT
├── config.rs          # Configuration 100% par variables d'environnement (12-Factor #3)
├── error.rs           # Mapping centralisé AppError -> HTTP JSON
├── state.rs           # AppState partagé + cache éphémère en mémoire (TTL configurable)
├── domain/            # Modèles métier purs (PRs, Issues, parsing AMARAKI_PLAN, requêtes Amaraki)
├── clients/           # Modules profonds : GitHub REST API (HTTP/2 pool, appels parallèles) & Amaraki
└── routes/            # Endpoints REST (/api/prs, /api/issues, /api/amaraki, /healthz, /readyz, /atlassian-connect.json)

static/                # Assets modulaires embarqués dans le binaire via rust-embed
├── index.html         # Shell HTML minimal (~100 lignes)
├── css/               # tokens.css, base.css, components.css
└── js/                # api.js, state.js, utils.js, components/*, views/*
```

## Harnesses, Secrets API & Quotas LLM Gratuits

Togusa centralise la configuration des harnesses d'agents (**Opencode / `pi`** et **KiroKli CLI**), des clés API pilotables (**DeepSIC**, **Mistral**) et des quotas LLM (**Antigravity**, **KiroKli**, modèles gratuits **Puncode**) dans [config/harnesses.yaml](config/harnesses.yaml) (surchargeable via `HARNESSES_CONFIG_PATH` / ConfigMap GitOps `jo3`).

Voir le guide détaillé : [docs/harnesses-and-quotas.md](docs/harnesses-and-quotas.md).

## Développement local

```bash
cp .env.example .env
LOG_FORMAT=pretty cargo run
```

Tests :

```bash
cargo test
```
