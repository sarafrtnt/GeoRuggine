# Manuale del Progettista - GeoRuggine

## Architettura

### Overview

GeoRuggine utilizza un'architettura client/server con comunicazione gRPC asincrona, implementata in Rust mediante Tonic.

```text

┌─────────────────────┐                 ┌─────────────────────┐
│  georuggine-client  │◄───── gRPC ────►│  georuggine-server  │
└─────────────────────┘                 └─────────────────────┘
          │                                       │
          │ utilizza                     utilizza │
          ▼                                       ▼
          └──────────────────┬────────────────────┘
                             │
                             ▼
                     ┌───────────────┐
                     │     proto     │
                     └───────────────┘

```

### Crates

#### proto

Libreria condivisa tra client e server contenente le definizioni necessarie alla comunicazione gRPC:

- **`proto/georuggine.proto`**: definisce il servizio `GeoRuggineService`, i messaggi Protobuf e le operazioni RPC disponibili.
- **`build.rs`**: genera automaticamente il codice Rust a partire dalle definizioni Protobuf, utilizzando `tonic-prost-build` e `protoc-bin-vendored`.
- **`src/lib.rs`**: espone i tipi e i servizi gRPC generati, rendendoli utilizzabili dal client e dal server.

#### georuggine-server

Server gRPC asincrono sviluppato in Rust con Tokio e Tonic, responsabile della gestione degli utenti, delle posizioni geografiche, dei viaggi, delle statistiche e della messaggistica.

- **`main.rs`**: punto di ingresso del server, inizializzazione delle dipendenze, connessione a PostgreSQL e avvio del servizio gRPC.
- **`controllers/`**: gestione delle richieste gRPC ricevute dai client.
- **`services/`**: implementazione della logica applicativa relativa ad autenticazione, tracking, viaggi, statistiche e messaggistica.
- **`repositories/`**: accesso ai dati persistenti memorizzati in PostgreSQL.
- **`models/`**: strutture dati utilizzate per rappresentare le entità del sistema.
- **`domain/`**: gestione dello stato runtime degli utenti e delle transizioni tra `DISCONNECTED`, `STOPPED` e `MOVING`.
- **`monitoring/`**: monitoraggio del tempo CPU del server, con registrazione periodica su file di log.

Il tracking utilizza inoltre un identificativo `client_instance_id` per distinguere le istanze del client e controllare quali possono inviare aggiornamenti di posizione per un viaggio attivo.

#### georuggine-client

Client grafico sviluppato con React e Tauri, che consente agli utenti di interagire con il sistema e comunicare con il server tramite gRPC.

- **`src-tauri/src/main.rs`**: punto di ingresso dell'applicazione sui sistemi desktop.
- **`src-tauri/src/lib.rs`**: inizializzazione di Tauri, gestione dello stato applicativo e registrazione dei comandi disponibili per il frontend.
- **`src-tauri/src/network/`**: gestione della connessione gRPC al server e dell'autenticazione delle richieste tramite JWT.
- **`src-tauri/src/commands/`**: implementazione dei comandi Rust richiamati dall'interfaccia React.
- **`src-tauri/src/database/`**: gestione della persistenza locale tramite Sled, inclusi sessioni e dati memorizzati nella cache.
- **`src/components/`**: componenti React che costituiscono l'interfaccia grafica.
- **`src/api/`**: funzioni utilizzate dal frontend per richiamare i comandi Tauri.
- **`src/styles/`**: fogli di stile dell'interfaccia grafica.

Il client desktop utilizza inoltre il plugin `tauri-plugin-single-instance` per impedire l'avvio di più istanze indipendenti dell'applicazione, evitando la duplicazione delle sessioni e delle operazioni eseguite.

## Protocollo di Comunicazione

### Flusso Tipico

1. Il client invia una richiesta gRPC `Register` per registrare un nuovo utente.
2. Il server restituisce la risposta alla richiesta di registrazione.
3. Il client invia una richiesta `Login` con le credenziali e riceve un token JWT.
4. Il client avvia un viaggio tramite `StartTrip` e invia periodicamente le coordinate geografiche tramite `SendPosition`.
5. Il server aggiorna lo stato dell'utente e memorizza i dati del viaggio in PostgreSQL.
6. Il client invia messaggi al server tramite `SendMessageToServer`.
7. Il server può inviare messaggi diretti o broadcast tramite `SendDirectMessage` e `SendBroadcastMessage`, rendendoli disponibili ai client attraverso lo stream gRPC `SubscribeMessages`.

## Dipendenze Chiave

