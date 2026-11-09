
# GeoRuggine — Test e verifiche

**Gruppo G28 · API Programming**

Questo documento raccoglie i test automatici Rust, le verifiche funzionali manuali effettuate sulle diverse piattaforme e i controlli di compilazione tramite GitHub Actions.

I risultati riportati si riferiscono alle prove effettivamente svolte e non costituiscono una certificazione di copertura completa o di idoneità alla distribuzione pubblica.

## 1. Ambiente delle prove

L'ambiente di test comprende:

- **Backend:** server Rust/Tokio con comunicazione gRPC tramite Tonic.
- **Database server:** PostgreSQL eseguito tramite Docker Compose.
- **Client:** applicazione React/Tauri 2 con componenti Rust.
- **Tracking:** generazione di coordinate simulate tramite RandomWalker.
- **Comunicazione:** porta gRPC di sviluppo `50051`.

Le verifiche sono state effettuate nei seguenti ambienti:

| Piattaforma | Ambiente di test | Tipologia |
|---|---|---|
| **Windows** | Client desktop Tauri release | Test funzionali locali |
| **Android** | APK release x86_64, emulatore Medium_Phone_API_37.0 | Test funzionali locali |
| **MacOS** | Applicazione desktop GeoRuggine.app in versione release | Test funzionali end-to-end |
| **iOS** | Simulatore iPhone 17, iOS 27.2, Xcode 27.2 | Test funzionali end-to-end su build di sviluppo |
| **Linux** | Runner GitHub Actions Ubuntu 22.04 | Verifiche di compilazione |

Sono state inoltre eseguite verifiche automatiche di compilazione tramite GitHub Actions su **Windows, Android, MacOS e Linux**.
 
## 2. Verifiche funzionali manuali

I test funzionali sono stati effettuati su **Windows, Android, MacOS e iOS**, utilizzando build desktop release e applicazioni mobili eseguite su emulatore o simulatore.

Gli scenari sono raggruppati per area funzionale.

### 2.1 Avvio e autenticazione

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T01 | Compilazione e avvio dell'applicazione | Windows, Android, MacOS, iOS | Superato |
| T02 | Autenticazione con credenziali DRIVER | Windows, Android, MacOS, iOS | Superato |
| T03 | Autenticazione con credenziali ADMIN | Windows, Android, MacOS, iOS | Superato |
| T04 | Accesso alla dashboard corrispondente al ruolo | Windows, Android, MacOS, iOS | Superato |
| T05 | Registrazione di un nuovo account DRIVER | Windows, Android, MacOS, iOS | Superato |
| T06 | Rifiuto di credenziali di autenticazione errate | Windows, Android, MacOS, iOS | Superato |
| T07 | Logout e successiva autenticazione | Windows, Android, MacOS, iOS | Superato |
| T08 | Separazione delle funzionalità DRIVER e ADMIN nell'interfaccia | Windows, Android, MacOS, iOS | Superato |
| T09 | Creazione di un account ADMIN tramite provisioning del server | Windows, MacOS, iOS | Superato |

### 2.2 Tracking e gestione dei viaggi

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T10 | Avvio di un nuovo viaggio tramite StartTrip | Windows, Android, MacOS, iOS | Superato |
| T11 | Passaggio allo stato MOVING durante il tracking | Windows, Android, MacOS, iOS | Superato |
| T12 | Generazione periodica delle coordinate GPS simulate tramite RandomWalker | Windows, Android, MacOS, iOS | Superato |
| T13 | Visualizzazione delle posizioni e della traiettoria del viaggio | Windows, Android, MacOS, iOS | Superato |
| T14 | Terminazione del viaggio tramite EndTrip | Windows, Android, MacOS, iOS | Superato |
| T15 | Arresto del tracking e aggiornamento dello stato dopo EndTrip | Windows, Android, MacOS, iOS | Superato |
| T16 | Transizione automatica MOVING → STOPPED dopo 180 secondi senza movimento | Windows, Android | Superato |
| T17 | Ripresa del movimento con transizione STOPPED → MOVING | Windows, Android | Superato |
| T18 | Recupero di un viaggio attivo dopo la chiusura e riapertura del client | Windows, Android, MacOS, iOS | Superato |
| T19 | Ripresa automatica della generazione delle posizioni dopo il recupero del viaggio | Windows, Android, MacOS, iOS | Superato |
| T20 | Aggiornamento dei pulsanti e dello stato della dashboard in base al viaggio | Windows, Android, MacOS, iOS | Superato |


