# Guida completa al protocollo gRPC di GeoRuggine

> **Documento:** `proto/README.md`  
> **Contratto di comunicazione:** [`proto/georuggine.proto`](proto/georuggine.proto)  
> **Progetto:** GeoRuggine — client Tauri/React, server Rust, PostgreSQL

## Introduzione

Il file `proto/proto/georuggine.proto` rappresenta il **contratto ufficiale tra client e server** di GeoRuggine. Definisce le operazioni richiamabili a distanza (*RPC*) e le strutture dei dati scambiati.

GeoRuggine utilizza **gRPC** e **Protocol Buffers (proto3)**. In questo modo non è necessario implementare manualmente il protocollo applicativo sopra i socket, il parsing dei messaggi o la serializzazione binaria. Il crate Rust `proto` genera, durante la compilazione, le strutture e le interfacce impiegate dagli altri crate del workspace.

Il protocollo supporta:
- registrazione, autenticazione e autorizzazione tramite JWT;
- avvio, recupero, aggiornamento e chiusura di un viaggio;
- storico personale e dettagli delle traiettorie;
- statistiche di movimento e notifiche in tempo reale;
- elenco dei conducenti per l'amministratore;
- messaggi diretti, broadcast e sottoscrizione ai nuovi messaggi.

**Ambito di questo documento:** vengono spiegati il contratto Protobuf, il significato delle RPC, i messaggi, i flussi di comunicazione e la generazione del codice. Le procedure di utilizzo dell'interfaccia appartengono al manuale utente; l'architettura completa del sistema al manuale del progettista.

---

## 1. Concetti fondamentali di gRPC e Protobuf

### 1.1 `service` e `message`

Un `service` stabilisce **quali operazioni sono disponibili**. È assimilabile a un'interfaccia o a un `trait` Rust; ciascuna `rpc` deve essere implementata dal server.

```proto
service GeoRuggineService {
    rpc Register(RegisterRequest) returns (RegisterResponse);
    rpc Login(LoginRequest) returns (LoginResponse);
}
```

Un `message` stabilisce **quali dati vengono trasferiti**. I messaggi definiti in Protobuf vengono trasformati dal generatore in strutture Rust.

```proto
message RegisterRequest {
    string username = 1;
    string password = 2;
}
```

### 1.2 RPC (*Remote Procedure Call*)

Una RPC consente al client di richiamare una funzione eseguita dal server:

```proto
rpc Login(LoginRequest) returns (LoginResponse);
```

Sul server Rust il metodo generato viene implementato, concettualmente, con una firma come questa:

```rust
async fn login(
    &self,
    request: tonic::Request<LoginRequest>,
) -> Result<tonic::Response<LoginResponse>, tonic::Status>
```

Nel progetto la comunicazione avviene in modo asincrono attraverso lo stack gRPC/Tonic.

### 1.3 Identificatori numerici dei campi

```proto
string username = 1;
string password = 2;
```

`1` e `2` sono **numeri identificativi dei campi nel formato Protobuf**, non valori predefiniti. Una volta distribuito un protocollo, cambiare il numero assegnato a un campo esistente può rompere la compatibilità con messaggi precedenti. I numeri rimossi dovrebbero essere riservati in successive evoluzioni del `.proto`.

### 1.4 `repeated` e strutture Rust

`repeated` rappresenta una sequenza di valori:

```proto
repeated TrajectoryPoint trajectory = 7;
```

Nel codice Rust generato equivale concettualmente a:

```rust
pub trajectory: Vec<TrajectoryPoint>
```

In GeoRuggine è usato, per esempio, per punti di traiettoria, elenchi di conducenti, viaggi e messaggi.

### 1.5 Enumerazioni

Il protocollo definisce gli intervalli delle statistiche con un'enumerazione:

```proto
enum StatsRange {
    STATS_RANGE_UNSPECIFIED = 0;
    DAY = 1;
    WEEK = 2;
    MONTH = 3;
}
```

Il valore `0` indica il caso non specificato. Le altre varianti selezionano il giorno, la settimana e il mese correnti.

