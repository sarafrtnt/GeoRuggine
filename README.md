# GeoRuggine 🌍 🚗 🇮🇹 / 🇬🇧

<div align="center">

**G28 · API Programming · Client–Server Fleet Tracking Application**

[🇮🇹 Leggi in italiano](#italiano) · [🇬🇧 Read in English](#english)

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-FFC131?style=for-the-badge&logo=tauri&logoColor=black)
![React](https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![gRPC](https://img.shields.io/badge/gRPC-244C5A?style=for-the-badge)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-316192?style=for-the-badge&logo=postgresql&logoColor=white)
![Docker](https://img.shields.io/badge/Docker-2496ED?style=for-the-badge&logo=docker&logoColor=white)

**Windows · Android · macOS · iOS** (avvio verificato) · **Linux** (build CI verificata)

</div>

> **NOTE:** GeoRuggine utilizza **coordinate simulate** generate da `RandomWalker`. Non è un servizio di localizzazione GPS fisica. Le procedure qui riportate sono destinate a sviluppo, test e dimostrazione, non a un deployment pubblico pronto per la produzione.

---

<a id="italiano"></a>

# 🇮🇹 ITALIANO

## ✨ Panoramica

**GeoRuggine** è un'applicazione client/server multipiattaforma per il monitoraggio di conducenti e viaggi simulati. Il sistema permette di avviare e terminare viaggi, inviare periodicamente posizioni, visualizzare statistiche aggiornate in tempo reale, consultare uno storico persistente e scambiare messaggi tra utenti **DRIVER** e **ADMIN**.

Il backend è scritto in **Rust**, usa il runtime asincrono **Tokio** ed espone servizi **gRPC** tramite **Tonic**. Il client è realizzato con **Tauri 2**, **React** e **Vite**. I dati persistenti sono conservati in **PostgreSQL** sul server, mentre una cache locale **Sled** supporta la consultazione offline dei dati già sincronizzati.

### Funzionalità principali

| 🚗 DRIVER | 🖥️ ADMIN |
|---|---|
| Registrazione e accesso | Accesso con account amministrativo predisposto |
| Avvio, monitoraggio e conclusione del viaggio | Consultazione dell'elenco conducenti |
| Simulazione del percorso e invio posizioni ogni ~30 s | Statistiche dei conducenti, aggiornate tramite gRPC |
| Statistiche personali giorno/settimana/mese | Messaggi diretti e broadcast |
| Storico viaggi, dettagli e traiettorie | Lettura dei messaggi ricevuti dai conducenti |
| Invio messaggi all'amministrazione | Aggiornamento periodico dell'elenco conducenti |
| Cache locale per consultazione offline | — |

Lo stato del conducente è calcolato dal server: `MOVING`, `STOPPED` e `DISCONNECTED`. Una sosta è riconosciuta dopo **180 s** senza variazione delle coordinate; le statistiche attribuiscono retroattivamente il tempo iniziale alla pausa. La distanza di un segmento che attraversa un confine temporale viene ripartita tra gli intervalli sulla base del tempo trascorso.

## 📚 Documentazione

I collegamenti seguenti sono relativi alla **radice Git del repository `G28/`**, dove si trova questo README:

- 📖 [User Manual — Manuale utente](georuggine/documentation/UserManual.md): utilizzo dell'interfaccia, percorsi DRIVER e ADMIN, offline e problemi comuni.
- 🏗️ [Developer Manual — Manuale del progettista](georuggine/documentation/DeveloperManual.md): architettura, componenti, scelte implementative e prestazioni.
- 🔌 [gRPC Protocol Guide — Guida al protocollo](georuggine/proto/README.md): messaggi Protobuf, RPC, stream, JWT e generazione del codice.
- 🧪 [Testing Report — Test e verifiche](georuggine/documentation/Testing.md): suite automatica, prove manuali, copertura multipiattaforma e limiti.

## 🏗️ Architettura del sistema
>METTERE IMMAGINE !!!!!!>

```text
    ┌─────────────────────────────────────────┐
    │  GeoRuggine client                      │
    │  React UI + Tauri 2 + Rust              │
    │  RandomWalker · cache locale Sled      │
    └───────────────────┬─────────────────────┘
                        │ gRPC / HTTP/2 / Protobuf
                        │ richieste unary + stream server→client
    ┌───────────────────▼─────────────────────┐
    │  GeoRuggine server (Rust, Tokio, Tonic) │
    │  Controllers → Services → Repositories  │
    │  Tracking · Stats · Auth · Messaging    │
    └───────────────────┬─────────────────────┘
                        │ SQL / sqlx
               ┌────────▼─────────┐
               │   PostgreSQL     │
               │  dati persistenti│
               └──────────────────┘

    Il crate `proto` è condiviso tra client e server.
```

| Componente | Tecnologia | Responsabilità |
|---|---|---|
| Backend | Rust, Tokio, Tonic | RPC, autorizzazioni, tracking e statistiche |
| Contratto | gRPC, Protocol Buffers | Messaggi tipizzati, unary RPC, server streaming |
| Database server | PostgreSQL, SQLx | Utenti, viaggi, posizioni, transizioni e messaggi |
| Database client | Sled | Sessioni e cache offline dei dati sincronizzati |
| Interfaccia | React, Vite, Tauri 2 | Dashboard DRIVER/ADMIN, comandi ed eventi |
| Ambiente locale | Docker Compose | Avvio del database PostgreSQL |

### Perché queste tecnologie?

**🔌 gRPC e Protocol Buffers.** Un contratto `.proto` condiviso riduce la duplicazione dei modelli e consente una serializzazione binaria compatta. Le notifiche `SubscribeStats` e `SubscribeMessages` usano **server streaming**: il server può inviare eventi ai client senza ricorrere al polling continuo per quelle notifiche. Non viene utilizzato uno stream gRPC bidirezionale per queste RPC. REST/JSON sarebbe una valida alternativa per richieste tradizionali, ma avrebbe richiesto una soluzione aggiuntiva per le notifiche push.

**🗄️ PostgreSQL.** Un database relazionale consente di conservare in modo persistente utenti, viaggi, coordinate, stati e messaggi, gestendo relazioni e interrogazioni sullo storico. I dati runtime della macchina a stati rimangono invece distinti dai record persistenti. Un archivio esclusivamente in memoria non avrebbe soddisfatto il requisito di conservare lo storico.

**💾 Sled.** Il database embedded key/value conserva localmente sessioni e una copia limitata dei dati già sincronizzati. Permette di consultare informazioni offline senza far diventare il client una seconda fonte di verità. **La modalità offline non permette di inviare nuove RPC al server** né garantisce dati mai scaricati.

**⚡ Rust e Tokio.** Rust fornisce un backend compilato e gestione esplicita delle risorse; Tokio consente di gestire in modo asincrono richieste gRPC, notifiche e attività periodiche, compreso il monitoraggio CPU.

**🔐 Sicurezza.** Le password sono memorizzate mediante hashing **Argon2**; dopo il login il server rilascia un **JWT** trasmesso nelle metadata delle RPC protette. Le autorizzazioni ADMIN/DRIVER sono controllate sul server e hanno test negativi dedicati. **Non si dichiara TLS 1.3 attivo** nella configurazione di sviluppo: l'autenticazione JWT non equivale alla cifratura del canale; per una distribuzione pubblica occorrerebbe configurare e verificare esplicitamente TLS e le misure di rete.

**Alternative considerate a livello architetturale:** un'interfaccia REST/JSON con WebSocket per il push, oppure una persistenza locale relazionale come SQLite, sarebbero possibilità progettuali. Non sono qui presentate come alternative sottoposte a benchmark quantitativi o formalmente scartate dal gruppo.

## 📁 Struttura del repository

```text
G28/                           # Root Git e questo README.md
├── README.md
├── .github/
│   └── workflows/
│       ├── linux-check.yml
│       └── macos-check.yml
└── georuggine/
    ├── Cargo.toml              # Workspace Rust
    ├── Cargo.lock
    ├── .env.example            # Configurazione d'esempio
    ├── docker-compose.yml
    ├── migrations/
    ├── proto/
    │   ├── README.md
    │   ├── proto/georuggine.proto
    │   └── build.rs
    ├── server/                  # Controllers, services, repositories, domain
    ├── client/                  # React, Vite, Tauri e cache Sled
    ├── scripts/
    │   └── setup-android.ps1
    └── documentation/
        ├── UserManual.md
        ├── DeveloperManual.md
        └── Testing.md
```


## 🛠️ Requisiti

- **Rust** e Cargo.
- **Node.js** e npm.
- **Docker Desktop / Docker Engine** con Docker Compose, per il database di sviluppo.
- **Windows:** toolchain Microsoft e WebView2 richiesti da Tauri.
- **Android:** Android Studio, SDK/NDK, JDK compatibile e target Rust Android.
- **macOS/iOS:** Mac con toolchain Apple e Xcode; le procedure specifiche dipendono dalla configurazione usata su Mac.
- **Linux:** dipendenze native Tauri/WebKitGTK e toolchain compatibile; la build è stata verificata via CI, non con una prova GUI locale documentata.

I comandi seguenti sono eseguiti dalla cartella **`G28/georuggine/`**, salvo indicazioni diverse.

## 🚀 Installazione e avvio in sviluppo

### 1. Configurazione dell'ambiente

```powershell
# Windows PowerShell, da G28/georuggine
Copy-Item .env.example .env
```

Su macOS/Linux: `cp .env.example .env`. Configurare il file `.env`, usando una chiave `JWT_SECRET` privata e casuale:

```dotenv
DATABASE_URL=postgres://georuggine_user:georuggine_password@localhost:5432/georuggine_db
JWT_SECRET=replace_with_a_long_random_secret
SERVER_ADDRESS=0.0.0.0:50051
```

I valori PostgreSQL sono **solo di sviluppo**. `0.0.0.0` permette l'ascolto su tutte le interfacce: utilizzare la configurazione soltanto su reti fidate, verificando le regole firewall. Non pubblicare `.env` o segreti.

### 2. Avvio del database

```bash
docker compose up -d
```

Il file Compose usa `postgres:15-alpine` e monta `migrations/v1_initial_schema.sql` per **l'inizializzazione di un nuovo volume**. Il riavvio di un database già inizializzato non ripete automaticamente lo script SQL.

### 3. Avvio del server gRPC

```bash
cargo run -p server --bin server
```

Con la configurazione d'esempio ascolta sulla porta TCP **50051**. Per arrestarlo, `Ctrl+C` nel terminale che lo esegue.

### 4. Creazione dell'account ADMIN

Con PostgreSQL attivo, dalla cartella `georuggine/`:

```bash
cargo run -p server --bin provision_admin
```

Il comando richiede interattivamente nome utente, password e conferma. Gli account DRIVER vengono creati tramite la registrazione nell'app. Non è prevista la registrazione pubblica di un ADMIN.

### 5. Avvio del client desktop (sviluppo)

```bash
cd client
npm ci
npm run tauri dev
```

Per generare la release desktop del sistema operativo corrente:

```bash
npm run tauri build
```

Il client deve poter raggiungere l'indirizzo gRPC del server. Per altri dispositivi o simulatori verificare host, indirizzo, porta e firewall.

## 📱 Android — ambiente, build release e installazione

Su **Windows PowerShell**, dalla cartella `G28/georuggine/`, il progetto include uno script di preparazione dell'ambiente:

```powershell
. .\scripts\setup-android.ps1
cd client
npm run tauri android build -- --apk --target x86_64
```

Il prefisso `. .\` applica le modifiche all'ambiente **nel terminale corrente**. `JAVA_HOME`, `PATH`, Android SDK e NDK configurati in questo modo non diventano impostazioni permanenti del sistema; l'APK già compilato, invece, rimane sul disco.

### Firma dell'APK di test e installazione

La build release utilizzata sull'emulatore può generare un file APK non firmato. **Dalla cartella `client/`**, per la procedura di test già utilizzata:

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$buildTools = Get-ChildItem "$sdk\build-tools" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
$apksigner = Join-Path $buildTools.FullName "apksigner.bat"
$unsigned = ".\src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk"
$signed = ".\src-tauri\gen\android\app\build\outputs\apk\universal\release\georuggine-demo-signed.apk"
& $apksigner sign --ks "$env:USERPROFILE\.android\debug.keystore" --ks-key-alias androiddebugkey --out $signed $unsigned
& $apksigner verify --verbose $signed
& "$sdk\platform-tools\adb.exe" install --no-incremental -r $signed
```

La **firma debug** serve esclusivamente per test e demo, non per pubblicare l'app negli store. La firma richiede la disponibilità del keystore Android di debug.

### Avvio dell'emulatore

Durante le prove è stato utilizzato l'AVD `Medium_Phone_API_37.0`. Quando l'emulatore aveva problemi grafici, è stato avviato con:

```powershell
& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd Medium_Phone_API_37.0 -gpu software -no-snapshot-load
```

Il nome dell'AVD è **specifico del PC** (visualizzarli con `emulator -list-avds`). I flag `-gpu software` e `-no-snapshot-load` configurano soltanto quell'avvio dell'emulatore; non trasformano una build debug in release.

L'emulatore Android Studio può raggiungere il server avviato sull'host tramite **`10.0.2.2`**, mentre il desktop normalmente usa `localhost`. Su un dispositivo Android fisico occorre un indirizzo LAN valido e una configurazione di rete compatibile.

## 🎬 Demo con release già compilate

**Non è necessario ricompilare l'app il giorno della presentazione**, purché le release siano state aggiornate e provate in precedenza.

1. Avviare Docker e PostgreSQL con `docker compose up -d`.
2. Avviare il server **release aggiornato** da `G28/georuggine/`:

   ```powershell
   .\target\release\server.exe
   ```

   Se il binario server è precedente alle ultime modifiche, ricompilarlo **una sola volta prima della demo** con `cargo build -p server --bin server --release`.

3. Avviare il client Windows release da `G28/georuggine/`:

   ```powershell
   .\target\release\georuggine-client.exe
   ```

   In alternativa utilizzare l'installer desktop già creato (MSI/NSIS).
4. Avviare l'emulatore Android e aprire GeoRuggine **dall'icona**, se l'APK firmato è già installato. Non ripetere `npm run tauri android build`, firma e `adb install` se la versione installata è già aggiornata.
5. Effettuare l'accesso ADMIN su Windows e DRIVER su Android; mostrare viaggio, aggiornamento statistiche, messaggistica e storico.

> Gli eseguibili e l'APK prodotti sul PC sono **artefatti locali**. Non coincidono automaticamente con una pubblicazione su **GitHub Releases**.

## 🌍 Supporto multipiattaforma e CI

| Piattaforma | Build | Avvio | Osservazioni |
|---|---|---|---|
| **Windows** | ✅ Release locale | ✅ Testato | Server + client ADMIN |
| **Android** | ✅ APK x86_64 | ✅ Emulatore | Client DRIVER; non equivale a test su telefono fisico |
| **macOS** | ✅ GitHub Actions | ✅ Mac | Avvio verificato da un membro del gruppo |
| **iOS** | ✅ Build usata per l'avvio | ✅ | Avvio verificato dal gruppo; simulatore/dispositivo non specificato |
| **Linux** | ✅ GitHub Actions | Non documentato | Verifica di compilazione, non test GUI end-to-end |

Nella root Git `G28/.github/workflows/` si trovano:

- [`linux-check.yml`](.github/workflows/linux-check.yml)
- [`macos-check.yml`](.github/workflows/macos-check.yml)

I workflow verificano la compilazione secondo gli step dichiarati nei rispettivi YAML. Per controllare un risultato: aprire **GitHub → Actions**, scegliere workflow, run e commit. Gli eventuali artefatti scaricabili sono disponibili nella run soltanto se il workflow prevede il relativo upload. **GitHub Releases** è invece una pubblicazione separata.

## 🧪 Test e verifiche

```bash
# Da G28/georuggine/
cargo test --workspace
cargo check --workspace
```

Ultima verifica riportata: **54 test superati, 0 falliti** (4 test client `RandomWalker`, 39 unitari server, 8 autorizzazioni gRPC e 3 broadcast Tokio).

Le prove manuali hanno incluso: accesso e registrazione, tracking, transizioni di stato, statistiche aggiornate su Windows a seguito di posizioni Android, messaggi diretti e broadcast verso un DRIVER, cache offline, riconnessione e refresh elenco conducenti. **Limitazioni note:** il broadcast end-to-end con due DRIVER distinti non è stato documentato; il nuovo conteggio delle pause è coperto da test automatici ma non da una nuova misurazione quantitativa nell'interfaccia.

Dettagli nel [Testing Report](georuggine/documentation/Testing.md).

## 📊 Monitoraggio CPU e dimensioni

Il server registra il tempo CPU ogni **120 secondi** nel file `cpu_usage.log` e nella console. Le misurazioni del progetto includono tempo CPU nel periodo e cumulativo.

Dimensioni indicative delle release precedentemente misurate (**non rivalutate dopo gli ultimi commit**):

| Artefatto Windows/Android | Dimensione |
|---|---:|
| `server.exe` release | ~7,28 MiB |
| `georuggine-client.exe` release | ~12,97 MiB |
| APK Android x86_64 firmato per i test | ~14,46 MiB |

## 🧰 Risoluzione dei problemi

| Problema | Verifica consigliata |
|---|---|
| `Accesso negato` su `target/debug/server.exe` | Interrompere il server ancora in esecuzione prima di ricompilare su Windows |
| Connessione PostgreSQL fallita | Verificare Docker, `docker compose ps`, porta `5432` e `DATABASE_URL` |
| Android non raggiunge il server | Verificare `10.0.2.2`, porta `50051`, firewall e ascolto server |
| Statistiche non si aggiornano | Verificare tracking, stream, connessione e intervallo selezionato |
| Storico offline assente | La cache contiene solo i dati sincronizzati in precedenza |
| Emulatore instabile | Provare `-gpu software -no-snapshot-load` per il problema grafico osservato |
| Mancata esecuzione Linux | La CI verifica la build, non attesta l'avvio grafico su una macchina Linux |

## 🔒 Avvertenze per la distribuzione

La configurazione dimostrativa utilizza credenziali e indirizzi di sviluppo. Non pubblicare `.env`, `JWT_SECRET` o password. Le autorizzazioni lato server sono state verificate per alcune RPC, ma ciò non sostituisce un audit di sicurezza completo. Una distribuzione su reti non fidate richiede configurazione verificata della cifratura del trasporto, gestione dei segreti e politiche di accesso appropriate.

---

<a id="english"></a>

# 🇬🇧 ENGLISH

## ✨ Overview

**GeoRuggine** is a cross-platform client/server application for monitoring drivers and simulated trips. It supports trip management, periodic simulated position updates, real-time statistics, persistent trip history, and communication between **DRIVER** and **ADMIN** users.

The backend is implemented in **Rust** with **Tokio** and **Tonic gRPC**. The client combines **Tauri 2**, **React**, and **Vite**. Server-side data is persisted in **PostgreSQL**, whereas **Sled** provides a local cache for previously synchronized data.

> GeoRuggine uses **simulated coordinates** generated by `RandomWalker`; it is not a real GPS tracking service.

### Key features

| 🚗 DRIVER | 🖥️ ADMIN |
|---|---|
| Sign up and sign in | Sign in using a provisioned administrator account |
| Start, monitor, and end trips | Browse drivers |
| Simulate a route and send positions about every 30 seconds | View driver statistics updated through gRPC |
| View daily, weekly, and monthly statistics | Send direct and broadcast messages |
| Browse trip history, details, and trajectories | Read messages sent by drivers |
| Send messages to the administration | Automatically refresh the driver list |
| Read synchronized cached data while offline | — |

The server manages the `MOVING`, `STOPPED`, and `DISCONNECTED` states. A stop is detected after **180 seconds** without position changes, with its initial duration attributed retroactively to pause time in the statistics. Distance crossing a reporting boundary is split across the affected periods using a uniform-speed estimate between consecutive samples.

## 📚 Documentation

The following links are relative to the **Git repository root `G28/`**, which contains this README:

- 📖 [User Manual](georuggine/documentation/UserManual.md): UI instructions for DRIVER and ADMIN, offline features, and troubleshooting.
- 🏗️ [Developer Manual](georuggine/documentation/DeveloperManual.md): system architecture, module responsibilities, design decisions, and performance.
- 🔌 [gRPC Protocol Guide](georuggine/proto/README.md): Protobuf messages, RPCs, server streams, JWT, and generated code.
- 🧪 [Testing Report](georuggine/documentation/Testing.md): automated tests, manual scenarios, cross-platform checks, and limitations.

Ensure the documentation filenames match the links exactly, including capitalization.

## 🏗️ System architecture

```text
    ┌─────────────────────────────────────────┐
    │ GeoRuggine client                       │
    │ React UI + Tauri 2 + Rust               │
    │ RandomWalker · local Sled cache         │
    └───────────────────┬─────────────────────┘
                        │ gRPC / HTTP/2 / Protobuf
                        │ unary requests + server→client streams
    ┌───────────────────▼─────────────────────┐
    │ GeoRuggine server (Rust, Tokio, Tonic)  │
    │ Controllers → Services → Repositories   │
    │ Tracking · Statistics · Auth · Messages │
    └───────────────────┬─────────────────────┘
                        │ SQL / SQLx
               ┌────────▼─────────┐
               │   PostgreSQL     │
               │ Persistent data  │
               └──────────────────┘

    The `proto` crate is shared by client and server.
```

| Component | Technology | Responsibility |
|---|---|---|
| Server | Rust, Tokio, Tonic | RPCs, access control, tracking, statistics |
| Protocol | gRPC, Protocol Buffers | Typed messages, unary RPCs, server streaming |
| Server database | PostgreSQL, SQLx | Users, trips, positions, state transitions, messages |
| Client database | Sled | Sessions and offline cache of synchronized data |
| UI | React, Vite, Tauri 2 | DRIVER/ADMIN dashboards, commands, and events |
| Local environment | Docker Compose | PostgreSQL development database |

### Design rationale

**🔌 gRPC and Protobuf.** A shared `.proto` contract keeps request and response formats consistent and uses compact binary serialization. `SubscribeStats` and `SubscribeMessages` are **server-streaming RPCs**, enabling server-to-client push notifications. They are *not* bidirectional gRPC streams. REST/JSON would be a reasonable alternative for ordinary requests, but real-time push would need an additional mechanism.

**🗄️ PostgreSQL.** A relational database persists the users, trips, positions, state transitions, and messages and supports queries over historical data. The runtime driver state is kept separate from the persistent data. An in-memory-only store would not preserve the required history.

**💾 Sled.** An embedded key/value database keeps locally cached sessions and a limited history of previously synchronized records. This supports offline reading while PostgreSQL remains authoritative. **Offline mode does not allow new server RPC operations** or guarantee access to data never synchronized.

**⚡ Rust and Tokio.** Rust provides a compiled backend and explicit resource management. Tokio handles asynchronous gRPC operations, subscriptions, and periodic tasks such as CPU monitoring.

**🔐 Security.** Passwords are hashed using **Argon2**. The server issues a **JWT** at login, then verifies it in protected RPC metadata. Server-side role checks are covered by negative tests. **TLS 1.3 is not claimed as enabled** in the tested development setup: JWT authentication alone does not encrypt traffic. A production deployment would require an explicitly configured and verified secure transport.

**Potential alternatives:** REST/JSON plus WebSocket for push notifications, and SQLite for local persistence, are technically possible design choices. This README does not present them as benchmarked or formally rejected alternatives.

## 📁 Repository layout

```text
G28/                             # Git root and this README.md
├── README.md
├── .github/
│   └── workflows/
│       ├── linux-check.yml
│       └── macos-check.yml
└── georuggine/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── .env.example
    ├── docker-compose.yml
    ├── migrations/
    ├── proto/
    │   ├── README.md
    │   ├── proto/georuggine.proto
    │   └── build.rs
    ├── server/
    ├── client/
    ├── scripts/setup-android.ps1
    └── documentation/
        ├── UserManual.md
        ├── DeveloperManual.md
        └── Testing.md
```

If the developer guide is still named `manuale_progettista.md`, rename it to `DeveloperManual.md` or adjust the links accordingly.

## 🛠️ Requirements

- Rust and Cargo.
- Node.js and npm.
- Docker with Docker Compose for local PostgreSQL.
- **Windows:** Microsoft build tools and WebView2 required by Tauri.
- **Android:** Android Studio, SDK/NDK, suitable JDK, and Android Rust target.
- **macOS/iOS:** Mac, Apple toolchain, and Xcode; detailed steps depend on the Mac configuration.
- **Linux:** native dependencies required by Tauri/WebKitGTK. CI build was verified, not a local GUI execution.

Unless otherwise stated, the commands below must be executed from **`G28/georuggine/`**.

## 🚀 Development setup and run

### 1. Configure the environment

Windows PowerShell:

```powershell
Copy-Item .env.example .env
```

On macOS/Linux: `cp .env.example .env`. Update `.env` with a private, randomly generated `JWT_SECRET`:

```dotenv
DATABASE_URL=postgres://georuggine_user:georuggine_password@localhost:5432/georuggine_db
JWT_SECRET=replace_with_a_long_random_secret
SERVER_ADDRESS=0.0.0.0:50051
```

These PostgreSQL credentials are for **development only**. `0.0.0.0` exposes the listener on all network interfaces: only use the configuration on a trusted network with suitable firewall rules. Never commit `.env` or secrets.

### 2. Start the database

```bash
docker compose up -d
```

The Compose configuration uses `postgres:15-alpine`, mounting `migrations/v1_initial_schema.sql` to initialize **new database volumes**. Restarting an existing database volume does not automatically reapply the SQL initialization script.

### 3. Start the gRPC server

```bash
cargo run -p server --bin server
```

The sample configuration listens on TCP port **50051**. Press `Ctrl+C` in the running terminal to stop the server.

### 4. Provision an ADMIN account

With PostgreSQL running:

```bash
cargo run -p server --bin provision_admin
```

The command interactively asks for username, password, and confirmation. DRIVER accounts are created through the client registration UI; public ADMIN signup is not provided.

### 5. Start the desktop client

```bash
cd client
npm ci
npm run tauri dev
```

To produce a desktop release for the current OS:

```bash
npm run tauri build
```

The client must be able to reach the configured gRPC server. On other devices or emulators, check host address, network access, port, and firewall.

## 📱 Android — build and test APK installation

On **Windows PowerShell**, from `G28/georuggine/`:

```powershell
. .\scripts\setup-android.ps1
cd client
npm run tauri android build -- --apk --target x86_64
```

The leading `. .\` dot-sources the script so environment variables are set **for the current shell session only**. Closing the shell discards those temporary settings; previously produced APK files remain on disk.

### Sign and install the test release APK

From **`client/`**:

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$buildTools = Get-ChildItem "$sdk\build-tools" -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
$apksigner = Join-Path $buildTools.FullName "apksigner.bat"
$unsigned = ".\src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk"
$signed = ".\src-tauri\gen\android\app\build\outputs\apk\universal\release\georuggine-demo-signed.apk"
& $apksigner sign --ks "$env:USERPROFILE\.android\debug.keystore" --ks-key-alias androiddebugkey --out $signed $unsigned
& $apksigner verify --verbose $signed
& "$sdk\platform-tools\adb.exe" install --no-incremental -r $signed
```

A **debug keystore** is suitable for test and demo installation, not for app-store distribution. The signing keystore must exist on the machine.

### Start the Android emulator

The tested AVD was called `Medium_Phone_API_37.0`. For emulator graphics instability the following startup settings were used:

```powershell
& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd Medium_Phone_API_37.0 -gpu software -no-snapshot-load
```

AVD names are computer-specific (`emulator -list-avds`). Emulator GPU/snapshot options affect the virtual device startup, **not whether GeoRuggine is a release APK**.

Android Studio emulators typically reach the host computer at **`10.0.2.2`**; a desktop client usually uses `localhost`. A physical Android device needs a reachable LAN address and matching network configuration.

## 🎬 Presenting prebuilt releases

**You do not need to compile on presentation day** if your prebuilt releases have already been updated and verified.

1. Start PostgreSQL: `docker compose up -d`.
2. From `G28/georuggine/`, run the up-to-date Windows release server:

   ```powershell
   .\target\release\server.exe
   ```

   If it predates the final server changes, rebuild it **once before the demo** using `cargo build -p server --bin server --release`.
3. Start the desktop release client:

   ```powershell
   .\target\release\georuggine-client.exe
   ```

   Alternatively use the already built Windows MSI/NSIS installer.
4. Start the Android emulator and open the already installed GeoRuggine app. Rebuilding, signing and reinstalling the APK is unnecessary if it is already up to date.
5. Sign in as ADMIN on Windows and as DRIVER on Android; demonstrate trip updates, statistics, messaging, and trip history.

Local binaries and APKs are **not automatically GitHub Releases**.

## 🌍 Cross-platform verification and CI

| Platform | Build | Execution | Notes |
|---|---|---|---|
| **Windows** | ✅ Local release | ✅ Tested | Server and ADMIN client |
| **Android** | ✅ x86_64 APK | ✅ Emulator | DRIVER client; no documented physical-device test |
| **macOS** | ✅ GitHub Actions | ✅ Mac | Started by a team member |
| **iOS** | ✅ Build used for launch | ✅ | Started by a team member; physical vs simulated device unspecified |
| **Linux** | ✅ GitHub Actions | Not documented | Compilation check, not GUI end-to-end |

The Git repository contains:

- [`linux-check.yml`](.github/workflows/linux-check.yml)
- [`macos-check.yml`](.github/workflows/macos-check.yml)

To verify CI results, open **GitHub → Actions** and inspect the relevant workflow, run, and commit. Downloadable artifacts exist only if the workflow uploads them. A published **GitHub Release** is a separate distribution step.

## 🧪 Tests and checks

```bash
# From G28/georuggine/
cargo test --workspace
cargo check --workspace
```

Last recorded result: **54 passed, 0 failed** (4 `RandomWalker` client tests, 39 server unit tests, 8 gRPC authorization checks, and 3 Tokio broadcast tests).

Manual scenarios included registration/login, tracking, state transitions, Windows statistics updated after Android position reports, direct/broadcast messages to one DRIVER, offline cache, reconnection, and automatic driver-list refresh. **Known limitations:** two distinct DRIVER devices have not been tested end-to-end for broadcast; the updated retroactive pause calculation is unit-tested, but no new quantitative measurement in the app UI has been recorded.

See the [Testing Report](georuggine/documentation/Testing.md) for details.

## 📊 CPU monitoring and binary sizes

The server logs CPU time every **120 seconds** to `cpu_usage.log` and the console, with interval and cumulative values.

Previously measured, indicative release sizes (**not remeasured after the most recent commits**):

| Artifact | Size |
|---|---:|
| Windows release `server.exe` | ~7.28 MiB |
| Windows release `georuggine-client.exe` | ~12.97 MiB |
| Android x86_64 test-signed APK | ~14.46 MiB |

## 🧰 Troubleshooting

| Symptom | Check |
|---|---|
| `Access denied` on `target/debug/server.exe` | Stop the still-running server before recompiling on Windows |
| PostgreSQL connection fails | Check Docker, `docker compose ps`, `5432`, and `DATABASE_URL` |
| Android cannot reach the server | Check `10.0.2.2`, port `50051`, firewall, and listener address |
| Statistics do not refresh | Check tracking, connection, server stream, and selected period |
| Offline history missing | Only previously synchronized records are available in the cache |
| Emulator graphics instability | For the observed issue, try `-gpu software -no-snapshot-load` |
| Linux app execution not verified | A successful CI build does not prove a local Linux GUI launch |

## 🔒 Deployment notes

The demo configuration contains development credentials and addresses. Never publish `.env`, `JWT_SECRET`, or database passwords. Negative server-side authorization tests do not constitute a full security audit. Deploying to untrusted networks requires verified transport encryption and secure operational settings.
