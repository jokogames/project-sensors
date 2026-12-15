# Développement

Prérequis : Rust stable (MSVC) et Windows 10 ou 11.

```powershell
./run.ps1                             # l'application, en release
./run.ps1 -Debug --dump               # tout l'inventaire et les températures dans la console
./run.ps1 -Debug --screenshot a.png   # capture la fenêtre au bout de 6 s, puis quitte
./run.ps1 -Debug --screenshot b.png --scroll 500   # même chose, page défilée de 500 px
```

La build release n'a pas de console (`windows_subsystem = "windows"`) : `--dump` n'affiche donc rien qu'en build debug.

`--screenshot` permet de vérifier le rendu sans accès à l'écran. La fenêtre fait alors 1366 px de large, la taille de l'écran cible (voir [decisions.md](decisions.md)).

## Vérifications (les mêmes que la CI)

```powershell
./run.ps1 -Check   # format et clippy
./run.ps1 -Test
```

## CI

`.github/workflows/ci.yml` ne tourne que sur un tag `v*` (rien sur les push de branche ni les pull requests). Son job **Build** (`windows-latest`) vérifie que le tag correspond à la version de `Cargo.toml`, lance fmt, clippy, les tests et la build release, puis garde `pc-sensors.exe` comme artefact. Son job **Deploy** publie la release GitHub et la page de téléchargement (voir [deploy.md](deploy.md)).

Cycle de travail : une seule branche, `main`, sur laquelle on commite directement. Publier une version : monter `version` dans `Cargo.toml`, commiter, puis `git tag v<version>` et `git push origin v<version>`.