### 1.6 RPC unary e server streaming

Le RPC tradizionali di GeoRuggine sono **unary**: una richiesta produce una risposta.

```proto
rpc GetMyStats(StatsRequest) returns (StatsResponse);
```

Le sottoscrizioni sono invece **server-streaming**: dopo una richiesta iniziale, il server mantiene aperto uno stream e può inviare più eventi.

```proto
rpc SubscribeStats(SubscribeStatsRequest)
    returns (stream StatsChangedEvent);

rpc SubscribeMessages(SubscribeMessagesRequest)
    returns (stream MessageData);
```

Gli stream servono a evitare di interrogare continuamente il server per ogni nuova statistica o comunicazione. Non sostituiscono, però, i dati persistenti nel database.

---

## 2. Catalogo completo delle RPC

Tutte le RPC appartengono al servizio `GeoRuggineService`.

| Area | RPC | Richiesta | Risposta | Scopo |
|---|---|---|---|---|
| Autenticazione | `Register` | `RegisterRequest` | `RegisterResponse` | Creazione account |
| Autenticazione | `Login` | `LoginRequest` | `LoginResponse` | Accesso e rilascio JWT |
| Tracking | `StartTrip` | `StartTripRequest` | `StartTripResponse` | Inizio viaggio |
| Tracking | `GetActiveTrip` | `GetActiveTripRequest` | `GetActiveTripResponse` | Recupero viaggio in corso |
| Tracking | `SendPosition` | `PositionUpdate` | `Ack` | Invio coordinate |
| Tracking | `EndTrip` | `EndTripRequest` | `Ack` | Chiusura viaggio |
| Storico | `GetMyTripHistory` | `GetMyTripHistoryRequest` | `GetMyTripHistoryResponse` | Elenco viaggi conclusi |
| Storico | `GetMyTripDetails` | `GetMyTripDetailsRequest` | `GetMyTripDetailsResponse` | Dettaglio e traiettoria |
| Statistiche | `GetMyStats` | `StatsRequest` | `StatsResponse` | Statistiche personali |
| Statistiche | `GetUserStats` | `UserStatsRequest` | `StatsResponse` | Statistiche di un conducente |
| Statistiche | `SubscribeStats` | `SubscribeStatsRequest` | stream `StatsChangedEvent` | Notifiche delle modifiche |
| Gestione utenti | `GetDrivers` | `GetDriversRequest` | `GetDriversResponse` | Elenco conducenti |
| Messaggi | `SendMessageToServer` | `SendMessageToServerRequest` | `Ack` | Messaggio DRIVER → ADMIN/server |
| Messaggi | `GetMyMessages` | `GetMyMessagesRequest` | `MessagesResponse` | Messaggi del proprio account |
| Messaggi | `GetMessagesToServer` | `GetMessagesToServerRequest` | `MessagesResponse` | Messaggi ricevuti dall'amministrazione |
| Messaggi | `SendDirectMessage` | `SendDirectMessageRequest` | `Ack` | Messaggio diretto ADMIN → DRIVER |
| Messaggi | `SendBroadcastMessage` | `SendBroadcastMessageRequest` | `Ack` | Broadcast amministrativo |
| Messaggi | `SubscribeMessages` | `SubscribeMessagesRequest` | stream `MessageData` | Nuovi messaggi in tempo reale |

Le autorizzazioni effettive sono applicate dai controller lato server: **non è sufficiente nascondere un pulsante nella UI**. I test automatici del progetto includono verifiche negative su operazioni amministrative richieste da un DRIVER.

---

## 3. Autenticazione e identità

### 3.1 `Register`

```proto
message RegisterRequest {
    string username = 1;
    string password = 2;
}

message RegisterResponse {
    bool success = 1;
    string message = 2;
    string user_id = 3;
}
```

`Register` crea un account; la risposta contiene un esito, un messaggio esplicativo e l'identificativo assegnato all'utente.

### 3.2 `Login`

```proto
message LoginRequest {
    string username = 1;
    string password = 2;
}

message LoginResponse {
    string token = 1;
}
```

