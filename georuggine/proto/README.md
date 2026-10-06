# Guida al Protocollo: `georuggine.proto`

Questo file rappresenta il **Contratto ufficiale** tra il Client e il Server del progetto **GeoRuggine**.

In gRPC non è necessario gestire manualmente socket, parsing di stringhe o serializzazione dei dati.  
Le operazioni disponibili e i messaggi scambiati tra Client e Server vengono definiti nel file `.proto`, mentre `tonic-build` genera automaticamente il codice Rust necessario.

---

## 1. Concetti base di gRPC presenti in questo file

### `service` vs `message`

- **`service`**: definisce **COSA** può fare il sistema. È simile a un'interfaccia o a un `trait` Rust e contiene le funzioni remote (`rpc`) che il Server deve implementare e che il Client può chiamare.
- **`message`**: definisce **CON QUALI DATI** si comunica. I messaggi corrispondono alle strutture dati scambiate tra Client e Server e vengono convertiti in `struct` Rust dal codice generato.

Esempio:

```proto
service GeoRuggineService {
    rpc Register(RegisterRequest)
        returns (RegisterResponse);
}
```

### `rpc` - Remote Procedure Call

Una `rpc` rappresenta una funzione che il Client può invocare sul Server.

```proto
rpc NomeFunzione(Input) returns (Output);
```

Ad esempio:

```proto
rpc Login(LoginRequest)
    returns (LoginResponse);
```

Nel Server Rust diventerà un metodo asincrono simile a:

```rust
async fn login(
    &self,
    request: Request<LoginRequest>,
) -> Result<Response<LoginResponse>, Status>
```

### I numeri dei campi (`= 1`, `= 2`, ...)

```proto
string username = 1;
string password = 2;
```

Il numero associato al campo **non è un valore di default**. È un identificatore utilizzato da Protocol Buffers per serializzare il messaggio in formato binario.

**Regola importante:** una volta assegnato un numero a un campo, non dovrebbe essere modificato, perché questo potrebbe rompere la compatibilità con versioni precedenti del protocollo.

### `repeated`

`repeated` indica una lista di elementi.

```proto
repeated TrajectoryPoint trajectory = 7;
```

Nel codice Rust generato diventa concettualmente:

```rust
pub trajectory: Vec<TrajectoryPoint>
```

Nel progetto GeoRuggine viene utilizzato per restituire, ad esempio, la sequenza di punti che compongono la traiettoria di un utente.

### `enum`

Protocol Buffers permette anche di definire valori enumerati.

```proto
enum StatsRange {
    STATS_RANGE_UNSPECIFIED = 0;
    DAY = 1;
    WEEK = 2;
    MONTH = 3;
}
```

Questo enum permette di specificare l'intervallo temporale sul quale calcolare le statistiche.

---

## 2. Analisi delle funzionalità

### Autenticazione stateless

Le RPC principali sono:

```text
Register
Login
```

`Register` permette di creare un nuovo account.

`Login` verifica le credenziali dell'utente e restituisce un **JWT**.

Il token JWT non viene passato come campo all'interno dei messaggi protobuf successivi, ma viene inserito nelle **gRPC Metadata**:

```text
authorization: Bearer <token>
```

In questo modo le RPC protette possono identificare l'utente autenticato senza richiedere ogni volta `user_id` e password.

### Gestione dei trip e tracking

Le RPC dedicate al movimento sono:

```text
StartTrip
SendPosition
EndTrip
```

#### `StartTrip`

Crea un nuovo viaggio associato all'utente autenticato. Lo `user_id` viene ricavato dal JWT.

Il Server restituisce un `trip_id`, che identifica univocamente il viaggio.

#### `SendPosition`

Il Client invia:

```proto
string trip_id
double latitude
double longitude
```

Il Server usa questi dati per:

- salvare le coordinate nel database;
- aggiornare lo stato runtime dell'utente;
- rilevare eventuali transizioni tra `MOVING`, `STOPPED` e `DISCONNECTED`.

#### `EndTrip`

Termina il viaggio attivo e aggiorna il relativo record nel database impostando il tempo di fine.

---

## 3. Stati dell'utente

Gli stati previsti sono:

```text
MOVING
STOPPED
DISCONNECTED
```

La logica della macchina a stati è mantenuta nel dominio del Server e non viene inviata direttamente dal Client.

Il Server registra nella tabella `status_event` solamente i cambiamenti effettivi di stato.

Esempi:

```text
DISCONNECTED -> MOVING
MOVING -> STOPPED
STOPPED -> MOVING
MOVING -> DISCONNECTED
```

Non viene invece registrato:

```text
MOVING -> MOVING
```

perché non rappresenta una vera transizione.

---

## 4. Statistiche di movimento

Le RPC dedicate alle statistiche sono:

```text
GetMyStats
GetUserStats
```

### `GetMyStats`

Restituisce le statistiche dell'utente autenticato.

Lo `user_id` viene ricavato dal JWT.

