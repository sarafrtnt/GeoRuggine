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

### `enum`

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

### Gestione dei trip e tracking

Le RPC dedicate al movimento sono:

```text
StartTrip
SendPosition
EndTrip
```

#### `StartTrip`

Crea un nuovo viaggio associato all'utente autenticato. Lo `user_id` viene ricavato dal JWT.

#### `SendPosition`

Il Client invia:

```proto
string trip_id
double latitude
double longitude
```

Il Server usa questi dati per salvare le coordinate e aggiornare lo stato dell'utente.

#### `EndTrip`

Termina il viaggio attivo e aggiorna il tempo di fine nel database.

---

## 3. Stati dell'utente

Gli stati previsti sono:

```text
MOVING
STOPPED
DISCONNECTED
```

Il Server registra nella tabella `status_event` solamente i cambiamenti effettivi di stato.

Esempi:

```text
DISCONNECTED -> MOVING
MOVING -> STOPPED
STOPPED -> MOVING
MOVING -> DISCONNECTED
```

Non viene registrato:

```text
MOVING -> MOVING
```

---

## 4. Statistiche di movimento

Le RPC dedicate alle statistiche sono:

```text
GetMyStats
GetUserStats
```

### `GetMyStats`

Restituisce le statistiche dell'utente autenticato.

### `GetUserStats`

Permette di richiedere le statistiche di uno specifico utente tramite:

```proto
string user_id
```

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

### `StatsResponse`

La risposta contiene:

```proto
double total_distance_km
double average_speed_kmh
uint64 movement_duration_secs
uint64 pause_duration_secs
repeated TrajectoryPoint trajectory
```

### `TrajectoryPoint`

```proto
string trip_id
double latitude
double longitude
int64 timestamp
```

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

### `GetMyMessages`

Permette all'utente autenticato di recuperare messaggi diretti e broadcast.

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
controllers/
├── auth_controller.rs
├── trip_controller.rs
├── stats_controller.rs
├── message_controller.rs
└── georuggine_controller.rs
```

### Lato CLIENT (`/client`)

Tonic genera automaticamente:

```rust
GeoRuggineServiceClient
```

Il Client può quindi collegarsi al Server e invocare le RPC come normali metodi Rust.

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
5. implementare le nuove funzioni richieste.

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