Il login verifica le credenziali e restituisce un **JSON Web Token (JWT)**. Il JWT viene usato nelle successive richieste protette.

### 3.3 Metadata gRPC e autenticazione stateless

Per le operazioni autenticate il token viene trasmesso nelle **metadata gRPC** della richiesta, non ripetuto come campo di ogni messaggio Protobuf:

```text
authorization: Bearer <token>
```

Il server ricava l'identità e il ruolo dal token. Per esempio, `GetMyStats` e `GetMyTripHistory` non richiedono `user_id` come parametro: l'utente è quello autenticato.

Questa scelta evita che il client possa semplicemente dichiarare di essere un altro utente. Per le chiamate che indicano un destinatario o un utente differente, il server deve verificare i relativi permessi.

### 3.4 Accesso amministrativo

Le operazioni di amministrazione includono, tra le altre, `GetDrivers`, `GetUserStats`, `GetMessagesToServer`, `SendDirectMessage` e `SendBroadcastMessage`.

Il progetto contiene test che verificano il rifiuto di richieste DRIVER a questi metodi. Le richieste prive di credenziali valide sono rifiutate con errori gRPC di autenticazione; quelle con credenziali valide ma privilegi insufficienti con errori di autorizzazione.

---

## 4. Gestione del viaggio e tracking

### 4.1 `StartTrip`

```proto
message StartTripRequest {}

message StartTripResponse {
    bool success = 1;
    string message = 2;
    string trip_id = 3;
}
```

Un DRIVER autenticato avvia un viaggio. Il server ne associa l'identità al JWT e restituisce il `trip_id`, da usare negli aggiornamenti e nella chiusura.

### 4.2 `GetActiveTrip`: recupero dopo riapertura o riconnessione

```proto
message GetActiveTripRequest {
    string client_instance_id = 1;
}

message GetActiveTripResponse {
    bool active = 1;
    string trip_id = 2;
    bool can_track = 3;
    string status = 4;
    bool has_position = 5;
    double latitude = 6;
    double longitude = 7;
}
```

Significato dei campi:
- `active`: esiste un viaggio aperto;
- `trip_id`: identificativo del viaggio;
- `can_track`: questa istanza client è autorizzata a produrre nuove coordinate;
- `status`: stato attuale esposto dal server;
- `has_position`: il server dispone di una posizione utilizzabile;
- `latitude`, `longitude`: ultima posizione disponibile.

Il `client_instance_id` identifica l'istanza Tauri che richiede di riprendere il viaggio. È **diverso dall'identità dell'utente**: l'utente è autenticato dal JWT, mentre l'istanza è utilizzata per gestire la proprietà del tracking ed evitare che più istanze producano coordinate per lo stesso viaggio.

### 4.3 `SendPosition`

```proto
message PositionUpdate {
    string trip_id = 1;
    double latitude = 2;
    double longitude = 3;
    string client_instance_id = 4;
}

message Ack {
    bool success = 1;
    string message = 2;
}
```

Durante il viaggio il client invia periodicamente coordinate GPS simulate. La procedura implementata e verificata prevede aggiornamenti a intervalli di circa **30 secondi**.

Il server:
1. valida autenticazione e associazione al viaggio;
2. verifica il diritto dell'istanza a inviare tracking;
3. salva la posizione;
4. aggiorna lo stato runtime;
5. registra le transizioni effettive di stato;
6. rende disponibili i nuovi dati per statistiche e sottoscrizioni.

Il server non deve considerare affidabile un'identità indicata unilateralmente dal client: fa riferimento al JWT e alle verifiche sul viaggio.

### 4.4 `EndTrip`

```proto
message EndTripRequest {
    string trip_id = 1;
}
```

`EndTrip` termina il viaggio e aggiorna il relativo record persistente con l'ora di fine. La risposta è un `Ack`.

### 4.5 Flusso operativo