| Crate | Versione dichiarata | Uso |
|---|---|---|
| `tokio` | 1.53.1 | Runtime asincrono per client e server |
| `tonic` | 0.14.6 | Comunicazione gRPC tra client e server |
| `prost` | 0.14.1 (server), 0.14.4 (proto) | Gestione dei messaggi Protocol Buffers |
| `tauri` | 2.12.1 | Framework per l'applicazione grafica multipiattaforma |
| `tauri-plugin-single-instance` | 2.5.3 | Gestione di una singola istanza del client desktop |
| `sqlx` | 0.8 | Accesso asincrono a PostgreSQL |
| `sled` | 0.34 | Persistenza locale e cache del client |
| `serde` | 1.0 | Serializzazione e deserializzazione dei dati |
| `jsonwebtoken` | 9.3 | Generazione e verifica dei token JWT |
| `argon2` | 0.5 | Hashing delle password |
| `uuid` | 1.0 (server), 1.27.0 (client) | Gestione degli identificativi univoci |
| `chrono` | 0.4 | Gestione di date e timestamp |
| `cpu-time` | 1 | Monitoraggio del tempo CPU del server |

## Estensibilità

### Aggiungere una Nuova Operazione gRPC

1. Definire la nuova RPC e i relativi messaggi di richiesta e risposta in `proto/georuggine.proto`.
2. Compilare il crate `proto`, che genera automaticamente il codice Rust tramite `build.rs`.
3. Implementare la nuova operazione in `server/src/controllers/georuggine_controller.rs`.
4. Aggiungere la logica applicativa necessaria in `server/src/services/`.
5. Se è necessario accedere ai dati persistenti, aggiornare i repository in `server/src/repositories/`.
6. Se l'operazione deve essere accessibile dall'interfaccia grafica, aggiungere il relativo comando in `client/src-tauri/src/commands/` e collegarlo al frontend React.

### Persistenza Dati

GeoRuggine utilizza due sistemi di persistenza:

- **PostgreSQL**: memorizza sul server i dati relativi agli utenti, ai viaggi, alle posizioni, agli stati e ai messaggi.
- **Sled**: gestisce la memorizzazione locale sul client, consentendo di conservare sessioni e dati nella cache anche in assenza di connessione.

Per estendere la persistenza è possibile modificare lo schema PostgreSQL tramite le migration SQL e aggiornare i repository del server. Sul client, eventuali nuovi dati locali possono essere gestiti attraverso il modulo `database/`.

Il client implementa inoltre un meccanismo di riconnessione automatica in caso di interruzione della comunicazione con il server.

## Supporto Multipiattaforma

GeoRuggine è progettato per essere eseguito su più piattaforme grazie all'utilizzo di Rust e del framework Tauri.

- **Windows**: compilazione ed esecuzione dell'applicazione desktop verificate.
- **Android**: esecuzione del client verificata tramite emulatore Android.
- **Linux e macOS**: compilazione del progetto verificata tramite workflow GitHub Actions. (TODO MANCA CLAUDIA!!!!)

La configurazione del client tiene conto delle differenze tra le piattaforme, in particolare per quanto riguarda l'indirizzo del server gRPC e le autorizzazioni di rete richieste su Android.

## Build e Test

Dalla directory principale `georuggine`:

```bash
# Compilazione release del server
cargo build --release -p server

# Test
cargo test --workspace

# Clippy
cargo clippy --workspace

# Verifica formattazione
cargo fmt --all -- --check
```

Per compilare il client Tauri, dalla directory `client`:

```bash
npm run tauri build
```

## Performance

- **Tokio**: runtime asincrono per la gestione concorrente delle richieste e delle operazioni del server.
- **gRPC e Protocol Buffers**: comunicazione tramite HTTP/2 e serializzazione binaria dei messaggi.
- **PostgreSQL**: memorizzazione persistente dei dati sul server, separata dalla gestione dello stato runtime.
- **Sled**: cache locale che permette al client di recuperare dati e sessioni senza richiedere necessariamente una connessione al server.
- **Monitoraggio CPU**: registrazione del tempo CPU utilizzato dal server ogni 120 secondi nel file `cpu_usage.log`.

## Dimensione Eseguibili

Per compilare il server in modalità release e misurare la dimensione dell'eseguibile:

```bash
cargo build --release -p server --bin server
```

Su Windows (PowerShell):

```powershell
(Get-Item target/release/server.exe).Length / 1MB
```

Su Linux e macOS:

```bash
ls -lh target/release/server
```

### Risultato della misurazione

La dimensione dell'eseguibile `server.exe`, compilato in modalità release su Windows, è risultata:

- **Dimensione in byte:** 7.544.320 byte
- **Dimensione in MiB:** 7,19 MiB (circa 7,54 MB)

La misurazione si riferisce alla versione del server compilata per Windows.

