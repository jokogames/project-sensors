# Décisions

## egui / eframe pour l'interface
Une interface native en pur Rust, sans webview, qui tient dans un seul exe. Les jauges, mini-courbes et barres sont dessinées directement avec le painter d'egui.

## Une seule page
À la demande de l'utilisateur, les onglets du départ (Températures / Composants / Périphériques) ont été remplacés par une page unique :
- l'écran est regroupé dans la carte GPU ;
- l'audio dans la carte réseau ;
- un résumé du matériel s'affiche à côté des jauges.

L'écran cible fait 1366×768. Le bandeau du haut est compact pour que l'essentiel tienne sans défilement.

## Température du CPU : on passe par LibreHardwareMonitor
Lire les MSR demande un pilote noyau (voir [sensors.md](sensors.md)). On n'en embarque pas : WinRing0 est sur la liste noire des pilotes vulnérables de Microsoft, et installer un pilote est une décision de l'utilisateur. Si LibreHardwareMonitor tourne, ses sondes sont reprises automatiquement. Une intégration directe de PawnIO (le pilote signé que LHM utilise désormais) reste possible.

## Exécutable servi par la release GitHub
Le tag `v*` publie la release GitHub avec `pc-sensors.exe`, puis la page de téléchargement à `https://<hôte>/project-sensors/` (voir [deploy.md](deploy.md)). Le bouton pointe vers `releases/latest/download/pc-sensors.exe` : le serveur n'héberge que la page, et le lien suit toujours la dernière version.

## Données en `HashMap<String, Variant>`
Les requêtes WMI sont lues dans des maps génériques, avec les helpers `s`, `u` et `f`, plutôt que dans des structs serde. Les `uint64` de WMI arrivent sous forme de chaînes, et des propriétés manquent selon les machines : les maps tolèrent ces deux cas.