```text
DRIVER                        SERVER
  |                              |
  |--- Login ------------------->|
  |<-- JWT ----------------------|
  |--- StartTrip + JWT --------->|
  |<-- trip_id ------------------|
  |--- SendPosition ----------->|
  |<-- Ack ----------------------|
  |--- SendPosition ----------->|
  |<-- Ack ----------------------|
  |       ...                    |
  |--- EndTrip(trip_id) -------->|
  |<-- Ack ----------------------|
```

In caso di riapertura del client durante un viaggio attivo, `GetActiveTrip` permette di recuperare le informazioni necessarie. L'invio delle coordinate resta subordinato a `can_track`.

---

## 5. Macchina a stati del conducente

Gli stati gestiti nel server sono:

```text
MOVING
STOPPED
DISCONNECTED
```

La macchina a stati appartiene al **dominio del server**, non al frontend. L'applicazione mostra il risultato, ma non decide autonomamente le transizioni.

Esempi di transizioni:

```text
DISCONNECTED -> MOVING
MOVING       -> STOPPED
STOPPED      -> MOVING
MOVING       -> DISCONNECTED
```

Il server registra nella tabella degli eventi di stato soltanto i cambiamenti effettivi; per esempio `MOVING -> MOVING` non genera un nuovo evento.

### 5.1 Riconoscimento delle soste

Dopo **180 secondi** senza variazione delle coordinate il conducente passa da `MOVING` a `STOPPED`. Quando riceve una posizione diversa, torna a `MOVING`.

Ai fini statistici, una sosta riconosciuta include retroattivamente anche il periodo iniziale di immobilità: una sosta di cinque minuti deve quindi essere conteggiata come cinque minuti di pausa, non soltanto come due minuti successivi alla soglia.

### 5.2 Disconnessione

Il server può classificare come `DISCONNECTED` un utente che non invia più aggiornamenti entro il timeout previsto dalla logica runtime. La disconnessione non equivale a una pausa: il tempo disconnesso deve essere distinto da quello in stato `STOPPED`.

---

## 6. Storico personale dei viaggi

### 6.1 `GetMyTripHistory`: elenco paginato

```proto
message GetMyTripHistoryRequest {
    uint32 limit = 1;
    uint64 offset = 2;
}

message TripHistoryItem {
    string trip_id = 1;
    int64 start_time = 2;
    int64 end_time = 3;
    uint64 duration_secs = 4;
}

message GetMyTripHistoryResponse {
    repeated TripHistoryItem trips = 1;
    uint64 total_count = 2;
}
```

La richiesta recupera i viaggi **conclusi dell'utente autenticato**, senza richiedere un suo identificativo esplicito.

Secondo il contratto:
- `limit = 0` usa il valore predefinito **20**;
- il server applica un limite massimo di **50** elementi;
- `offset` indica quanti viaggi saltare;
- `total_count` permette al client di gestire la paginazione.

`start_time` ed `end_time` sono timestamp Unix in secondi; `duration_secs` rappresenta la durata del viaggio.

### 6.2 `GetMyTripDetails`: singolo viaggio

```proto
message GetMyTripDetailsRequest {
    string trip_id = 1;
}

message GetMyTripDetailsResponse {
    TripHistoryItem trip = 1;
    repeated TrajectoryPoint trajectory = 2;
}
```

La risposta contiene il riepilogo di un viaggio concluso e la sua traiettoria, composta dalle posizioni effettivamente registrate.

Il server verifica che il viaggio appartenga all'utente autenticato. Una traiettoria può essere vuota quando non esistono punti salvati.

### 6.3 Relazione con la cache locale

Il protocollo definisce come recuperare i dati dal server. La **cache locale Sled** è invece una responsabilità del client: conserva dati già sincronizzati, permette la consultazione offline dello storico e viene aggiornata al login, dopo una riconnessione e al termine dei viaggi.

La cache non costituisce una seconda fonte autorevole: PostgreSQL rimane la sorgente persistente dei dati sul server.

---

## 7. Statistiche di movimento

### 7.1 Richieste

