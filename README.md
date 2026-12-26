# mini_mac

`mini_mac` est un compagnon de bureau embarqué inspiré du Macintosh, développé en **Rust** pour un microcontrôleur **ESP32-C6 Super Mini** associé à un écran OLED **SSD1306 128×64**.

Il agrège des données issues d’API publiques et de services locaux (réseau domestique) pour les afficher sur une série d’écrans en rotation automatique, avec navigation manuelle via un capteur tactile capacitif **TTP223**. L’application est conçue pour rester fonctionnelle sur le réseau local même en cas de perte d’accès à Internet.

---

## Architecture générale

```text
                        ┌─────────────────────────────────────────┐
                        │           Sources de données            │
                        ├─────────────────────────────────────────┤
                        │ Internet : SNTP, ip-api, Open-Meteo,    │
                        │            CoinGecko, Finnhub           │
                        │ Local    : Juggluco (HTTP),             │
                        │            Solarman LSW-3 (TCP/Modbus)  │
                        └────────────────────┬────────────────────┘
                                             │ Wi-Fi (STA)
                                             ▼
┌───────────────┐       ┌─────────────────────────────────────────┐       ┌─────────────────────┐
│   TTP223      │ GPIO4 │            ESP32-C6 Super Mini          │ I²C0  │   OLED SSD1306      │
│ (Tactile)     ├──────►│  src/bin/main.rs (boucle + scheduler)   ├──────►│   128×64 (400 kHz)  │
└───────────────┘       │  network/ · time/ · weather/ · market/  │       │   GPIO6 (SDA)       │
                        │  glucose/ · solarman/ · ui/             │       │   GPIO7 (SCL)       │
                        └─────────────────────────────────────────┘       └─────────────────────┘
```

---

## Matériel et câblage

| Composant | Rôle | Interface / Brochage |
| :--- | :--- | :--- |
| **ESP32-C6 Super Mini** | Microcontrôleur RISC-V avec Wi-Fi 6 | Alimentation USB-C, UART/USB série |
| **OLED SSD1306 (128×64)** | Affichage monochrome 1-bpp | `I2C0` à 400 kHz — `SDA`: `GPIO6`, `SCL`: `GPIO7` |
| **TTP223** | Capteur tactile capacitif (changement d’écran manuel) | Entrée numérique `GPIO4` |
| **Solarman LSW-3 + SOFAR HYD 6K-EP** | Passerelle Wi-Fi et onduleur hybride *(intégration en cours)* | TCP local (port `8899`) → Modbus RTU |

---

## Stack technique et bibliothèques

### Langage et runtime embarqué

- **Rust** — Édition `2024`, MSRV `1.88`, toolchain `nightly` avec composant `rust-src` (`rust-toolchain.toml`).
- **ESP-IDF (via `esp-idf-svc`)** — Couche système temps réel (FreeRTOS, pile Wi-Fi/TCP/IP, TLS avec bundle de certificats `esp_crt_bundle_attach`, SNTP, NVS).
- **Configuration mémoire et optimisation** :
  - Pile de la tâche principale portée à **16 Ko** (`CONFIG_ESP_MAIN_TASK_STACK_SIZE=16384` dans `sdkconfig.defaults`).
  - Profils `dev` et `release` optimisés pour la taille (`opt-level = "s"`), avec `lto = "fat"` et `codegen-units = 1` en `release`.

### Dépendances Rust (`Cargo.toml`)