### 2.3 Statistiche e storico dei viaggi

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T21 | Consultazione delle statistiche personali DRIVER | Windows, Android, MacOS, iOS | Superato |
| T22 | Visualizzazione della distanza totale e della velocità media | Windows, Android, MacOS, iOS | Superato |
| T23 | Visualizzazione dei tempi di movimento e pausa | Windows, Android, MacOS, iOS | Superato |
| T24 | Aggiornamento delle statistiche durante il tracking | Windows, Android, MacOS, iOS | Superato |
| T25 | Aggiornamento delle statistiche dopo la terminazione del viaggio | Windows, Android, MacOS, iOS | Superato |
| T26 | Aggiornamento in tempo reale delle statistiche ADMIN tramite gRPC | Android DRIVER → Windows ADMIN | Superato |
| T27 | Consultazione dello storico dei viaggi conclusi | Windows, Android, MacOS, iOS | Superato |
| T28 | Visualizzazione dei dettagli e delle posizioni di un viaggio concluso | Windows, Android, MacOS, iOS | Superato |
| T29 | Consultazione della traiettoria di un viaggio precedentemente registrato | Windows, Android, MacOS, iOS | Superato |
| T30 | Persistenza dei dati storici dopo logout e nuova autenticazione | Windows, Android, MacOS, iOS | Superato |

### 2.4 Messaggistica DRIVER e ADMIN

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T31 | Invio di un messaggio da DRIVER ad ADMIN | Windows, Android, MacOS, iOS | Superato |
| T32 | Visualizzazione e recupero dei messaggi nella cronologia | Windows, Android, MacOS, iOS | Superato |
| T33 | Invio di un messaggio diretto da ADMIN a DRIVER | Windows, Android, MacOS, iOS | Superato |
| T34 | Ricezione o recupero del messaggio diretto da parte del DRIVER | Windows, Android, MacOS, iOS | Superato |
| T35 | Invio di un messaggio broadcast da ADMIN | Windows, Android, MacOS, iOS | Superato |
| T36 | Ricezione o recupero di un messaggio broadcast sul client DRIVER | Windows, Android, MacOS, iOS | Superato |
| T37 | Verifica del broadcast su due account DRIVER distinti | Windows, Android, MacOS | Superato |
| T38 | Persistenza della cronologia dopo logout e nuova autenticazione | Windows, Android, MacOS, iOS | Superato |
| T39 | Persistenza della cronologia dopo chiusura e riavvio dell'applicazione | Windows, Android, MacOS, iOS | Superato |
| T40 | Scambio bidirezionale di messaggi tra due client contemporaneamente attivi | Windows ↔ Android | Superato |

**Osservazioni** 

* La comunicazione tra due client contemporaneamente connessi è stata verificata nella configurazione Windows/Android.

* Su MacOS e iOS sono stati verificati invio, recupero e persistenza dei messaggi tramite accessi successivi ai diversi account.