```proto
enum StatsRange {
    STATS_RANGE_UNSPECIFIED = 0;
    DAY = 1;
    WEEK = 2;
    MONTH = 3;
}

message StatsRequest {
    StatsRange range = 1;
}

message UserStatsRequest {
    string user_id = 1;
    StatsRange range = 2;
}
```

- `GetMyStats`: statistiche del DRIVER autenticato.
- `GetUserStats`: statistiche di un conducente specifico, destinate alle funzionalità amministrative.

Gli intervalli `DAY`, `WEEK` e `MONTH` corrispondono rispettivamente a giorno, settimana e mese correnti secondo la logica temporale del server.

### 7.2 `StatsResponse`

```proto
message StatsResponse {
    bool success = 1;
    string message = 2;
    double total_distance_km = 3;
    double average_speed_kmh = 4;
    uint64 movement_duration_secs = 5;
    uint64 pause_duration_secs = 6;
    repeated TrajectoryPoint trajectory = 7;
}
```

La risposta contiene:
- `total_distance_km`: distanza totale, in chilometri;
- `average_speed_kmh`: velocità media, in km/h;
- `movement_duration_secs`: tempo di movimento, in secondi;
- `pause_duration_secs`: tempo di pausa, in secondi;
- `trajectory`: punti della traiettoria associati al periodo richiesto;
- `success`, `message`: informazioni applicative sull'esito.

### 7.3 `TrajectoryPoint`

```proto
message TrajectoryPoint {
    string trip_id = 1;
    double latitude = 2;
    double longitude = 3;
    int64 timestamp = 4;
}
```

Ogni punto specifica viaggio, coordinate e istante di acquisizione. Il `timestamp` è un **Unix timestamp espresso in secondi**.

### 7.4 Come vengono calcolate le statistiche

Il server utilizza le posizioni e gli eventi di stato memorizzati:
- la distanza è ottenuta dai segmenti tra posizioni consecutive, con calcolo geografico;
- la velocità media considera la distanza e il tempo di movimento;
- movimento e pause vengono ricostruiti dagli intervalli di stato;
- la pausa riconosciuta dopo 180 secondi viene attribuita retroattivamente;
- le durate sono limitate ai confini dell'intervallo richiesto.

**Attraversamento della mezzanotte:** per un segmento GPS che attraversa il confine di un intervallo, il server ripartisce la distanza in proporzione al tempo, assumendo una velocità uniforme tra due campioni. I test automatici verificano la ripartizione tra giorni, la somma dei segmenti e i casi con timestamp identici.

### 7.5 Esempio di interpretazione

Se il server restituisce:

```text
total_distance_km       = 4.2
average_speed_kmh       = 12.6
movement_duration_secs  = 1200
pause_duration_secs     = 300
```

il conducente ha percorso **4,2 km**, con una velocità media di **12,6 km/h** sui **20 minuti di movimento**, e con **5 minuti di pausa**. Questo è un esempio illustrativo, non un risultato estratto dal database.

---

## 8. Statistiche in tempo reale: `SubscribeStats`

La versione aggiornata del protocollo contiene:

```proto
rpc SubscribeStats(SubscribeStatsRequest)
    returns (stream StatsChangedEvent);
```

### 8.1 Richiesta

```proto
message SubscribeStatsRequest {
    string user_id = 1;
}
```

- `user_id` vuoto: sottoscrizione relativa all'utente autenticato;
- `user_id` valorizzato: il server verifica che il richiedente abbia il diritto di osservare l'utente indicato.

La sottoscrizione non permette di aggirare le autorizzazioni previste per `GetUserStats`.

### 8.2 Evento ricevuto

```proto
message StatsChangedEvent {
    string user_id = 1;
    string trip_id = 2;
    StatsChangeKind kind = 3;
}

enum StatsChangeKind {
    STATS_CHANGE_KIND_UNSPECIFIED = 0;
    POSITION_RECORDED = 1;
    TRIP_ENDED = 2;
    STATUS_CHANGED = 3;
}
```

L'evento notifica **che i dati sono cambiati**, non contiene la nuova statistica completa.

