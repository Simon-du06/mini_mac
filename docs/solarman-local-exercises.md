# Parcours d’intégration locale Solarman V5

Ce document permet de reprendre l’intégration sans dépendre d’un historique de
conversation. Il décrit ce qui est terminé et tous les exercices nécessaires pour
obtenir une première lecture locale fiable du SOFAR HYD 6K-EP.

## Objectif final

    ESP32-C6 → TCP port 8899 → stick LSW-3 → Solarman V5 → Modbus RTU → SOFAR

Les premières données ciblées sont l’état de l’onduleur, la production PV, le réseau
et la batterie.

## Règles de sécurité

1. Le client doit rester strictement en lecture seule.
2. La seule fonction Modbus autorisée est 0x03 (Read Holding Registers).
3. Ne jamais générer les fonctions d’écriture 0x05, 0x06, 0x0F ou 0x10.
4. Ne pas accepter un function_code fourni dynamiquement par l’appelant.
5. Commencer avec les registres déjà validés par pysolarmanv5.
6. Utiliser de petites quantités de registres lors des premiers essais.
7. Définir des timeouts de connexion, lecture et écriture.
8. Une erreur solaire ne doit jamais terminer la boucle principale.
9. Ne jamais publier l’IP, le numéro complet du logger ou les secrets.
10. Fermer la connexion après chaque échange tant que le stick n’est pas maîtrisé.

## Registres déjà validés

| Groupe | Départ | Quantité | Données principales |
|---|---:|---:|---|
| État | 0x0404 | 1 | 2 signifie « connecté au réseau » |
| Réseau | 0x0484 | 2 | fréquence et puissance de sortie |
| PV1/PV2 | 0x0584 | 6 | tension, courant et puissance |
| Puissance PV | 0x05C4 | 1 | puissance PV agrégée |
| Batterie | 0x0604 | 6 | tension, courant, puissance, température, SOC, SOH |

Pour le premier échange réel, utiliser uniquement 0x0404 avec une quantité de 1.

## État actuel

Le fichier src/solarman/protocol.rs sait déjà :

- calculer le CRC16 Modbus ;
- construire une lecture Modbus fonction 0x03 ;
- construire le payload et l’en-tête Solarman ;
- calculer le checksum Solarman et ajouter 0x15 ;
- exposer un constructeur public de lecture ;
- garantir par test que le code Modbus reste 0x03.

Les sept tests actuels se lancent sans carte :

    rustc --edition 2024 --test src/solarman/protocol.rs -o /tmp/mini_mac_protocol_test
    /tmp/mini_mac_protocol_test

---

# Partie I — Exercices terminés

## Exercice 01 — CRC16 Modbus

Compétences : XOR, décalage, bits, types entiers et test à partir d’une capture réelle.

Validation :

    entrée : 01 03 04 04 00 01
    CRC :    0xFBC4
    octets : C4 FB

## Exercice 02 — Requête Modbus en lecture seule

Construire une requête à partir de l’esclave, du registre et de la quantité.

    esclave=1, registre=0x0404, quantité=1
    → 01 03 04 04 00 01 C4 FB

## Exercice 03 — Payload Solarman

Structure :

    1 octet   type de trame 0x02
    2 octets  type de capteur 0x0000
    12 octets temps à zéro
    8 octets  requête Modbus

Le payload de référence mesure 23 octets. Modbus commence à l’index 15.

## Exercice 04 — En-tête Solarman

Structure :

    A5             début
    17 00          longueur du payload little-endian
    10 45          requête Solarman 0x4510
    01 00          séquence d’exemple
    04 03 02 01    faux logger 0x01020304 little-endian

L’en-tête mesure 11 octets.

## Exercice 05 — Trailer et constructeur public

Le checksum V5 est la somme circulaire des octets, sauf Start, Checksum et End. Le
trailer contient le checksum puis 0x15. La trame de référence mesure 36 octets et son
checksum vaut 0x45.