### 2.5 Funzionalità amministrative

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T41 | Accesso alla dashboard ADMIN | Windows, Android, MacOS, iOS | Superato |
| T42 | Recupero e visualizzazione dell'elenco dei conducenti | Windows, Android, MacOS, iOS | Superato |
| T43 | Aggiornamento dell'elenco dopo la registrazione di un nuovo DRIVER in real-time | Windows | Superato |
| T44 | Selezione di un conducente e consultazione delle relative statistiche | Windows, Android, MacOS, iOS | Superato |
| T45 | Cambio del conducente selezionato e aggiornamento dei dati visualizzati | Windows, Android, MacOS, iOS | Superato |
| T46 | Corretta visualizzazione di statistiche nulle per un account senza viaggi |  Windows, Android, MacOS, iOS | Superato |
| T47 | Consultazione delle statistiche per intervalli DAY, WEEK e MONTH | Windows, Android, MacOS, iOS | Superato |
| T48 | Coerenza tra statistiche consultate dal DRIVER e dall'ADMIN | Windows, Android, MacOS, iOS | Superato |
| T49 | Invio di messaggi diretti e broadcast dalla dashboard amministrativa | Windows, Android, MacOS, iOS | Superato |

### 2.6 Persistenza locale, modalità offline e riconnessione

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T50 | Consultazione offline di storico e traiettorie già sincronizzati | Windows, Android | Superato |
| T51 | Isolamento dei dati locali tra account differenti | Client nelle prove Windows/Android | Superato |
| T52 | Persistenza dei dati della cache locale | Client nelle prove Windows/Android, MacOS | Superato |
| T53 | Riconnessione dopo indisponibilità o riavvio del server | Windows, Android | Superato |
| T54 | Recupero delle informazioni persistenti dopo riavvio del client | Windows, Android, MacOS, iOS | Superato |

La modalità offline permette di consultare soltanto i dati precedentemente sincronizzati. Non consente di inviare nuove RPC quando il server non è raggiungibile.

### 2.7 Monitoraggio del server

| ID | Scenario | Piattaforma | Esito |
|---|---|---|---|
| T55 | Registrazione periodica del tempo CPU del processo nel file `cpu_usage.log` | Server Rust | Superato |

Il monitoraggio viene eseguito a intervalli di circa 120 secondi. Il tempo CPU registrato non equivale necessariamente alla percentuale di utilizzo complessivo della CPU.

## 3. Test automatici Rust
Dalla cartella `G28/georuggine/`:

```bash
cargo test --workspace
cargo check --workspace
```


L'ultima esecuzione comunicata di `cargo test --workspace` ha riportato **54 test superati, 0 falliti e 0 ignorati**.

| ID | Gruppo di test | Numero | Piattaforma / Componente | Esito |
|---|---|---:|---|---|
| A01 | RandomWalker | 4 | Client Rust | Superato |
| A02 | Macchina a stati | 20 | Server Rust | Superato |
| A03 | Dominio statistiche | 10 | Server Rust | Superato |
| A04 | Durata e riconoscimento pause | 5 | Server Rust | Superato |
| A05 | Distanze ai confini temporali | 4 | Server Rust | Superato |
| A06 | Autorizzazioni controller gRPC | 8 | Server Rust | Superato |
| A07 | Canale Tokio broadcast | 3 | Server Rust | Superato |
| **Totale** | | **54** | **Workspace Rust** | **54 superati, 0 falliti** |

I test di autorizzazione verificano il comportamento dei controller con token DRIVER, token assente o non valido.
I test sul broadcast verificano la gestione di subscriber Tokio multipli e subscriber in ritardo.

Questi controlli non equivalgono a test end-to-end di tutte le connessioni mobili.

## 4. Conclusioni

Le verifiche effettuate mostrano il corretto funzionamento dei principali flussi di GeoRuggine negli ambienti testati.

Sono stati eseguiti:

- **54 test automatici Rust**, tutti superati nell'ultima esecuzione comunicata.
- **Test funzionali end-to-end Windows/Android** 
- **Test funzionali end-to-end MacOS** 
- **Test funzionali end-to-end iOS** 

Le prove coprono autenticazione, tracking simulato, recupero e terminazione dei viaggi, statistiche, storico, messaggistica e principali funzionalità amministrative.
