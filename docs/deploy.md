# CI et déploiement

Tout part d'un tag `v*` poussé sur GitHub ; rien ne tourne sur les push de branche. Le tag doit correspondre à la version de `Cargo.toml` (`v0.1.0` pour `version = "0.1.0"`), sinon la CI s'arrête.

## Workflow `.github/workflows/ci.yml`

| Job | Machine | Étapes |
|---|---|---|
| **Build** | Windows | vérification du tag, `cargo fmt --check`, clippy sans warning, tests, build release, envoi de l'exécutable en artefact |
| **Deploy** | Ubuntu | récupère l'exécutable, prépare la clé SSH, publie la release GitHub du tag (marquée « latest ») avec `pc-sensors.exe`, puis lance `deploy/deploy.sh` |

Secrets du dépôt : `DEPLOY_HOST`, `DEPLOY_SSH_KEY` (clé privée sans phrase de passe, dédiée à ce dépôt), `DEPLOY_USER` (facultatif, `root` par défaut). La clé publique correspondante doit figurer dans les `authorized_keys` de cet utilisateur sur le serveur.

## Serveur

Il suffit qu'Apache serve `/var/www/html` à la racine du site. `deploy/deploy.sh` crée `/var/www/html/project-sensors` au premier passage ; aucune configuration web n'est touchée.

## Publication

`deploy/deploy.sh` génère la page à partir de `deploy/site/index.html` (version, taille, date, SHA-256 de l'exécutable), l'envoie, la met en place par renommage, puis vérifie qu'elle répond 200 avec la bonne version. Le bouton de téléchargement pointe vers `releases/latest/download/pc-sensors.exe` : le serveur n'héberge que la page.

Pour seulement générer la page en local :

```powershell
bash deploy/deploy.sh --exe target/release/pc-sensors.exe --version 0.1.0 --stage-only
```

## Publier une version

1. Monter `version` dans `Cargo.toml`, commiter, pousser.
2. `git tag v<version>` puis `git push origin v<version>`.