Le constructeur public ne demande jamais de code de fonction : il produit toujours
une lecture Modbus 0x03.

---

# Partie II — Avant le premier échange réel

## Exercice 06 — Déduire la taille d’une trame reçue

Créer dans protocol.rs :

    fn expected_solarman_frame_len(received: &[u8]) -> Option<usize>

Contrat :

- retourner None tant que les trois premiers octets ne sont pas disponibles ;
- lire les octets 1 et 2 comme un u16 little-endian ;
- retourner payload + 11 octets d’en-tête + 2 octets de trailer ;
- ne jamais paniquer avec une tranche courte.

Tests :

| Entrée | Résultat |
|---|---:|
| [] | None |
| [A5] | None |
| [A5, 15] | None |
| [A5, 15, 00] | Some(34) |
| [A5, 17, 00] | Some(36) |

Notions : slice.len(), u16::from_le_bytes, usize::from et Option.

## Exercice 07 — Valider une enveloppe Solarman reçue

Créer un validateur retournant Result<()> et vérifier :

- longueur minimale ;
- premier octet 0xA5 ;
- taille réelle égale à la taille annoncée ;
- dernier octet 0x15 ;
- checksum V5 correct ;
- code de réponse [0x10, 0x15] aux index 3 et 4 ;
- numéro de série correspondant au logger attendu ;
- premier octet de séquence correspondant à la requête.

Le second octet de séquence ne doit pas être comparé strictement : le stick peut le
faire évoluer indépendamment.

Créer un test distinct pour Start incorrect, longueur mensongère, checksum faux,
marqueur final faux, mauvais logger, mauvaise séquence et mauvais code de réponse.
Chaque corruption doit retourner une erreur explicite, jamais un panic.

## Exercice 08 — Créer le module client TCP

Arborescence :

    src/solarman/
    ├── mod.rs
    ├── protocol.rs
    └── client.rs

Déclarer client dans mod.rs.

Responsabilité du client :

- ouvrir une connexion vers le port 8899 ;
- installer les timeouts ;
- envoyer toute la trame avec Write::write_all ;
- recevoir la réponse brute complète ;
- fermer la connexion lorsqu’elle sort de portée ;
- retourner les octets ou une erreur contextualisée.

API à étudier :

- std::net::SocketAddr ;
- TcpStream::connect_timeout ;
- set_read_timeout et set_write_timeout ;
- Write::write_all et Read::read ;
- Duration ;
- anyhow::Result et Context.

Contraintes :

- timeouts courts, par exemple 3 secondes ;
- aucune boucle infinie ;
- réponse limitée, par exemple à 1024 octets ;
- read == 0 avant une trame complète est une erreur ;
- ne pas utiliser read_to_end, car le stick peut garder la socket ouverte.

## Exercice 09 — Accumuler un flux TCP fragmenté

Une écriture distante peut arriver en plusieurs lectures. Accumuler les morceaux dans
un Vec<u8>. La réception est terminée seulement lorsque la longueur annoncée est connue
et que ce nombre d’octets est atteint.

Un dépassement de la longueur annoncée doit être traité explicitement, jamais tronqué
silencieusement.

Tests sans réseau :

- réponse reçue en une fois ;
- même réponse en trois morceaux ;
- en-tête reçu octet par octet ;
- fermeture après réponse partielle ;
- longueur annoncée supérieure à la limite.

Tous les découpages valides doivent reconstruire le même Vec<u8>.

## Exercice 10 — Parser la réponse Modbus

Une réponse possède 14 octets de métadonnées dans son payload. Modbus commence donc à
l’index 25 :

    11 octets d’en-tête + 14 octets de métadonnées

Ne pas réutiliser l’index 26 de la requête : réponse et requête diffèrent.

Format normal :

    adresse esclave
    fonction 0x03
    nombre d’octets
    données big-endian
    CRC16 Modbus little-endian

