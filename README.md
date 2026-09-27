# mini_mac

`mini_mac` est un compagnon de bureau inspiré du Macintosh, développé en Rust pour un
ESP32-C6 Super Mini et un écran OLED SSD1306 128×64.

Le projet agrège plusieurs sources de données réseau et les affiche sous forme d’écrans
automatiquement alternés. Le capteur capacitif TTP223 permet également de changer
d’écran manuellement.

## Fonctionnalités actuelles

- écran de démarrage bitmap ;
- connexion Wi-Fi et géolocalisation par adresse IP ;
- synchronisation NTP et horloge locale ;
- météo Open-Meteo avec icônes monochromes ;
- cours du Bitcoin et d’une action avec historique graphique ;
- glycémie locale provenant de Juggluco, avec conservation des anciennes données en
  cas d’erreur et indication des mesures trop anciennes ;
- rotation automatique des écrans et navigation tactile avec un TTP223 ;
- architecture séparant réseau, récupération des données, logique métier et dessin ;
- construction testée d’une requête locale Solarman V5/Modbus en lecture seule.

## Matériel

- ESP32-C6 Super Mini ;
- écran OLED SSD1306 128×64 en I²C ;
- capteur capacitif TTP223 ;
- pour la partie solaire : stick Wi-Fi Solarman LSW-3 et onduleur SOFAR HYD 6K-EP.

## Technologies

- Rust 2024 et `esp-idf-svc` ;
- `embedded-graphics` et `ssd1306` ;
- HTTP/HTTPS avec `embedded-svc` ;
- JSON avec `serde` et `serde_json` ;
- TCP local pour la future communication Solarman V5.

## Organisation du code

```text
src/
├── bin/main.rs       boucle principale et rafraîchissements
├── glucose/          récupération des données Juggluco
├── market/           Bitcoin et marché financier
├── network/          Wi-Fi, HTTP et géolocalisation
├── solarman/         protocole local Solarman V5 / Modbus
├── time/             synchronisation et heure locale
├── ui/               écran, navigation et fonctions de dessin
└── weather/          météo et icônes
```

## Configuration locale

Les identifiants ne doivent jamais être ajoutés au dépôt. La configuration locale
`.cargo/config.toml` est ignorée par Git et fournit actuellement les variables de
compilation nécessaires, notamment :

```text
WIFI_SSID
WIFI_PASSWORD
FINNHUB_TOKEN
```

L’adresse IP locale et le numéro de série du logger Solarman devront également rester
hors du code suivi par Git. Utiliser des variables d’environnement ou un fichier local
ignoré.

## Compiler et flasher

L’environnement Rust ESP-IDF doit être installé et la cible ESP32-C6 configurée.

```bash
cargo build
cargo run
```

Dans la configuration actuelle, le runner `espflash` flashe la carte puis ouvre le
moniteur série.

Les tests purs du protocole Solarman peuvent être lancés sur l’ordinateur sans carte :

```bash
rustc --edition 2024 --test src/solarman/protocol.rs -o /tmp/mini_mac_protocol_test
/tmp/mini_mac_protocol_test
```

## Intégration solaire locale

L’objectif est de lire localement le stick Solarman sur le port TCP `8899`, sans cloud
ni serveur intermédiaire :

```text
mini_mac → TCP local → stick Solarman → Modbus → onduleur SOFAR
```

Le constructeur actuel génère exclusivement la fonction Modbus `0x03` (lecture de
registres). Il ne contient aucun code d’écriture.

Le parcours détaillé, les règles de sécurité et tous les exercices restants sont dans
[docs/solarman-local-exercises.md](docs/solarman-local-exercises.md).

## État du projet

Projet personnel en développement. Les écrans principaux fonctionnent ; l’intégration
Solarman locale est en cours, au stade de la construction et de la validation du
protocole avant la première communication TCP depuis l’ESP32.
