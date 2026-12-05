# Développement

Prérequis : Rust stable (MSVC) et Windows 10 ou 11.

```powershell
cargo run --release              # l'application
cargo run -- --dump              # tout l'inventaire et les températures dans la console
cargo run -- --screenshot a.png  # capture la fenêtre au bout de 6 s, puis quitte
cargo run -- --screenshot b.png --scroll 500   # même chose, page défilée de 500 px
```

La build release n'a pas de console (`windows_subsystem = "windows"`) : `--dump` n'affiche donc rien qu'en build debug.

`--screenshot` permet de vérifier le rendu sans accès à l'écran. La fenêtre fait alors 1366 px de large, la taille de l'écran cible (voir [decisions.md](decisions.md)).

## Vérifications (les mêmes que la CI)

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## CI

`.github/workflows/ci.yml` tourne sur `windows-latest` à chaque push sur `dev` ou `main` et à chaque pull request. Elle lance fmt, clippy, les tests et la build release, puis publie `pc-sensors.exe` comme artefact.

Cycle de travail : on travaille sur `dev`, puis on fusionne dans `main` une fois la CI verte et le feu vert donné. Il n'y a pas encore de workflow de déploiement (voir [decisions.md](decisions.md)).