| Crate | Version | Rôle |
| :--- | :--- | :--- |
| `esp-idf-svc` | `0.51.0` | Wrappers Rust idiomatiques autour d’ESP-IDF (`binstart`, `native`, `std`) : Wi-Fi, HTTP/HTTPS, SNTP, HAL GPIO/I²C, NVS, logger |
| `embedded-svc` | `0.28.1` | Traits d’abstraction embarqués (client HTTP, utilitaires I/O) |
| `ssd1306` | `0.10.0` | Pilote de l’écran OLED SSD1306 en mode tampon graphique (`BufferedGraphicsMode`) sur I²C |
| `embedded-graphics` | `0.8.1` | Primitives 2D, polices bitmap (`FONT_10X20`), tracés de graphiques et rendu monochrome |
| `tinybmp` | `0.7.0` | Décodage de l’image bitmap de démarrage (`src/asset/images/hello2.bmp`) |
| `serde` / `serde_json` | `1.0.228` / `1.0.150` | Désérialisation des réponses JSON des API et services locaux |
| `anyhow` | `1.0` | Propagation et enrichissement contextuel des erreurs |
| `log` | `0.4` | Journalisation structurée reliée à `EspLogger` |
| `embuild` *(build)* | `0.33` | Intégration de l’environnement de compilation ESP-IDF dans `build.rs` |

---

## Services externes, API et protocoles appelés

Les requêtes HTTP/HTTPS utilisent `EspHttpConnection` avec un délai d’expiration de **7 secondes** et le bundle de certificats racine d’ESP-IDF pour TLS. En cas d’échec réseau, les dernières valeurs valides sont conservées en mémoire.