Tipi di evento:
- `POSITION_RECORDED`: nuova posizione salvata;
- `TRIP_ENDED`: viaggio concluso;
- `STATUS_CHANGED`: transizione di stato registrata.

### 8.3 Flusso di aggiornamento

```text
CLIENT                         SERVER
  |                              |
  |--- SubscribeStats + JWT ---->|
  |<==== stream aperto ==========|
  |                              |
  |<--- StatsChangedEvent -------|  (dopo salvataggio)
  |--- GetMyStats / GetUserStats>|
  |<--- StatsResponse -----------|
  |                              |
  |<--- StatsChangedEvent -------|
  |--- GetMyStats / GetUserStats>|
  |<--- StatsResponse -----------|
```

Il frontend aggiorna la visualizzazione quando il client riceve il cambiamento e recupera i valori aggiornati. In questo modo si evita di trasferire l'intero riepilogo statistico dentro ogni notifica.

### 8.4 Riconnessione e persistenza

Gli eventi dello stream **non costituiscono uno storico persistente**. Se il client perde la connessione, potrebbe non ricevere alcune notifiche. Dopo la riconnessione, deve quindi:
1. ricreare la sottoscrizione;
2. richiedere nuovamente le statistiche correnti;
3. visualizzare i valori recuperati da PostgreSQL.

Le notifiche di cambiamento sono emesse dopo il salvataggio dei dati, così il successivo recupero può leggere uno stato aggiornato.

---

## 9. Gestione dei conducenti: `GetDrivers`

```proto
message GetDriversRequest {}

message DriverInfo {
    string user_id = 1;
    string username = 2;
}

message GetDriversResponse {
    bool success = 1;
    string message = 2;
    repeated DriverInfo drivers = 3;
}
```

Questa RPC fornisce all'ADMIN l'elenco dei conducenti disponibili nel sistema. Ogni elemento include identificativo e nome utente.

Il client amministrativo utilizza questo elenco per selezionare un conducente e accedere alle funzioni autorizzate, ad esempio alle relative statistiche. La dashboard può aggiornare periodicamente l'elenco senza costringere l'amministratore a cambiare pagina.

---

## 10. Messaggistica

### 10.1 RPC disponibili

```text
SendMessageToServer
GetMyMessages
GetMessagesToServer
SendDirectMessage
SendBroadcastMessage
SubscribeMessages
```

Il protocollo distingue le comunicazioni del DRIVER verso l'amministrazione, i messaggi diretti verso un singolo DRIVER e quelli broadcast.

### 10.2 DRIVER → amministrazione

```proto
message SendMessageToServerRequest {
    string content = 1;
}
```

`SendMessageToServer` consente al conducente di inviare un messaggio. Il mittente viene ricavato dal JWT, non dichiarato nel corpo della richiesta.

La risposta è `Ack`, con `success` e `message`.

### 10.3 Recupero dei messaggi

```proto
message GetMyMessagesRequest {}

message GetMessagesToServerRequest {}

message MessagesResponse {
    bool success = 1;
    string message = 2;
    repeated MessageData messages = 3;
}
```

- `GetMyMessages`: recupera i messaggi pertinenti all'utente autenticato, inclusi messaggi diretti e broadcast.
- `GetMessagesToServer`: consente all'amministrazione di recuperare i messaggi indirizzati al server.

Queste RPC consentono di recuperare dati persistenti indipendentemente dalla ricezione in tempo reale.

### 10.4 ADMIN → singolo DRIVER

```proto
message SendDirectMessageRequest {
    string receiver_id = 1;
    string content = 2;
}
```

`receiver_id` identifica il destinatario. Il server verifica i permessi di invio prima di accettare il messaggio.

### 10.5 Broadcast

```proto
message SendBroadcastMessageRequest {
    string content = 1;
}
```

Il messaggio broadcast è rivolto ai conducenti previsti dalla logica del sistema. L'operazione è riservata all'amministrazione.

### 10.6 Struttura `MessageData`

```proto
message MessageData {
    string id = 1;
    string sender_id = 2;
    string receiver_id = 3;
    string content = 4;
    bool is_broadcast = 5;
    int64 timestamp = 6;
}
```

