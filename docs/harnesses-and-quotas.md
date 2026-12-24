# Harnesses, Secrets API & Quotas LLM Gratuits (Togusa)

Ce guide explique comment configurer et étendre les harnesses d'exécution d'agents (**Opencode**, **KiroKli**), les clés API (**DeepSIC**, **Mistral**) et les quotas de modèles LLM gratuits (**Puncode**, **KiroKli**) dans Togusa.

## 1. Fichier de configuration unique (`config/harnesses.yaml`)

Togusa charge sa configuration depuis le chemin défini par `HARNESSES_CONFIG_PATH` (par exemple un ConfigMap monté via Helm/ArgoCD dans `jo3`). Si la variable n'est pas définie ou que le fichier est absent, la configuration embarquée `config/harnesses.yaml` est utilisée par défaut.

### Ajouter un harness

Ajoutez une entrée sous `harnesses:` dans `config/harnesses.yaml` :

```yaml
harnesses:
  - name: opencode
    display_name: "Opencode (pi)"
    repo_url: "https://github.com/earendil-works/pi"
    entrypoint: "togusa-harness-runner opencode --repo {{repo_url}} --model {{model}}"
    description: "Harness OpenCode basé sur earendil-works/pi"
    agent_id: "opencode-pi"
    supported_providers: [puncode, deepsic, mistral]
    default_model: "puncode/qwen3-coder-free"
    enabled: true
```

Champs obligatoires :
- `name` : identifiant minuscule alphanumérique (`-` et `_` autorisés).
- `repo_url` : URL HTTP(S) du dépôt ou de la CLI du harness.
- `entrypoint` : modèle de commande (placeholders `{{repo_url}}` et `{{model}}` résolus au lancement).

Vous pouvez également enregistrer un harness dynamiquement via l'API :

```bash
curl -X POST https://togusa.p.zacharie.org/api/harnesses \
  -H "Content-Type: application/json" \
  -d '{"name":"my-harness","repo_url":"https://github.com/org/repo","entrypoint":"togusa-harness-runner opencode --model {{model}}"}'
```

Un script wrapper `scripts/togusa-harness-runner` est fourni pour abstraire le lancement de `opencode` (`pi`) et `kirokli` (`kiro-cli`).

## 2. Gestion sécurisée des clés API (DeepSIC & Mistral)

Les clés API ne doivent **jamais** être commitées en clair dans Git. Elles sont déclarées par référence dans `config/harnesses.yaml` :

```yaml
secrets:
  - env_var: DEEPSIC_API_KEY
    provider: deepsic
    display_name: "DeepSIC API"
    vault_path: "secret/togusa/deepsic"
  - env_var: MISTRAL_API_KEY
    provider: mistral
    display_name: "Mistral API"
    vault_path: "secret/togusa/mistral"
```

### Injection via Vault / Kubernetes Secrets (`jo3`)

Configurez les chemins Vault `secret/togusa/deepsic` et `secret/togusa/mistral` (ou un Kubernetes Secret projeté dans les variables d'environnement `DEEPSIC_API_KEY` et `MISTRAL_API_KEY`).

### Mise à jour via l'UI ou l'API

- **UI** : onglet **Quota** → section **Clés API & Secrets (DeepSIC / Mistral)**.
- **API** :

```bash
curl -X PUT https://togusa.p.zacharie.org/api/secrets/DEEPSIC_API_KEY \
  -H "Content-Type: application/json" \
  -d '{"value":"<votre-cle-api>"}'
```

> **Sécurité** : `GET /api/secrets` et `GET /api/quota/overview` ne retournent jamais les clés en clair — uniquement le statut (`configured`), le chemin Vault et un aperçu masqué (`••••1234`).

## 3. Quotas LLM Gratuits (Puncode) & Quota Tokens KiroKli

### Ajouter des modèles gratuits Puncode

Ajoutez vos modèles sous `quotas.free_llms:` dans `config/harnesses.yaml` :

```yaml
quotas:
  free_llms:
    - id: "puncode/qwen3-coder-free"
      provider: puncode
      provider_type: free-llm
      model: "qwen3-coder-free"
      display_name: "Qwen3 Coder (Puncode Free)"
      limit_tokens_24h: 1000000
      limit_requests_24h: 500
```

### Alimenter les compteurs d'usage

Les orchestrateurs ou wrappers peuvent pousser la consommation en temps réel vers `POST /api/quota/usage` :

```bash
# Modèle gratuit Puncode
curl -X POST https://togusa.p.zacharie.org/api/quota/usage \
  -H "Content-Type: application/json" \
  -d '{"provider_type":"free-llm","model_id":"puncode/qwen3-coder-free","tokens":12500,"requests":1}'

# Quota KiroKli
curl -X POST https://togusa.p.zacharie.org/api/quota/usage \
  -H "Content-Type: application/json" \
  -d '{"provider_type":"kirokli","tokens":8000,"requests":1}'
```

## 4. Lancer un agent avec Harness & Modèle LLM

Depuis l'onglet **Agents** :
1. Vérifiez les harnesses dans **Harnesses disponibles** (`Opencode (pi)` et `KiroKli CLI`).
2. Utilisez le formulaire **Lancer un agent avec Harness & Modèle LLM** pour choisir le harness, un modèle gratuit Puncode (ou `kirokli/default`), le dépôt cible et l'instruction.
3. L'endpoint `POST /api/agents/launch` transmet à Amaraki le harness résolu, le modèle choisi et les références Vault/env des secrets (`DEEPSIC_API_KEY`, `MISTRAL_API_KEY`).