### `GetUserStats`

Permette di richiedere le statistiche di uno specifico utente tramite:

```proto
string user_id
```

Questa RPC è pensata per l'analisi lato Server / amministrazione.

### Intervallo temporale

```proto
StatsRange range
```

Valori disponibili:

```text
DAY
WEEK
MONTH
```

che corrispondono rispettivamente a:

- giorno corrente;
- settimana corrente;
- mese corrente.

### `StatsResponse`

La risposta contiene:

```proto
double total_distance_km
double average_speed_kmh
uint64 movement_duration_secs
uint64 pause_duration_secs
repeated TrajectoryPoint trajectory
```

Il Server restituisce quindi:

- distanza totale percorsa;
- velocità media;
- durata complessiva del movimento;
- durata complessiva delle pause;
- traiettoria percorsa.

### `TrajectoryPoint`

```proto
string trip_id
double latitude
double longitude
int64 timestamp
```

Il `timestamp` è espresso come Unix timestamp in secondi.

---

## 5. Messaggistica

Le RPC previste sono:

```text
SendMessageToServer
GetMyMessages
SendDirectMessage
SendBroadcastMessage
```

### `SendMessageToServer`

Permette a un utente autenticato di inviare un messaggio al Server.

Il mittente viene identificato tramite JWT.

### `GetMyMessages`

Permette all'utente autenticato di recuperare:

- messaggi diretti;
- messaggi broadcast.

Lo `user_id` viene ricavato dal JWT.

### `SendDirectMessage`

Permette al Server / amministrazione di inviare un messaggio a un singolo utente.

```proto
string receiver_id
string content
```

### `SendBroadcastMessage`

Permette al Server / amministrazione di inviare lo stesso messaggio a tutti gli utenti.

### `MessageData`

```proto
string id
string sender_id
string receiver_id
string content
bool is_broadcast
int64 timestamp
```

`sender_id` e `receiver_id` possono essere stringhe vuote quando nel database il relativo campo è `NULL`.

---

## 6. Workflow: come usiamo questo file?

Il file `georuggine.proto` viene letto automaticamente da `tonic-build`, configurato in:

```text
proto/build.rs
```

Ogni volta che viene eseguito:

```bash
cargo build
```

il codice Rust necessario per Client e Server viene generato automaticamente.

### Lato SERVER (`/server`)

Tonic genera il trait:

```rust
GeoRuggineService
```

Il Server implementa questo trait tramite:

```rust
#[tonic::async_trait]
impl GeoRuggineService for GeoRuggineController {
    ...
}
```

Le RPC vengono delegate ai controller specifici:

```text
server/src/
├── controllers/
│   ├── auth_controller.rs
│   ├── georuggine_controller.rs
│   ├── message_controller.rs
│   ├── stats_controller.rs
│   ├── trip_controller.rs
│   └── mod.rs
├── domain/
│   ├── state.rs
│   ├── stats.rs
│   └── mod.rs
├── models/
├── repositories/
├── services/
├── lib.rs
└── main.rs
```

La cartella `domain/` contiene logica e strutture indipendenti dalla persistenza:

- `state.rs` contiene la macchina a stati runtime (`MOVING`, `STOPPED`, `DISCONNECTED`), `ServerState`, `ConnectedUser` e le transizioni di stato;
- `stats.rs` contiene le strutture e le funzioni pure usate per i calcoli statistici, come distanza totale, velocità media e intervalli temporali.

Le altre cartelle hanno responsabilità distinte:

```text
controllers/   -> gestione delle RPC gRPC
services/      -> logica applicativa e orchestrazione
repositories/  -> accesso a PostgreSQL
models/        -> modelli persistenti del database
domain/        -> logica e strutture del dominio indipendenti dal database
```

### Lato CLIENT (`/client`)

Tonic genera automaticamente:

```rust
GeoRuggineServiceClient
```

Il Client può quindi collegarsi al Server e invocare le RPC come normali metodi Rust.

Per le RPC protette il JWT deve essere inserito nelle metadata della richiesta.

---

## 7. Modifiche al file

Se è necessario aggiungere o modificare una RPC:

1. modificare `proto/proto/georuggine.proto`;
2. eseguire dalla root del progetto:

```bash
cargo build
```

3. `tonic-build` rigenera automaticamente il codice Rust;
4. il compilatore segnala i punti del Client o del Server da aggiornare;
5. implementare le nuove funzioni o i nuovi campi richiesti.

Questo mantiene sincronizzati:

```text
Client
   ↕
Protocol Buffers / gRPC
   ↕
Server
```

---

## 8. Struttura del crate `proto`

```text
proto/
├── proto/
│   └── georuggine.proto
├── src/
│   └── lib.rs
├── build.rs
├── Cargo.toml
└── README.md
```

Il crate `proto` fa parte del workspace Cargo principale insieme a:

```text
client
server
proto
```

Il workspace utilizza un unico `Cargo.lock` presente nella root del progetto.