Campi:
- `id`: identificativo del messaggio;
- `sender_id`: mittente, quando presente;
- `receiver_id`: destinatario diretto, quando presente;
- `content`: testo;
- `is_broadcast`: segnala l'invio collettivo;
- `timestamp`: istante di creazione, in secondi Unix.

Nell'attuale contratto, gli identificativi SQL assenti (`NULL`) possono essere rappresentati come stringhe vuote.

### 10.7 `SubscribeMessages`: consegna in tempo reale

```proto
message SubscribeMessagesRequest {}

rpc SubscribeMessages(SubscribeMessagesRequest)
    returns (stream MessageData);
```

Il client autenticato apre uno stream e riceve i nuovi messaggi destinati al suo account.

```text
CLIENT                       SERVER
  |                            |
  |--- SubscribeMessages ----->|
  |<==== stream aperto ========|
  |<--- MessageData -----------|
  |<--- MessageData -----------|
```

Lo stream non sostituisce il recupero dello storico. Dopo un'interruzione della rete, il client può utilizzare `GetMyMessages` o la RPC pertinente al suo ruolo per sincronizzare i messaggi persistenti.

### 10.8 Broadcast e destinatari multipli

La distribuzione in tempo reale si basa anche sulle primitive `tokio::sync::broadcast`. I test presenti nel server coprono:
- comportamento di un destinatario in ritardo;
- consegna dello stesso messaggio a due subscriber;
- comportamento di un subscriber collegato dopo un messaggio.

Questi test riguardano il meccanismo Tokio; non equivalgono, da soli, a una prova end-to-end con due applicazioni Android distinte.

---

## 11. Codici di esito ed errori

Nel protocollo esistono **due livelli diversi** di segnalazione:

1. **Errore gRPC**: per esempio autenticazione mancante, permessi insufficienti, errore di richiesta o problema di trasporto; viene rappresentato attraverso `tonic::Status`.
2. **Esito applicativo**: alcune risposte includono `success` e `message` per descrivere l'esito di un'operazione completata a livello di RPC.

Esempi rilevanti:
- una richiesta con JWT mancante o non valido può ottenere `UNAUTHENTICATED`;
- un DRIVER che tenta una funzione esclusiva dell'ADMIN può ottenere `PERMISSION_DENIED`.

Il client deve distinguere i due casi e non interpretare `success = true/false` come sostituto di tutti gli errori gRPC.

---

## 12. Generazione del codice Rust

### 12.1 Struttura del crate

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

Il crate `proto` fa parte del workspace Cargo assieme a `client` e `server`. Il progetto utilizza un unico `Cargo.lock` nella root.

### 12.2 Il vero `proto/build.rs`