Valider l’esclave 0x01, la fonction 0x03, l’exception 0x83, un byte count pair et
cohérent, le CRC et la quantité demandée. Retourner un Vec<u16>, sans unités.

Capture réelle anonymisée :

    Modbus : 01 03 02 00 02 39 85
    résultat attendu : [2]

Ajouter les cas CRC faux, exception Modbus et byte count incohérent.

## Exercice 11 — Conformité complète hors réseau

Tester le trajet entier :

    registre demandé
    → trame de lecture
    → réponse V5 capturée
    → validation V5
    → extraction Modbus
    → valeur [2]

Critères : tous les tests passent, aucune écriture n’existe, toute corruption est
refusée et aucun identifiant réel n’apparaît dans les tests.

## Exercice 12 — Configuration privée

Récupérer l’IP du logger, le port 8899 et le numéro de série depuis des variables
d’environnement de compilation ou un fichier local ignoré. Ne jamais les ajouter à Git
et ne pas journaliser le numéro complet.

## Exercice 13 — Première lecture réelle sûre

Prérequis :

- ESP32 et stick sur le même réseau ;
- adresse réservée par DHCP si possible ;
- port 8899 accessible ;
- tests précédents réussis ;
- onduleur éveillé ;
- aucun autre client local simultané.

Première requête :

    fonction : 0x03
    registre : 0x0404
    quantité : 1

Résultat acceptable : état connu, normalement 2 lorsque raccordé au réseau, aucune
modification de configuration et erreur récupérable si le stick ne répond pas.

Pour le premier essai, journaliser la réponse en hexadécimal sans afficher le numéro
complet du logger.

---

# Partie III — Après la première communication

## Exercice 14 — Modèle métier solaire

Créer une structure indépendante du protocole : état, puissance PV, fréquence et
puissance réseau, tension et puissance batterie, SOC, SOH et date de mise à jour.

## Exercice 15 — Signes et facteurs d’échelle

- fréquence réseau : × 0,01 Hz ;
- tensions PV et batterie : × 0,1 V ;
- courants : u16 vers i16, puis × 0,01 A ;
- puissances : vérifier facteur et signe registre par registre ;
- SOC et SOH : pourcentages entiers.

Comparer chaque valeur à l’écran de l’onduleur ou à Solarman avant de la considérer
comme fiable.

## Exercice 16 — Lectures groupées

Lire les plages déjà validées plutôt qu’un registre par connexion. Limiter la fréquence
et ne jamais scanner aveuglément des milliers de registres depuis l’ESP32.

## Exercice 17 — Robustesse

Reprendre la stratégie Juggluco :

- conserver la dernière valeur solaire valide ;
- journaliser sans quitter main ;
- indiquer les données périmées ;
- ralentir après plusieurs échecs ;
- accepter l’indisponibilité nocturne ;
- ne jamais bloquer la rotation des écrans.

## Exercice 18 — Écran solaire

Afficher puissance PV, SOC, direction charge/décharge et éventuellement production du
jour. En cas d’erreur, montrer hors ligne ou ancien sans effacer la dernière mesure.

---

# Définition de « terminé »

- Toutes les requêtes utilisent exclusivement Modbus 0x03.
- V5 et Modbus sont validés avant utilisation.
- Les réponses TCP fragmentées sont reconstruites.
- Les timeouts ne terminent jamais le programme.
- Les anciennes données restent visibles lors d’une panne.
- Aucun secret ou identifiant privé n’est suivi par Git.
- Les valeurs ont été comparées à une source réelle.
- La rotation et le tactile restent réactifs lorsque le stick est absent.

## Références

- [Protocole Solarman V5](https://github.com/jmccrohan/pysolarmanv5/blob/main/docs/solarmanv5_protocol.rst)
- [pysolarmanv5](https://github.com/jmccrohan/pysolarmanv5)
- [Profils SOFAR](https://github.com/davidrapan/ha-solarman/tree/main/custom_components/solarman/inverter_definitions)
