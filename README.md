[🇮🇹 Leggi in italiano](#italiano) | [🇬🇧 Read in English](#english)

<a name="italiano"></a>

# GeoRuggine 🌍 🚗 

<div align="center">

**G28 · API Programming · Client–Server Fleet Tracking Application**

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-FFC131?style=for-the-badge&logo=tauri&logoColor=black)
![React](https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![gRPC](https://img.shields.io/badge/gRPC-244C5A?style=for-the-badge)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-316192?style=for-the-badge&logo=postgresql&logoColor=white)
![Docker](https://img.shields.io/badge/Docker-2496ED?style=for-the-badge&logo=docker&logoColor=white)

**Windows · Android · macOS · iOS** · **Linux** (build CI verificata)

</div>

> **NOTE:** GeoRuggine utilizza **coordinate simulate** generate da `RandomWalker`. Non è un servizio di localizzazione GPS fisica. Le procedure qui riportate sono destinate a sviluppo, test e dimostrazione, non a un deployment pubblico pronto per la produzione.




## ✨ Panoramica

**GeoRuggine** è un'applicazione client/server multipiattaforma per il monitoraggio di conducenti e viaggi simulati. Il sistema permette di avviare e terminare viaggi, inviare periodicamente posizioni, visualizzare statistiche aggiornate in tempo reale, consultare uno storico persistente e scambiare messaggi diretti o broadcast tra utenti **DRIVER** e **ADMIN**.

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

Lo stato del conducente è calcolato dal server: `MOVING`, `STOPPED` e `DISCONNECTED`. 

Una sosta, quindi la transizione da MOVING a STOPPED, è riconosciuta dopo **180 s** senza variazione delle coordinate; le statistiche attribuiscono retroattivamente il tempo iniziale alla pausa. 
Inoltre, quando un viaggio attraversa la mezzanotte, il server ripartisce correttamente le durate di movimento e pausa tra i giorni coinvolti e suddivide la distanza percorsa in proporzione al tempo, assumendo una velocità costante tra due rilevazioni GPS consecutive.

## 📚 Documentazione



- 📖 [User Manual — Manuale utente](georuggine/documentation/UserManual.md): utilizzo dell'interfaccia, percorsi DRIVER e ADMIN, offline e problemi comuni.
- 🏗️ [Developer Manual — Manuale del progettista](georuggine/documentation/DeveloperManual.md): architettura, componenti, scelte implementative e prestazioni.
- 🔌 [gRPC Protocol Guide — Guida al protocollo](georuggine/proto/README.md): messaggi Protobuf, RPC, stream, JWT e generazione del codice.
- 🧪 [Testing Report — Test e verifiche](georuggine/documentation/Testing.md): suite automatica, prove manuali, copertura multipiattaforma e limiti.
- 📊 [Project Presentation - Presentazione del progetto](./georuggine/documentation/GeoRuggine_G28_Presentazione.pdf): panoramica di GeoRuggine, funzionalità principali, architettura e risultati del progetto.

## 🏗️ Architettura del sistema
![Architettura del sistema](./georuggine/documentation/images/Georuggine_Architettura.png)




| Componente | Tecnologia | Responsabilità |
|---|---|---|
| **Client GeoRuggine** | React, Vite, Tauri 2, Rust, tonic | Interfacce DRIVER/ADMIN, comandi Tauri, stato applicativo e task asincroni |
| **Comunicazione Client-Server** | gRPC, Protocol Buffers, tonic, JWT | RPC tipizzate, autenticazione tramite bearer metadata, chiamate unary e server streaming |
| **Server GeoRuggine** | Rust, Tokio, Tonic | Gestione delle RPC, autenticazione, autorizzazione, tracking, statistiche e messaggistica |
| **Stato runtime server** | Tokio, strutture condivise | Gestione dei viaggi attivi, watchdog di disconnessione e canali broadcast |
| **Database server** | PostgreSQL, SQLx | Persistenza di utenti, viaggi, posizioni, eventi di stato e messaggi |
| **Database client** | Sled | Persistenza della sessione e cache locale di viaggi, traiettorie, messaggi e conducenti |
| **Simulazione GPS** | RandomWalker | Generazione di coordinate GPS simulate durante il tracking |
| **Monitoraggio e strumenti** | Rust, Tokio, `provision_admin` | Monitoraggio CPU tramite `cpu_usage.log` e creazione degli account ADMIN |
| **Ambiente locale** | Docker Compose, migrazioni SQLx | Avvio del database PostgreSQL e gestione delle migrazioni |


### Perché queste tecnologie?

**🔌 gRPC e Protocol Buffers**

Un contratto `.proto` condiviso riduce la duplicazione dei modelli e consente una serializzazione binaria compatta. Le notifiche `SubscribeStats` e `SubscribeMessages` usano **server streaming**: il server può inviare eventi ai client senza ricorrere al polling continuo per quelle notifiche. Non viene utilizzato uno stream gRPC bidirezionale per queste RPC. REST/JSON sarebbe una valida alternativa per richieste tradizionali, ma avrebbe richiesto una soluzione aggiuntiva per le notifiche push.

**🗄️ PostgreSQL** 

Un database relazionale consente di conservare in modo persistente utenti, viaggi, coordinate, stati e messaggi, gestendo relazioni e interrogazioni sullo storico. I dati runtime della macchina a stati rimangono invece distinti dai record persistenti. Un archivio esclusivamente in memoria non avrebbe soddisfatto il requisito di conservare lo storico.

**💾 Sled** 

Il database embedded key/value conserva localmente sessioni e una copia limitata dei dati già sincronizzati. Permette di consultare informazioni offline senza far diventare il client una seconda fonte di verità. **La modalità offline non permette di inviare nuove RPC al server** né garantisce dati mai scaricati.

**⚡ Rust e Tokio** 

Rust fornisce un backend compilato e gestione esplicita delle risorse; Tokio consente di gestire in modo asincrono richieste gRPC, notifiche e attività periodiche, compreso il monitoraggio CPU.

**🔐 Sicurezza** 

Le password sono memorizzate mediante hashing **Argon2**; dopo il login il server rilascia un **JWT** trasmesso nelle metadata delle RPC protette. Le autorizzazioni ADMIN/DRIVER sono controllate sul server e hanno test negativi dedicati. **Non si dichiara TLS 1.3 attivo** nella configurazione di sviluppo: l'autenticazione JWT non equivale alla cifratura del canale; per una distribuzione pubblica occorrerebbe configurare e verificare esplicitamente TLS e le misure di rete.


**🐳 Docker Compose**

L'ambiente di sviluppo locale utilizza **Docker Compose** per avviare PostgreSQL in un container, garantendo una configurazione del database riproducibile e indipendente dalle installazioni presenti sui computer degli sviluppatori. Questo semplifica la configurazione iniziale e riduce le differenze tra gli ambienti di sviluppo. Il server Rust e il client Tauri vengono invece avviati direttamente sull'host.




### Alternative architetturali e valutazioni sulle prestazioni

Le scelte tecnologiche di GeoRuggine sono state effettuate considerando non soltanto i requisiti funzionali, ma anche l'efficienza operativa, le prestazioni attese e la complessità di sviluppo.

* **Comunicazione: TCP diretto, REST/WebSocket e gRPC**

In una prima fase era stato considerato l'utilizzo diretto di `tokio::net::TcpStream` e `tokio::net::TcpListener`, realizzando un protocollo applicativo personalizzato sopra TCP. Sebbene questa soluzione potesse ridurre l'overhead del protocollo e offrire maggiore controllo sulle connessioni, avrebbe richiesto di implementare manualmente serializzazione, delimitazione dei messaggi, gestione degli errori e streaming, aumentando la complessità e il rischio di inefficienze implementative.

Anche REST/JSON con WebSocket avrebbe soddisfatto i requisiti, ma avrebbe richiesto due meccanismi distinti per richieste e notifiche. 

**gRPC è stato preferito per il compromesso tra efficienza della comunicazione, supporto allo streaming e semplicità di gestione**, grazie a Protocol Buffers e HTTP/2.

* **Persistenza server: PostgreSQL e SQLite**

SQLite avrebbe offerto una soluzione più leggera, embedded e semplice da distribuire. Tuttavia, il suo modello di scrittura serializzata può diventare un limite in presenza di numerosi aggiornamenti concorrenti, come quelli generati dal tracking di più conducenti e dalla messaggistica.

**PostgreSQL è stato preferito per la gestione delle transazioni concorrenti e dei carichi multiutente**, risultando più adatto a un backend centralizzato, pur richiedendo maggiori risorse e un servizio database dedicato.


* **Ambiente di sviluppo: Docker Compose e installazione nativa**

Un'alternativa sarebbe stata installare e configurare PostgreSQL direttamente su ciascun computer. Sebbene l'esecuzione nativa possa evitare parte dell'overhead introdotto dalla virtualizzazione o dalla containerizzazione, avrebbe richiesto una configurazione manuale dell'ambiente, con possibili differenze tra sistemi operativi e versioni del database.

**Docker Compose è stato preferito per la riproducibilità dell'ambiente, l'isolamento delle dipendenze e la semplicità di avvio e gestione del database**, accettando il consumo aggiuntivo di risorse associato all'esecuzione dei container, particolarmente rilevante su macOS e Windows.



<u>**Considerazioni complessive**</u>

Le tecnologie adottate rappresentano un compromesso tra prestazioni attese, consumo di risorse, concorrenza e manutenibilità. Le valutazioni sono qualitative e basate sulle caratteristiche tecniche delle soluzioni.






## 📁 Struttura del repository

```text
G28/                           # Root Git e questo README.md
├── README.md
├── .github/
│   └── workflows/
│       ├── linux-check.yml
│       ├── macos-check.yml
│       └── windows-android-check.yml
└── georuggine/
    ├── Cargo.toml              # Workspace Rust
    ├── Cargo.lock
    ├── .env.example            # Configurazione d'esempio
    ├── docker-compose.yml
    ├── migrations/
    │   └── v1_initial_schema.sql
    ├── proto/
    │   ├── README.md
    │   ├── proto/georuggine.proto
    │   ├── src/lib.rs
    │   ├── Cargo.toml   
    │   └── build.rs
    ├── server/                  # Controllers, services, repositories, domain
    ├── client/                  # React, Vite, Tauri e cache Sled
    ├── scripts/
    │   └── setup-android.ps1
    └── documentation/
        ├── images/             # Immagini utili alla documentazione
        ├── UserManual.md
        ├── GeoRuggine_G28_Presentazione.pdf
        ├── DeveloperManual.md
        └── Testing.md
```


## 🛠️ Requisiti

- **Rust** e Cargo.
- **Node.js** e npm.
- **Docker Desktop / Docker Engine** con Docker Compose, per il database di sviluppo.
- **Windows:** toolchain Microsoft e WebView2 richiesti da Tauri.
- **Android:** Android Studio, SDK/NDK, JDK e target Rust Android. Test effettuati su emulatore _Medium_Phone_API_37.0 (Android API 37, x86_64)_. 
- **macOS:** Mac con Xcode e Command Line Tools. Compilazione desktop verificata localmente e tramite GitHub Actions (macOS 15).
- **iOS:** Mac con Xcode, simulatore iOS, CocoaPods, XcodeGen e target Rust iOS. Test effettuati su _iPhone 17 Simulator (iOS 27.2, Xcode 27.2)_.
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


## 🍎 iOS — ambiente, compilazione e avvio sul simulatore

Su **macOS**, dalla cartella `G28/georuggine/client/`, il progetto iOS è stato inizialmente configurato tramite:

```bash
npm run tauri ios init
```

Il comando ha generato il progetto Xcode in `src-tauri/gen/apple/`, successivamente incluso nel repository. **L'inizializzazione non deve essere ripetuta**, salvo necessità di rigenerare il progetto nativo.

Per compilare e avviare GeoRuggine sul simulatore:

```bash
npm run tauri ios dev "iPhone 17"
```

Durante i test sono stati utilizzati **Xcode 27.2**, il simulatore **iPhone 17 (iOS 27.2)** e il target Rust `aarch64-apple-ios-sim`.

La compilazione iOS richiede Xcode, CocoaPods, XcodeGen e il target Rust appropriato. La toolchain Apple deve essere configurata correttamente; il percorso utilizzato durante le prove era `/Applications/Xcode.app/Contents/Developer`.

### Avvio del simulatore

Per aprire il simulatore iOS su macOS:

```bash
open -a Simulator
```

I simulatori disponibili possono essere visualizzati con:

```bash
xcrun simctl list devices available
```

Il simulatore utilizzato durante le prove era **iPhone 17**, con identificativo `600DA583-8CAE-4FB8-8822-BBBA29134956`. Tale identificativo è specifico del Mac utilizzato e può essere diverso su altri sistemi.

Il simulatore iOS ha raggiunto il server gRPC avviato sul Mac tramite **`127.0.0.1:50051`**. Su un dispositivo fisico sarebbe invece necessaria una configurazione di rete appropriata.

### Compilazione e installazione dell'applicazione

Il comando `npm run tauri ios dev "iPhone 17"` esegue la compilazione del client, installa l'applicazione sul simulatore e ne avvia l'esecuzione in modalità sviluppo.

Durante la prima compilazione è stato risolto un problema di compatibilità aggiornando `num_threads` dalla versione `0.1.7` alla `0.1.8` nel file `Cargo.lock`. La modifica è già inclusa nel repository e non richiede interventi manuali.

**Non è stata generata una release iOS firmata**, né è stata verificata l'installazione su un dispositivo fisico. A differenza di Android, quindi, non è documentata una procedura equivalente alla firma e installazione dell'APK release.


## 🎬 Demo — Avvio e verifica di GeoRuggine

La demo permette di verificare le principali funzionalità di GeoRuggine attraverso uno o più client collegati allo stesso server. È possibile utilizzare un singolo client oppure due istanze contemporanee, ad esempio una desktop e una mobile, per dimostrare l'interazione tra i ruoli DRIVER e ADMIN.

### 1. Avvio del database

Dalla cartella `G28/georuggine/`, avviare Docker e PostgreSQL:

```bash
docker compose up -d
```

### 2. Avvio del server

Verificare che il file `.env` sia configurato correttamente, utilizzando `.env.example` come riferimento.

**Windows (PowerShell):**

```powershell
$env:DATABASE_URL = "postgres://georuggine_user:georuggine_password@localhost:5432/georuggine_db"
$env:JWT_SECRET = "<segreto-configurato>"
$env:SERVER_ADDRESS = "0.0.0.0:50051"
cargo run -p server --bin server
```

**macOS/Linux (terminale Bash/Zsh):**

```bash
set -a
source .env
set +a
cargo run -p server --bin server
```

Il server deve essere avviato e raggiungibile sulla porta `50051`.

Se è già disponibile un eseguibile release aggiornato, è possibile utilizzarlo al posto di `cargo run`:

- **Windows:** `.\target\release\server.exe`
- **macOS/Linux:** `./target/release/server`

Gli eseguibili release devono essere stati compilati sulla piattaforma corrispondente e aggiornati rispetto al codice corrente.

### 3. Avvio del client

Avviare almeno un'istanza di GeoRuggine utilizzando una delle modalità seguenti.

**Windows**

Dalla cartella `G28/georuggine/`, avviare il client release già compilato:

```powershell
.\target\release\georuggine-client.exe
```

In alternativa, utilizzare l'installer MSI/NSIS precedentemente generato.

**macOS/Linux**

Dalla cartella `G28/georuggine/`, avviare il client desktop già compilato:

```bash
./target/release/georuggine-client
```

**Android**

Avviare l'emulatore Android e aprire GeoRuggine dall'icona, se l'APK è già installato e aggiornato.

Per compilazione, firma e installazione dell'APK, consultare la sezione dedicata ad Android.

**iOS**

Su macOS, aprire il simulatore:

```bash
open -a Simulator
```

Dalla cartella `G28/georuggine/client/`, avviare il client iOS:

```bash
npm run tauri ios dev "iPhone 17"
```

Il comando compila e avvia l'applicazione sul simulatore. La procedura documentata utilizza una build di sviluppo, non una release iOS firmata.


### Note

- Non è necessario ricompilare un client già installato o un eseguibile release già disponibile, purché sia aggiornato.
- I client devono essere collegati allo stesso server e database per condividere viaggi, statistiche e messaggi.
- Le procedure di compilazione e installazione specifiche per ciascuna piattaforma sono descritte nelle rispettive sezioni del README.
- Su iOS sono stati verificati avvio e funzionalità sul simulatore; non è stata effettuata una distribuzione release su dispositivo fisico.


## 🌍 Supporto multipiattaforma e CI


GeoRuggine è stato compilato e verificato su diverse piattaforme, attraverso test locali e workflow automatici GitHub Actions. Le verifiche di compilazione tramite CI sono distinte dai test funzionali eseguiti sull'applicazione.

| Piattaforma | Verifica build | Test di esecuzione | Note |
|---|---|---|---|
| **Windows** | ✅ Release locale e CI | ✅ Test funzionali locali | Server e client desktop; demo ADMIN con Android |
| **Android** | ✅ APK x86_64 locale e APK ARM64 tramite CI | ✅ Emulatore Android API 37 | Client DRIVER; nessun test su dispositivo fisico |
| **macOS** | ✅ Release locale e CI | ✅ Test funzionali locali | Client avviato e verificato su Mac |
| **iOS** | ✅ Build di sviluppo locale | ✅ Simulatore iPhone 17 (iOS 27.2) | Test E2E DRIVER e ADMIN; nessuna release iOS firmata |
| **Linux** | ✅ Build release tramite CI | ⚪ Non verificato | Compilazione confermata, nessun test GUI end-to-end documentato |

### Workflow GitHub Actions

Nella root Git `G28/.github/workflows/` sono disponibili:

- [`linux-check.yml`](.github/workflows/linux-check.yml): controlli Rust e compilazioni release su Linux.
- [`macos-check.yml`](.github/workflows/macos-check.yml): controlli Rust e compilazioni release su macOS.
- [`windows-android-check.yml`](.github/workflows/windows-android-check.yml): compilazioni Windows e generazione dell'APK Android ARM64.

**Tutti i workflow hanno completato con successo le verifiche di compilazione**, utilizzando il `Cargo.lock` aggiornato con `num_threads 0.1.8`.

Per consultare i risultati: **GitHub → Actions → workflow → esecuzione → commit**.

I workflow verificano la compilazione secondo gli step definiti nei rispettivi file YAML; non eseguono automaticamente test funzionali end-to-end. Le build CI non implicano inoltre la pubblicazione di installer o release scaricabili: gli artefatti sono disponibili soltanto se il workflow ne prevede esplicitamente il caricamento.

Per iOS, invece, la compilazione e i test funzionali sono stati effettuati localmente sul simulatore, senza un workflow CI dedicato.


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

| Artefatto Windows/Android | Dimensione |
|---|---:|
| `server.exe` release | ~7,26 MiB |
| `georuggine-client.exe` release | ~12,92 MiB |
| APK Android x86_64 release non firmato | ~14,32 MiB |


## 🔒 Avvertenze per la distribuzione

La configurazione dimostrativa utilizza credenziali e indirizzi di sviluppo. Non pubblicare `.env`, `JWT_SECRET` o password. Le autorizzazioni lato server sono state verificate per alcune RPC, ma ciò non sostituisce un audit di sicurezza completo. Una distribuzione su reti non fidate richiede configurazione verificata della cifratura del trasporto, gestione dei segreti e politiche di accesso appropriate.



---

<a name="english"></a>

[🇮🇹 Leggi in italiano](#italiano) | [🇬🇧 Read in English](#english)

# GeoRuggine 🌍 🚗 

<div align="center">

**G28 · API Programming · Client–Server Fleet Tracking Application**



![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-FFC131?style=for-the-badge&logo=tauri&logoColor=black)
![React](https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![gRPC](https://img.shields.io/badge/gRPC-244C5A?style=for-the-badge)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-316192?style=for-the-badge&logo=postgresql&logoColor=white)
![Docker](https://img.shields.io/badge/Docker-2496ED?style=for-the-badge&logo=docker&logoColor=white)

**Windows · Android · macOS · iOS** · **Linux** (CI build verified)

</div>

> **NOTE:** GeoRuggine uses **simulated coordinates** generated by `RandomWalker`. It is not a physical GPS location service. The procedures described here are intended for development, testing and demonstration, not for a production-ready public deployment.

## ✨ Overview

**GeoRuggine** is a cross-platform client/server application for monitoring drivers and simulated trips. The system allows users to start and end trips, periodically send positions, view real-time statistics, access persistent trip history and exchange direct or broadcast messages between **DRIVER** and **ADMIN** users.

The backend is written in **Rust**, uses the **Tokio** asynchronous runtime and exposes **gRPC** services through **Tonic**. The client is built with **Tauri 2**, **React** and **Vite**. Persistent data is stored in **PostgreSQL** on the server, while a local **Sled** cache supports offline access to previously synchronized data.

### Key features

| 🚗 DRIVER | 🖥️ ADMIN |
|---|---|
| Registration and login | Login with a pre-provisioned administrative account |
| Start, monitor and end trips | View the driver list |
| Route simulation and position updates every ~30 s | Driver statistics updated via gRPC |
| Personal daily/weekly/monthly statistics | Direct and broadcast messages |
| Trip history, details and trajectories | Read messages received from drivers |
| Send messages to the administration | Periodic driver list refresh |
| Local cache for offline access | — |

The driver status is calculated by the server: `MOVING`, `STOPPED` and `DISCONNECTED`.

A stop, i.e. the transition from MOVING to STOPPED, is recognized after **180 s** without any change in coordinates; the statistics retroactively assign the initial time to the stop.
Furthermore, when a trip crosses midnight, the server correctly distributes moving and stopped durations across the days involved and divides the distance traveled proportionally to time, assuming a constant speed between two consecutive GPS readings.

## 📚 Documentation

- 📖 [User Manual](georuggine/documentation/UserManual.md): interface usage, DRIVER and ADMIN workflows, offline mode and common issues.
- 🏗️ [Developer Manual](georuggine/documentation/DeveloperManual.md): architecture, components, implementation choices and performance.
- 🔌 [gRPC Protocol Guide](georuggine/proto/README.md): Protobuf messages, RPCs, streams, JWT and code generation.
- 🧪 [Testing Report](georuggine/documentation/Testing.md): automated suite, manual tests, cross-platform coverage and limitations.
- 📊 [Project Presentation](./georuggine/documentation/GeoRuggine_G28_Presentazione.pdf): GeoRuggine overview, key features, architecture and project results.

## 🏗️ System architecture
![System architecture](./georuggine/documentation/images/Georuggine_Architettura.png)

| Component | Technology | Responsibilities |
|---|---|---|
| **GeoRuggine Client** | React, Vite, Tauri 2, Rust, tonic | DRIVER/ADMIN interfaces, Tauri commands, application state and asynchronous tasks |
| **Client-Server Communication** | gRPC, Protocol Buffers, tonic, JWT | Typed RPCs, authentication via bearer metadata, unary calls and server streaming |
| **GeoRuggine Server** | Rust, Tokio, Tonic | RPC handling, authentication, authorization, tracking, statistics and messaging |
| **Server runtime state** | Tokio, shared structures | Active trip management, disconnection watchdog and broadcast channels |
| **Server database** | PostgreSQL, SQLx | Persistence of users, trips, positions, status events and messages |
| **Client database** | Sled | Session persistence and local cache of trips, trajectories, messages and drivers |
| **GPS simulation** | RandomWalker | Generation of simulated GPS coordinates during tracking |
| **Monitoring and tools** | Rust, Tokio, `provision_admin` | CPU monitoring via `cpu_usage.log` and creation of ADMIN accounts |
| **Local environment** | Docker Compose, SQLx migrations | Starting the PostgreSQL database and managing migrations |

### Why these technologies?

**🔌 gRPC and Protocol Buffers**

A shared `.proto` contract reduces model duplication and enables compact binary serialization. The `SubscribeStats` and `SubscribeMessages` notifications use **server streaming**: the server can send events to clients without continuous polling for those notifications. Bidirectional gRPC streaming is not used for these RPCs. REST/JSON would be a viable alternative for traditional requests, but would have required an additional solution for push notifications.

**🗄️ PostgreSQL**

A relational database allows users, trips, coordinates, statuses and messages to be stored persistently, managing relationships and queries over historical data. The runtime data of the state machine remains separate from persistent records. An exclusively in-memory store would not have met the requirement to retain historical data.

**💾 Sled**

The embedded key/value database locally stores sessions and a limited copy of previously synchronized data. It enables offline access to information without turning the client into a second source of truth. **Offline mode does not allow new RPCs to be sent to the server** or guarantee access to data that has never been downloaded.

**⚡ Rust and Tokio**

Rust provides a compiled backend and explicit resource management; Tokio enables asynchronous handling of gRPC requests, notifications and periodic tasks, including CPU monitoring.

**🔐 Security**

Passwords are stored using **Argon2** hashing; after login, the server issues a **JWT** transmitted in the metadata of protected RPCs. ADMIN/DRIVER authorizations are checked on the server and have dedicated negative tests. **TLS 1.3 is not claimed to be active** in the development configuration: JWT authentication is not equivalent to channel encryption; a public deployment would require explicit configuration and verification of TLS and network security measures.

**🐳 Docker Compose**

The local development environment uses **Docker Compose** to start PostgreSQL in a container, ensuring a reproducible database configuration independent of the installations on developers' computers. This simplifies initial setup and reduces differences between development environments. The Rust server and Tauri client are instead run directly on the host.

### Architectural alternatives and performance considerations

GeoRuggine's technological choices were made considering not only functional requirements, but also operational efficiency, expected performance and development complexity.

* **Communication: direct TCP, REST/WebSocket and gRPC**

Initially, direct use of `tokio::net::TcpStream` and `tokio::net::TcpListener` was considered, implementing a custom application protocol over TCP. Although this solution could reduce protocol overhead and offer greater control over connections, it would have required manual implementation of serialization, message framing, error handling and streaming, increasing complexity and the risk of implementation inefficiencies.

REST/JSON with WebSocket would also have met the requirements, but would have required two distinct mechanisms for requests and notifications.

**gRPC was preferred for its trade-off between communication efficiency, streaming support and ease of management**, thanks to Protocol Buffers and HTTP/2.

* **Server persistence: PostgreSQL and SQLite**

SQLite would have offered a lighter, embedded solution that is easy to deploy. However, its serialized write model can become a limitation when numerous concurrent updates occur, such as those generated by tracking multiple drivers and messaging.

**PostgreSQL was preferred for handling concurrent transactions and multi-user workloads**, making it more suitable for a centralized backend, although it requires more resources and a dedicated database service.

* **Development environment: Docker Compose and native installation**

An alternative would have been to install and configure PostgreSQL directly on each computer. Although native execution can avoid some of the overhead introduced by virtualization or containerization, it would have required manual environment configuration, with possible differences between operating systems and database versions.

**Docker Compose was preferred for environment reproducibility, dependency isolation and ease of starting and managing the database**, accepting the additional resource consumption associated with running containers, particularly on macOS and Windows.

<u>**Overall considerations**</u>

The adopted technologies represent a trade-off between expected performance, resource consumption, concurrency and maintainability. The assessments are qualitative and based on the technical characteristics of the solutions.

## 📁 Repository structure

```text
G28/                           # Git root and this README.md
├── README.md
├── .github/
│   └── workflows/
│       ├── linux-check.yml
│       ├── macos-check.yml
│       └── windows-android-check.yml
└── georuggine/
    ├── Cargo.toml              # Rust workspace
    ├── Cargo.lock
    ├── .env.example            # Example configuration
    ├── docker-compose.yml
    ├── migrations/
    │   └── v1_initial_schema.sql
    ├── proto/
    │   ├── README.md
    │   ├── proto/georuggine.proto
    │   ├── src/lib.rs
    │   ├── Cargo.toml   
    │   └── build.rs
    ├── server/                  # Controllers, services, repositories, domain
    ├── client/                  # React, Vite, Tauri and Sled cache
    ├── scripts/
    │   └── setup-android.ps1
    └── documentation/
        ├── images/             # Documentation images
        ├── UserManual.md
        ├── GeoRuggine_G28_Presentazione.pdf
        ├── DeveloperManual.md
        └── Testing.md
```

## 🛠️ Requirements

- **Rust** and Cargo.
- **Node.js** and npm.
- **Docker Desktop / Docker Engine** with Docker Compose, for the development database.
- **Windows:** Microsoft toolchain and WebView2 required by Tauri.
- **Android:** Android Studio, SDK/NDK, JDK and Android Rust targets. Tests performed on the _Medium_Phone_API_37.0 (Android API 37, x86_64)_ emulator.
- **macOS:** Mac with Xcode and Command Line Tools. Desktop compilation verified locally and through GitHub Actions (macOS 15).
- **iOS:** Mac with Xcode, iOS simulator, CocoaPods, XcodeGen and iOS Rust targets. Tests performed on _iPhone 17 Simulator (iOS 27.2, Xcode 27.2)_.
- **Linux:** native Tauri/WebKitGTK dependencies and compatible toolchain; the build was verified via CI, not through a documented local GUI test.

The following commands are run from the **`G28/georuggine/`** directory, unless otherwise specified.

## 🚀 Installation and startup in development

### 1. Environment configuration

```powershell
# Windows PowerShell, from G28/georuggine
Copy-Item .env.example .env
```

On macOS/Linux: `cp .env.example .env`. Configure the `.env` file using a private, random `JWT_SECRET` key:

```dotenv
DATABASE_URL=postgres://georuggine_user:georuggine_password@localhost:5432/georuggine_db
JWT_SECRET=replace_with_a_long_random_secret
SERVER_ADDRESS=0.0.0.0:50051
```

The PostgreSQL values are **for development only**. `0.0.0.0` allows listening on all interfaces: use this configuration only on trusted networks, checking firewall rules. Do not publish `.env` or secrets.

### 2. Starting the database

```bash
docker compose up -d
```

The Compose file uses `postgres:15-alpine` and mounts `migrations/v1_initial_schema.sql` to **initialize a new volume**. Restarting an already initialized database does not automatically rerun the SQL script.

### 3. Starting the gRPC server

```bash
cargo run -p server --bin server
```

With the example configuration, it listens on TCP port **50051**. To stop it, press `Ctrl+C` in the terminal where it is running.

### 4. Creating the ADMIN account

With PostgreSQL running, from the `georuggine/` directory:

```bash
cargo run -p server --bin provision_admin
```

The command interactively prompts for a username, password and confirmation. DRIVER accounts are created through registration in the app. Public registration of an ADMIN is not supported.

### 5. Starting the desktop client (development)

```bash
cd client
npm ci
npm run tauri dev
```

To generate the desktop release for the current operating system:

```bash
npm run tauri build
```

The client must be able to reach the server's gRPC address. For other devices or simulators, check the host, address, port and firewall.

## 📱 Android — environment, release build and installation

On **Windows PowerShell**, from the `G28/georuggine/` directory, the project includes an environment setup script:

```powershell
. .\scripts\setup-android.ps1
cd client
npm run tauri android build -- --apk --target x86_64
```

The `. .\` prefix applies environment changes **in the current terminal**. `JAVA_HOME`, `PATH`, Android SDK and NDK configured in this way do not become permanent system settings; the compiled APK, however, remains on disk.

### Signing and installing the test APK

The release build used on the emulator may generate an unsigned APK file. **From the `client/` directory**, for the test procedure already used:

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

The **debug signature** is intended exclusively for testing and demonstrations, not for publishing the app in stores. Signing requires the Android debug keystore to be available.

### Starting the emulator

The AVD `Medium_Phone_API_37.0` was used during testing. When the emulator experienced graphics issues, it was started with:

```powershell
& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd Medium_Phone_API_37.0 -gpu software -no-snapshot-load
```

The AVD name is **specific to the PC** (list AVDs using `emulator -list-avds`). The `-gpu software` and `-no-snapshot-load` flags configure only that emulator launch; they do not turn a debug build into a release build.

The Android Studio emulator can reach the server running on the host via **`10.0.2.2`**, while the desktop normally uses `localhost`. A physical Android device requires a valid LAN address and a compatible network configuration.

## 🍎 iOS — environment, compilation and simulator launch

On **macOS**, from the `G28/georuggine/client/` directory, the iOS project was initially configured using:

```bash
npm run tauri ios init
```

The command generated the Xcode project in `src-tauri/gen/apple/`, which was subsequently included in the repository. **Initialization does not need to be repeated**, unless the native project needs to be regenerated.

To compile and run GeoRuggine on the simulator:

```bash
npm run tauri ios dev "iPhone 17"
```

**Xcode 27.2**, the **iPhone 17 (iOS 27.2)** simulator and the Rust target `aarch64-apple-ios-sim` were used during testing.

Compiling for iOS requires Xcode, CocoaPods, XcodeGen and the appropriate Rust target. The Apple toolchain must be configured correctly; the path used during testing was `/Applications/Xcode.app/Contents/Developer`.

### Starting the simulator

To open the iOS simulator on macOS:

```bash
open -a Simulator
```

Available simulators can be listed with:

```bash
xcrun simctl list devices available
```

The simulator used during testing was **iPhone 17**, with identifier `600DA583-8CAE-4FB8-8822-BBBA29134956`. This identifier is specific to the Mac used and may differ on other systems.

The iOS simulator reached the gRPC server running on the Mac via **`127.0.0.1:50051`**. A physical device would instead require an appropriate network configuration.

### Compiling and installing the application

The command `npm run tauri ios dev "iPhone 17"` compiles the client, installs the application on the simulator and launches it in development mode.

During the first compilation, a compatibility issue was resolved by updating `num_threads` from version `0.1.7` to `0.1.8` in `Cargo.lock`. The change is already included in the repository and requires no manual intervention.

**No signed iOS release was generated**, and installation on a physical device was not verified. Unlike Android, therefore, no procedure equivalent to signing and installing the release APK is documented.

## 🎬 Demo — Starting and verifying GeoRuggine

The demo allows the main features of GeoRuggine to be verified through one or more clients connected to the same server. A single client or two simultaneous instances, for example one desktop and one mobile, can be used to demonstrate interaction between DRIVER and ADMIN roles.

### 1. Starting the database

From the `G28/georuggine/` directory, start Docker and PostgreSQL:

```bash
docker compose up -d
```

### 2. Starting the server

Verify that the `.env` file is configured correctly, using `.env.example` as a reference.

**Windows (PowerShell):**

```powershell
$env:DATABASE_URL = "postgres://georuggine_user:georuggine_password@localhost:5432/georuggine_db"
$env:JWT_SECRET = "<segreto-configurato>"
$env:SERVER_ADDRESS = "0.0.0.0:50051"
cargo run -p server --bin server
```

**macOS/Linux (Bash/Zsh terminal):**

```bash
set -a
source .env
set +a
cargo run -p server --bin server
```

The server must be running and reachable on port `50051`.

If an up-to-date release executable is already available, it can be used instead of `cargo run`:

- **Windows:** `.\target\release\server.exe`
- **macOS/Linux:** `./target/release/server`

Release executables must have been compiled on the corresponding platform and must be up to date with the current code.

### 3. Starting the client

Start at least one instance of GeoRuggine using one of the following methods.

**Windows**

From the `G28/georuggine/` directory, start the previously compiled release client:

```powershell
.\target\release\georuggine-client.exe
```

Alternatively, use the previously generated MSI/NSIS installer.

**macOS/Linux**

From the `G28/georuggine/` directory, start the previously compiled desktop client:

```bash
./target/release/georuggine-client
```

**Android**

Start the Android emulator and open GeoRuggine from its icon, if the APK is already installed and up to date.

For APK compilation, signing and installation, refer to the dedicated Android section.

**iOS**

On macOS, open the simulator:

```bash
open -a Simulator
```

From the `G28/georuggine/client/` directory, start the iOS client:

```bash
npm run tauri ios dev "iPhone 17"
```

The command compiles and launches the application on the simulator. The documented procedure uses a development build, not a signed iOS release.

### Notes

- There is no need to recompile an already installed client or an existing release executable, provided it is up to date.
- Clients must be connected to the same server and database to share trips, statistics and messages.
- Platform-specific compilation and installation procedures are described in the respective sections of the README.
- On iOS, startup and functionality were verified on the simulator; no release deployment on a physical device was performed.

## 🌍 Cross-platform support and CI

GeoRuggine was compiled and verified on several platforms through local testing and automated GitHub Actions workflows. CI build checks are distinct from functional tests performed on the application.

| Platform | Build verification | Runtime testing | Notes |
|---|---|---|---|
| **Windows** | ✅ Local release and CI | ✅ Local functional tests | Server and desktop client; ADMIN demo with Android |
| **Android** | ✅ Local x86_64 APK and ARM64 APK via CI | ✅ Android API 37 emulator | DRIVER client; no testing on a physical device |
| **macOS** | ✅ Local release and CI | ✅ Local functional tests | Client launched and verified on Mac |
| **iOS** | ✅ Local development build | ✅ iPhone 17 simulator (iOS 27.2) | DRIVER and ADMIN E2E tests; no signed iOS release |
| **Linux** | ✅ Release build via CI | ⚪ Not verified | Compilation confirmed, no documented end-to-end GUI test |

### GitHub Actions workflows

The following are available in the Git root `G28/.github/workflows/`:

- [`linux-check.yml`](.github/workflows/linux-check.yml): Rust checks and release builds on Linux.
- [`macos-check.yml`](.github/workflows/macos-check.yml): Rust checks and release builds on macOS.
- [`windows-android-check.yml`](.github/workflows/windows-android-check.yml): Windows builds and Android ARM64 APK generation.

**All workflows successfully completed the build checks**, using the updated `Cargo.lock` with `num_threads 0.1.8`.

To view the results: **GitHub → Actions → workflow → run → commit**.

The workflows verify compilation according to the steps defined in their respective YAML files; they do not automatically run end-to-end functional tests. CI builds also do not imply the publication of downloadable installers or releases: artifacts are available only if the workflow explicitly uploads them.

For iOS, instead, compilation and functional testing were performed locally on the simulator, without a dedicated CI workflow.

## 🧪 Testing and verification

```bash
# From G28/georuggine/
cargo test --workspace
cargo check --workspace
```

Last reported verification: **54 tests passed, 0 failed** (4 client `RandomWalker` tests, 39 server unit tests, 8 gRPC authorization tests and 3 Tokio broadcast tests).

Manual testing included: login and registration, tracking, status transitions, statistics updated on Windows following Android position updates, direct and broadcast messages to a DRIVER, offline cache, reconnection and driver list refresh. **Known limitations:** end-to-end broadcasting with two distinct DRIVER users was not documented; the new stop-time calculation is covered by automated tests but not by a new quantitative measurement in the interface.

Details are available in the [Testing Report](georuggine/documentation/Testing.md).

## 📊 CPU monitoring and sizes

The server logs CPU time every **120 seconds** in `cpu_usage.log` and in the console. Project measurements include CPU time over the interval and cumulative CPU time.

| Windows/Android artifact | Size |
|---|---:|
| `server.exe` release | ~7.26 MiB |
| `georuggine-client.exe` release | ~12.92 MiB |
| Unsigned Android x86_64 release APK | ~14.32 MiB |

## 🔒 Deployment warnings

The demonstration configuration uses development credentials and addresses. Do not publish `.env`, `JWT_SECRET` or passwords. Server-side authorizations have been verified for some RPCs, but this does not replace a complete security audit. Deployment on untrusted networks requires verified transport encryption configuration, secret management and appropriate access policies.