Nel progetto analizzato la generazione è configurata così:

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc_path = protoc_bin_vendored::protoc_bin_path()?;

    let mut config = tonic_prost_build::Config::new();

    config.protoc_executable(protoc_path);

    tonic_prost_build::configure().compile_with_config(
        config,
        &["proto/georuggine.proto"],
        &["proto"],
    )?;

    Ok(())
}
```

Quindi, diversamente da una precedente versione di questo README, il progetto usa specificamente:
- **`tonic-prost-build`** per la generazione del codice gRPC/Protobuf;
- **`protoc-bin-vendored`** per ottenere un eseguibile `protoc` appropriato senza richiederne necessariamente una installazione separata.

### 12.3 Dipendenze del crate

Le versioni riportate nel file `proto/Cargo.toml` analizzato sono:

| Dipendenza | Versione | Scopo |
|---|---:|---|
| `prost` | `0.14.4` | Tipi e serializzazione Protobuf |
| `tonic` | `0.14.6` | Supporto gRPC |
| `tonic-prost` | `0.14.6` | Integrazione Tonic/Prost |
| `tonic-prost-build` | `0.14.6` | Generazione Rust da `.proto` |
| `protoc-bin-vendored` | `3.2.0` | Compilatore Protobuf incorporato nei tool di build |

Le ultime due dipendenze sono dichiarate come `build-dependencies`.

### 12.4 Compilazione

Dalla root del repository:

```bash
cargo build
```

Durante la compilazione, Cargo esegue il build script del crate interessato, generando i componenti Rust necessari. Le strutture dei messaggi e gli stub/client e server sono quindi disponibili agli altri crate.

### 12.5 Lato server

Il server implementa l'interfaccia gRPC generata, delegando la logica ai controller e ai servizi. I percorsi principali sono:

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

Responsabilità:
- `controllers/`: ricevono e gestiscono le RPC;
- `services/`: coordinano le operazioni applicative;
- `repositories/`: accedono a PostgreSQL;
- `models/`: rappresentano i dati persistenti;
- `domain/`: contiene macchina a stati e calcoli indipendenti dal database.

L'interfaccia di servizio generata è concettualmente `GeoRuggineService`, implementata dal controller gRPC dell'applicazione.

### 12.6 Lato client

Il codice generato mette a disposizione il client gRPC (`GeoRuggineServiceClient`) e i messaggi tipizzati. Il backend Tauri li utilizza per comunicare con il server.

Il frontend React non invoca direttamente i metodi gRPC: interagisce con il backend Rust tramite i comandi/eventi dell'applicazione. Il backend si occupa delle chiamate e delle sottoscrizioni, incluse le metadata di autenticazione.

---

## 13. Modificare o estendere il protocollo

Se è necessario aggiungere una RPC:

1. modificare `proto/proto/georuggine.proto`;
2. dichiarare nuovi messaggi di richiesta/risposta, se necessari;
3. eseguire dalla root:

   ```bash
   cargo build
   ```

4. aggiornare l'implementazione server, i controlli di accesso e i servizi;
5. aggiornare il client che chiama la RPC;
6. aggiungere test per casi validi, errori e autorizzazioni;
7. aggiornare questo README.

### 13.1 Compatibilità

Quando si cambia uno schema già usato da più client:
- non riutilizzare numeri di campo precedentemente assegnati;
- preferire nuovi campi opzionali/compatibili a modifiche incompatibili;
- conservare nomi e significati stabili delle RPC;
- considerare che client e server potrebbero non essere aggiornati nello stesso istante;
- verificare le varianti enum sconosciute o non specificate.

### 13.2 Aggiungere uno stream

Per una nuova sottoscrizione server-streaming:
- dichiarare `returns (stream EventType)`;
- definire un evento piccolo e significativo;
- verificare autenticazione e autorizzazioni prima dell'apertura;
- prevedere la chiusura e la riapertura dopo la disconnessione;
- stabilire se l'evento è soltanto una notifica o contiene dati persistenti;
- definire la strategia di recupero dopo eventi persi.

---

## 14. Verifiche e test del protocollo

I test del workspace si eseguono dalla root:

```bash
cargo test --workspace
cargo check --workspace
```

Nell'ultima sessione di verifica sono stati superati **54 test automatici complessivi**, inclusi:
- quattro test del generatore di movimento `RandomWalker`;
- test della macchina a stati;
- test dei calcoli statistici, delle pause e dei confini temporali;
- otto test sui controlli di autorizzazione gRPC;
- tre test relativi alla distribuzione tramite broadcast Tokio.

Il crate `proto` non contiene necessariamente test propri: la compilazione dei messaggi generati e le verifiche dei controller fanno parte della validazione del sistema nel suo insieme.

Per le prove manuali e multipiattaforma fare riferimento al documento [`documentation/Testing.md`](../documentation/Testing.md) nella root del progetto.

---

## 15. Riferimenti all'altra documentazione

- [README principale di GeoRuggine](../../README.md): panoramica, prerequisiti, setup, build e avvio.
- [Manuale utente](../documentation/UserManual.md): funzionalità DRIVER e ADMIN.
- [Report dei test](../documentation/Testing.md): risultati automatici e verifiche manuali.
- [Manuale del progettista](../documentation/DeveloperManual.md): architettura, scelte implementative e responsabilità dei moduli.