| Service / Protocole | Protocole & Endpoint | Authentification | Fréquence | Module |
| :--- | :--- | :--- | :--- | :--- |
| **SNTP** (`EspSntp`) | UDP / NTP (serveurs par défaut ESP-IDF) | Aucune | Au démarrage | `src/time/sync_time.rs` |
| **ip-api.com** | `HTTP GET` `/json?fields=status,city,country,timezone,offset,lat,lon` | Aucune | 5 min | `src/network/geo.rs` |
| **Open-Meteo** | `HTTP GET` `/v1/forecast` (`temperature_2m`, `weathercode`) | Aucune | 5 min | `src/weather/sync_weather.rs` |
| **CoinGecko (v3)** | `HTTPS GET` `/api/v3/simple/price?ids=bitcoin&vs_currencies=usd` | Aucune | 5 min | `src/market/sync_crypto.rs` |
| **Finnhub** | `HTTPS GET` `/api/v1/quote?symbol=QCOM` | Token (`FINNHUB_TOKEN`) | 5 min | `src/market/sync_market.rs` |
| **Juggluco** *(local)* | `HTTP GET` `http://192.168.1.<ip>:17580/sgv.json` | Aucune *(à sécuriser — #10)* | 60 s | `src/glucose/sync_glucose.rs` |
| **Solarman V5 / Modbus** *(local, WIP)* | `TCP` port `8899` — trames Solarman V5 encapsulant Modbus RTU `0x03` (CRC-16) | N° de série du logger | À venir | `src/solarman/protocol.rs` |

---

## Outillage de développement, build et validation

| Outil | Usage dans le projet |
| :--- | :--- |
| **`rustup` / `cargo`** | Gestion de la toolchain `nightly` (`rust-src`) et compilation croisée pour ESP32-C6 |
| **`embuild` & ESP-IDF** | Provisionnement et liaison du SDK ESP-IDF lors du `cargo build` (`build.rs`, `sdkconfig.defaults`) |
| **`espflash`** | Runner configuré pour flasher le firmware sur l’ESP32-C6 et ouvrir le moniteur série (`cargo run`) |
| **`clippy`** | Analyse statique et lints Rust (`.clippy.toml`) |
| **`rustc --test`** | Exécution rapide des tests unitaires purs (protocole Solarman / Modbus) directement sur l’hôte sans carte |
| **Python 3 — `scripts/gen_icons.py`** | Générateur d’icônes météo monochromes 48×48 (1-bpp, MSB-first) exportées en tableaux Rust (`src/weather/icons.rs`) |
| **Python 3 + `pysolarmanv5` — `solarman/test_solarman.py`** | Script de preuve de concept pour valider les registres Modbus de l’onduleur SOFAR avant implémentation en Rust |
| **`git` & GitHub CLI (`gh`)** | Gestion des branches de fonctionnalités et suivi des issues |

---

## Organisation du code

```text
.
├── build.rs                      # Bridge de build embuild / ESP-IDF
├── Cargo.toml                    # Dépendances et profils de compilation
├── rust-toolchain.toml           # Toolchain Rust nightly + rust-src
├── sdkconfig.defaults            # Paramètres ESP-IDF (stack principale 16 Ko)
├── docs/
│   └── solarman-local-exercises.md
├── scripts/
│   └── gen_icons.py              # Générateur d’icônes météo 48×48 (1-bpp)
├── solarman/
│   └── test_solarman.py          # Script PoC Python (pysolarmanv5)
└── src/
    ├── bin/main.rs               # Boucle principale, navigation tactile/auto et rafraîchissements
    ├── asset/                    # Polices et bitmaps embarqués
    ├── glucose/                  # Client local Juggluco
    ├── market/                   # Cours BTC (CoinGecko) et actions (Finnhub)
    ├── network/                  # Wi-Fi STA, client HTTP/HTTPS, géolocalisation IP
    ├── solarman/                 # Protocole Solarman V5 / Modbus RTU (lecture seule)
    ├── time/                     # Synchronisation SNTP et calcul de l’heure locale
    ├── ui/                       # Pilote OLED, machine d’états `Screen` et rendu par écran
    └── weather/                  # Client Open-Meteo et icônes météo
```

---

## Fonctionnalités actuelles

- Écran de démarrage bitmap (`hello2.bmp`).
- Connexion Wi-Fi STA et géolocalisation automatique par IP (ville, coordonnées, fuseau horaire).
- Synchronisation SNTP et horloge locale.
- Météo Open-Meteo avec icônes monochromes 48×48 associées aux codes WMO.
- Suivi du Bitcoin et d’une action (`QCOM`) avec historique graphique (30 points).
- Suivi de glycémie locale via Juggluco (valeur, tendance, âge de la mesure, courbe historique et conservation des données en cas d’erreur).
- Rotation automatique des écrans toutes les 20 secondes (protection anti-marquage OLED) et navigation manuelle via TTP223.
- Construction et validation unitaire de trames Solarman V5 / Modbus RTU en lecture seule (`0x03`).

---

## Configuration locale et sécurité

Les secrets ne doivent **jamais** être versionnés. Le fichier `.cargo/config.toml` est ignoré par Git et injecte les variables de compilation requises :

```text
WIFI_SSID
WIFI_PASSWORD
FINNHUB_TOKEN
```

L’adresse IP locale et le numéro de série du logger Solarman doivent également rester hors du dépôt (variables d’environnement `SOLARMAN_HOST` et `SOLARMAN_LOGGER_SERIAL` ou fichier local ignoré).

---

## Compiler, flasher et tester

L’environnement Rust ESP-IDF doit être installé et configuré pour la cible ESP32-C6.

```bash
# Compilation
cargo build

# Flash sur l’ESP32-C6 et ouverture du moniteur série via espflash
cargo run
```

Les tests unitaires du protocole Solarman s’exécutent directement sur la machine hôte, sans carte :

```bash
rustc --edition 2024 --test src/solarman/protocol.rs -o /tmp/mini_mac_protocol_test
/tmp/mini_mac_protocol_test
```

---

## Intégration solaire locale

L’objectif est de lire localement le stick Solarman sur le port TCP `8899`, sans cloud ni serveur intermédiaire :

```text
mini_mac → TCP local (8899) → stick Solarman LSW-3 → Modbus RTU (0x03) → onduleur SOFAR HYD 6K-EP
```

Le constructeur actuel génère exclusivement la fonction Modbus **`0x03`** (lecture de registres) et ne contient aucun code d’écriture. Le parcours détaillé, les règles de sécurité et les étapes restantes sont documentés dans [docs/solarman-local-exercises.md](docs/solarman-local-exercises.md).

---

## État du projet

Projet personnel en développement actif :
- Les écrans principaux (Horloge, Météo, Crypto, Bourse, Glycémie) et la refactorisation d’architecture sont fonctionnels sur les branches de développement.
- L’intégration Solarman locale est en cours sur la branche `solarman` (construction de requêtes validée par tests unitaires ; décodage des réponses et client TCP ESP32 en cours).
