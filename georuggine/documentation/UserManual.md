# GeoRuggine — User Manual 🇮🇹 / 🇬🇧

<div align="center">

**G28 · API Programming · User Guide**

[🇮🇹 Leggi in italiano](#italiano) · [🇬🇧 Read in English](#english) · [📸 Screenshot guide](ScreenshotGuide.md)

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-FFC131?style=for-the-badge&logo=tauri&logoColor=black)
![React](https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB)
![gRPC](https://img.shields.io/badge/gRPC-244c5a?style=for-the-badge)

</div>

> **Screenshot status:** the image paths below are ready, but the real screenshots must be added to `documentation/screenshots/`. See the [complete capture checklist](ScreenshotGuide.md). Do not use screenshots of the older **Ruggine** application: its group-chat interface is not part of GeoRuggine.

---

<a id="italiano"></a>
## 🇮🇹 ITALIANO

### 📖 1. Introduzione

**GeoRuggine** è un'applicazione client/server per il monitoraggio di viaggi mediante **posizioni geografiche simulate**, la consultazione delle statistiche e la comunicazione tra conducenti e amministrazione.

L'applicazione prevede due ruoli:

| Ruolo | Operazioni principali |
|---|---|
| 🚗 **DRIVER** | Registrazione e login, avvio e termine di viaggi, simulazione delle posizioni, statistiche personali, storico e traiettorie, invio e ricezione messaggi |
| 🛡️ **ADMIN** | Login amministrativo, elenco conducenti, statistiche dei conducenti, ricezione messaggi, invio diretto e broadcast |

Le coordinate sono generate dal **RandomWalker**: non rappresentano i movimenti reali del telefono o del computer. Le funzioni che inviano o aggiornano dati richiedono che il server sia raggiungibile; alcune informazioni già sincronizzate possono essere consultate offline.

**Per installazione e avvio:** [README principale](../../README.md). **Per la verifica delle funzionalità:** [Testing Report](Testing.md). **Per l'architettura:** [Developer Manual](DeveloperManual.md).

### 🔐 2. Login e registrazione

#### 2.1 Accedere

1. Aprire GeoRuggine sul dispositivo.
2. Inserire **username** e **password** nella schermata di accesso.
3. Confermare il login. La dashboard visualizzata dipende dal ruolo dell'account: DRIVER o ADMIN.

![GeoRuggine — schermata di login](screenshots/01-login.png)

Se l'accesso non riesce, controllare le credenziali e la disponibilità della connessione al server. La disponibilità di dati in cache non garantisce che sia possibile effettuare un nuovo login quando il server non è raggiungibile.

#### 2.2 Creare un account DRIVER

1. Dalla schermata di accesso selezionare la funzione di **registrazione**.
2. Inserire **username**, **password** e **conferma password**.
3. Confermare la registrazione e accedere con le nuove credenziali.

![GeoRuggine — registrazione conducente](screenshots/02-register.png)

Gli account **ADMIN non vengono creati tramite la registrazione pubblica**: vengono predisposti con una procedura amministrativa descritta nel README principale.

### 🧭 3. Navigazione e indicatore di connessione

Dopo il login è disponibile la navigazione verso le sezioni del ruolo corrente. Il DRIVER può accedere alla **Dashboard**, a **Viaggi** e a **Messaggi**; l'ADMIN dispone della propria dashboard e della sezione messaggi. Il comando di **logout** consente di terminare la sessione.

![GeoRuggine — navigazione desktop](screenshots/03-navigation-desktop.png)

Su Android e sugli schermi piccoli, la disposizione della navigazione si adatta allo spazio disponibile. Le funzioni continuano a dipendere dal ruolo, non dalla piattaforma.

![GeoRuggine — navigazione mobile](screenshots/04-navigation-mobile.png)

L'indicatore di connessione segnala se il server è raggiungibile. **Offline** significa che le operazioni remote potrebbero non essere disponibili; non implica necessariamente che tutta la cache locale sia vuota.

### 🚗 4. Funzioni DRIVER

#### 4.1 Avviare un viaggio

1. Accedere con un account DRIVER.
2. Aprire la **Dashboard conducente** e individuare la sezione dedicata al viaggio corrente.
3. Se non è presente un viaggio aperto, scegliere **Avvia viaggio**.
4. Verificare che l'interfaccia mostri il viaggio come attivo.

![GeoRuggine — dashboard DRIVER prima dell'avvio](screenshots/05-driver-dashboard.png)

#### 4.2 Monitoraggio e posizioni simulate

Durante il viaggio il client produce coordinate tramite RandomWalker e, quando è online, le invia al server **circa ogni 30 secondi**. L'interfaccia può mostrare lo stato del viaggio e gli indicatori disponibili. Le posizioni non provengono dal GPS fisico.

![GeoRuggine — viaggio attivo e tracking](screenshots/06-active-trip.png)

Il server distingue tre stati:

| Stato | Significato |
|---|---|
| `MOVING` | Sono rilevati spostamenti nelle posizioni simulate |
| `STOPPED` | È riconosciuto un periodo di immobilità, dopo la soglia prevista dalla logica server (180 secondi) |
| `DISCONNECTED` | Non sono disponibili aggiornamenti recenti entro il timeout configurato |

Il riconoscimento di una sosta e la durata delle pause sono determinati sul server: non bisogna confondere una disconnessione con una pausa volontaria.

#### 4.3 Riprendere un viaggio già attivo

Se il client viene chiuso o perde temporaneamente la connessione, all'apertura successiva può **recuperare le informazioni del viaggio attivo** dal server. La possibilità di proseguire l'invio delle coordinate dipende dalle verifiche sull'istanza client autorizzata al tracking. Non avviare un secondo viaggio solo perché la schermata sta ancora caricando.

#### 4.4 Terminare un viaggio

1. Dalla dashboard con viaggio attivo selezionare **Termina viaggio**.
2. Attendere l'esito della richiesta al server.
3. Aprire la sezione **Viaggi** per consultare lo storico dopo la sincronizzazione.

Non chiudere forzatamente l'applicazione durante la terminazione o l'aggiornamento dei dati, quando è possibile attendere l'esito.

#### 4.5 Consultare storico e dettagli

1. Aprire **Viaggi**.
2. Consultare l'elenco dei viaggi conclusi associati al proprio account.
3. Selezionare un viaggio per esaminare inizio, fine, durata e dati disponibili.
4. Aprire o esaminare la relativa **traiettoria**.

![GeoRuggine — elenco dei viaggi](screenshots/07-trip-history.png)

![GeoRuggine — dettaglio e traiettoria](screenshots/08-trip-details.png)

La traiettoria è composta dalle posizioni simulate effettivamente salvate. Può contenere pochi punti o essere vuota se il viaggio non ha prodotto coordinate memorizzate.

#### 4.6 Consultare le statistiche

Nella dashboard o nel pannello statistiche disponibile, selezionare **giorno**, **settimana** o **mese**. Vengono visualizzate, secondo i dati disponibili:

- **Distanza percorsa**, in chilometri.
- **Velocità media**, in km/h.
- **Tempo di movimento**, in secondi o nella rappresentazione dell'interfaccia.
- **Tempo di pausa**, calcolato a partire dagli stati registrati.
- **Traiettoria**, se rappresentata nel pannello corrente.

![GeoRuggine — statistiche DRIVER](screenshots/09-driver-stats.png)

Quando il server è disponibile, il pannello può aggiornarsi in risposta alle notifiche gRPC di nuove posizioni, transizioni di stato o fine viaggio. Selezionare un intervallo differente cambia il periodo di aggregazione, non modifica i viaggi registrati.

### 💬 5. Messaggistica DRIVER

1. Aprire **Messaggi** dalla navigazione.
2. Leggere i messaggi ricevuti dall'amministrazione, sia **diretti** sia **broadcast**.
3. Inserire il testo nel campo di composizione e premere **Invia** per scrivere all'amministrazione.
4. Attendere la conferma dell'operazione.

![GeoRuggine — messaggi DRIVER](screenshots/10-driver-messages.png)

I messaggi vengono gestiti dal server e possono essere notificati in tempo reale. Se la connessione è assente, l'invio non può essere completato; la disponibilità della cronologia dipende dai dati già presenti nella cache locale.

### 🛡️ 6. Funzioni ADMIN

#### 6.1 Dashboard e selezione del conducente

1. Accedere con un account ADMIN già predisposto.
2. Nella dashboard consultare l'elenco dei conducenti.
3. Selezionare un conducente e richiederne le statistiche.
4. Se disponibili, cambiare l'intervallo temporale per consultare giorno, settimana o mese.

![GeoRuggine — dashboard ADMIN](screenshots/11-admin-dashboard.png)

![GeoRuggine — statistiche conducente selezionato](screenshots/12-admin-driver-stats.png)

L'elenco dei conducenti viene aggiornato periodicamente quando il server è raggiungibile. Le statistiche riguardano il conducente selezionato, non l'account ADMIN.

#### 6.2 Messaggi ricevuti e conversazioni dirette

1. Aprire la sezione **Messaggi** dell'ADMIN.
2. Consultare la cronologia disponibile e i messaggi inviati dai DRIVER.
3. Selezionare il conducente destinatario di una risposta diretta.
4. Comporre il messaggio e premere **Invia**.

![GeoRuggine — messaggistica diretta ADMIN](screenshots/13-admin-direct-messages.png)

Se nell'interfaccia è disponibile **Archivio generale**, utilizzarlo per leggere le comunicazioni indirizzate all'amministrazione.

#### 6.3 Invio broadcast

1. Nella sezione messaggi dell'ADMIN scegliere la modalità **Broadcast**.
2. Scrivere il messaggio destinato ai conducenti.
3. Confermare l'invio.

![GeoRuggine — invio broadcast ADMIN](screenshots/14-admin-broadcast.png)

Il broadcast è una comunicazione inviata ai destinatari previsti dal sistema; non richiede di selezionare un conducente singolo. La consegna immediata dipende dalla connessione dei destinatari e dal servizio di messaggistica.

### 📶 7. Offline, cache e riconnessione

GeoRuggine utilizza **Sled**, una base dati locale che conserva informazioni e sessioni già sincronizzate. In particolare, lo storico dei viaggi e le traiettorie precedentemente scaricate possono essere consultati offline sul client DRIVER, per l'account al quale appartengono.

![GeoRuggine — indicatore offline o riconnessione](screenshots/15-offline-connection.png)

**Cosa è possibile fare offline:** consultare le informazioni effettivamente presenti nella cache, quando l'interfaccia le rende disponibili. **Cosa richiede connessione:** avviare operazioni che comunicano con il server, inviare nuovi messaggi e ottenere dati aggiornati non ancora sincronizzati.

Quando la connessione ritorna, il client tenta la riconnessione e aggiorna i dati. Per verificare il comportamento offline, è utile entrare prima online, sincronizzare uno storico e **solo dopo** scollegare la rete o fermare il server.

### 🚪 8. Logout e cambio account

Selezionare **Logout**. Per usare un account diverso, tornare alla schermata iniziale e inserire le relative credenziali. Lo storico in cache è organizzato per account: non deve essere interpretato come condiviso tra diversi DRIVER.

### 🛠️ 9. Risoluzione dei problemi

| Problema | Controlli consigliati |
|---|---|
| Login non riuscito | Verificare username, password e raggiungibilità del server |
| Viaggio non avviabile | Controllare connessione e presenza di un viaggio già attivo |
| Viaggio non ripreso | Verificare la riconnessione e l'istanza autorizzata all'invio delle posizioni |
| Storico mancante | Usare l'account corretto e attendere una prima sincronizzazione online |
| Statistiche non aggiornate | Controllare periodo selezionato, connessione e nuove posizioni inviate |
| Messaggio non inviato | Verificare connessione e disponibilità del server |
| Android non raggiunge il server sul PC | Nell'emulatore Android Studio l'host è generalmente `10.0.2.2`, non `localhost`; controllare anche la porta gRPC e il firewall |

### 📱 10. Piattaforme e limiti delle verifiche

| Piattaforma | Evidenza disponibile |
|---|---|
| **Windows** | Applicazione desktop e prove funzionali eseguite |
| **Android** | App eseguita su emulatore e utilizzata nei test |
| **macOS** | Compilazione CI e avvio dell'app su Mac da parte del gruppo |
| **iOS** | Avvio dell'app eseguito dal gruppo; non è documentato se su simulatore o dispositivo fisico |
| **Linux** | Compilazione tramite GitHub Actions; esecuzione grafica non documentata |

Le istruzioni si applicano alle funzionalità disponibili per il ruolo, ma non implicano che ogni singolo scenario sia stato testato su ciascuna piattaforma.

### 📸 11. Screenshot e documentazione correlata

Gli screenshot di questa guida non sono illustrazioni generiche: vanno acquisiti dall'app **GeoRuggine**, preferibilmente con dati di prova anonimi, e salvati in `georuggine/documentation/screenshots/` con i nomi già indicati nelle immagini. Per una lista precisa di cosa fotografare, aprire la [Screenshot Guide](ScreenshotGuide.md).

**Documenti:** [README principale](../../README.md) · [Developer Manual](DeveloperManual.md) · [gRPC Protocol Guide](../proto/README.md) · [Testing Report](Testing.md).

[⬆️ Torna all'inizio](#georuggine--user-manual--)

---

<a id="english"></a>
## 🇬🇧 ENGLISH

### 📖 1. Introduction

**GeoRuggine** is a client–server application for tracking trips using **simulated geographic positions**, reviewing movement statistics, and exchanging messages between drivers and administrators.

There are two account roles:

| Role | Main features |
|---|---|
| 🚗 **DRIVER** | Sign up and log in, start and end trips, simulate positions, view personal statistics, trip history and trajectories, send and receive messages |
| 🛡️ **ADMIN** | Log in, list drivers, view driver-specific statistics, read messages, send direct and broadcast messages |

Positions are generated by **RandomWalker**: they do not represent the device's real-world location. Actions that require the server work only when it is reachable. Some previously synchronized data can remain available offline.

**Installation and startup:** [Main README](../../README.md). **Tests and limitations:** [Testing Report](Testing.md). **Architecture:** [Developer Manual](DeveloperManual.md).

### 🔐 2. Login and registration

#### 2.1 Log in

1. Launch GeoRuggine.
2. Enter your **username** and **password** on the login screen.
3. Confirm. GeoRuggine opens the dashboard associated with your role (DRIVER or ADMIN).

![GeoRuggine login screen](screenshots/01-login.png)

If login fails, check your credentials and server availability. Having some locally cached data does not guarantee that a new online login can be completed while the server is unreachable.

#### 2.2 Register a DRIVER account

1. Open the **registration** option from the login screen.
2. Fill in **username**, **password**, and **password confirmation**.
3. Complete registration and log in using the newly created account.

![GeoRuggine driver registration](screenshots/02-register.png)

**ADMIN accounts cannot be created from the public registration screen**. They are provisioned using the administrative procedure documented in the main README.

### 🧭 3. Navigation and connection status

After logging in, use the navigation available to your role. A DRIVER can access **Dashboard**, **Trips**, and **Messages**. An ADMIN has an administrative dashboard and a messages section. Use **Logout** to leave the current session.

![GeoRuggine desktop navigation](screenshots/03-navigation-desktop.png)

Navigation adapts to the smaller screens of Android and other mobile devices. Available functions depend on the account role, not the operating system.

![GeoRuggine mobile navigation](screenshots/04-navigation-mobile.png)

The connection indicator helps distinguish an online session from a temporary lack of server connectivity. **Offline** does not automatically mean that the local cache is empty.

### 🚗 4. DRIVER features

#### 4.1 Start a trip

1. Sign in as a DRIVER.
2. Open the **Driver Dashboard** and locate the current-trip area.
3. If no trip is active, select **Start Trip** (or the equivalent label shown by the application).
4. Verify that the trip is shown as active.

![GeoRuggine driver dashboard before starting](screenshots/05-driver-dashboard.png)

#### 4.2 Tracking and simulated positions

During an active trip, the client generates coordinates using RandomWalker and, while connected, sends them to the server approximately **every 30 seconds**. These are not GPS readings from the device itself.

![GeoRuggine active trip](screenshots/06-active-trip.png)

The server uses three states:

| State | Meaning |
|---|---|
| `MOVING` | Movement is detected in simulated position updates |
| `STOPPED` | A period of immobility has been recognized after the server's threshold (180 seconds) |
| `DISCONNECTED` | Recent updates are missing beyond the runtime timeout |

The server determines state changes and pause durations. A disconnection should not be interpreted as a deliberate stop.

#### 4.3 Resume an active trip

If the client closes or temporarily loses connectivity, it can **retrieve active-trip information** from the server when opened again. Whether it may continue sending positions depends on checks of the client instance authorized to track that trip. Avoid starting another trip while the current state is still loading.

#### 4.4 End a trip

1. From the active-trip dashboard, select **End Trip** (or the corresponding interface label).
2. Wait for the server operation to complete.
3. Open **Trips** to review the history once synchronized.

Avoid force-closing the app while an end-trip operation or synchronization is in progress when you can wait for the result.

#### 4.5 View trip history and details

1. Open **Trips**.
2. Review the completed trips for your account.
3. Select a trip to inspect its start time, end time, duration, and available information.
4. View the corresponding **trajectory**.

![GeoRuggine trip history](screenshots/07-trip-history.png)

![GeoRuggine trip details and trajectory](screenshots/08-trip-details.png)

A trajectory contains the simulated positions actually saved by the server. It may contain only a few points or be empty if no position samples were stored.

#### 4.6 View statistics

In the dashboard or statistics panel, select **day**, **week**, or **month**. Depending on available data, the panel displays:

- **Total distance** in kilometres.
- **Average speed** in km/h.
- **Movement duration**.
- **Pause duration**.
- **Trajectory**, where supported by the current view.

![GeoRuggine driver statistics](screenshots/09-driver-stats.png)

When the server is available, the panel can refresh following gRPC notifications about positions, state changes, and trip completion. Switching time ranges changes the aggregation period; it does not alter the stored trips.

### 💬 5. DRIVER messages

1. Open **Messages**.
2. Read messages received from the administration, including **direct** and **broadcast** messages.
3. Enter your message and select **Send** to contact the administration.
4. Wait for the send operation to complete.

![GeoRuggine driver messages](screenshots/10-driver-messages.png)

Messages are stored server-side and new ones may be delivered through a real-time stream. Sending requires connectivity; previous messages are available offline only if they were already cached locally.

### 🛡️ 6. ADMIN features

#### 6.1 Dashboard and driver selection

1. Sign in with a provisioned ADMIN account.
2. Open the administrative dashboard and find the driver list.
3. Select a driver and request their statistics.
4. Change the time range to day, week, or month where the interface offers that option.

![GeoRuggine administrator dashboard](screenshots/11-admin-dashboard.png)

![GeoRuggine selected driver statistics](screenshots/12-admin-driver-stats.png)

The driver list is periodically updated while the server is reachable. Statistics shown belong to the selected driver, not the ADMIN account.

#### 6.2 Received and direct messages

1. Open the ADMIN **Messages** view.
2. Review incoming DRIVER messages and the available history.
3. Select a driver to send a direct reply.
4. Compose the message and select **Send**.

![GeoRuggine administrator direct messages](screenshots/13-admin-direct-messages.png)

If the UI includes a **General Archive**, use it to review communications addressed to the administration.

#### 6.3 Broadcast messages

1. In ADMIN **Messages**, switch to **Broadcast** mode.
2. Write a message addressed to drivers.
3. Confirm sending.

![GeoRuggine administrator broadcast](screenshots/14-admin-broadcast.png)

A broadcast reaches the recipients defined by the messaging service and does not require selecting one driver. Immediate delivery depends on recipients' connectivity and the server messaging infrastructure.

### 📶 7. Offline access, cache, and reconnection

GeoRuggine uses **Sled**, a local storage system that preserves previously synchronized session information and cached data. In particular, previously downloaded trip history and trajectories may remain accessible offline on a DRIVER client, for the appropriate account.

![GeoRuggine offline indicator and reconnection](screenshots/15-offline-connection.png)

**Offline:** access to existing cached data may remain available, depending on the screen. **Online required:** server-side actions, sending new messages, and retrieving updated data not yet synchronized.

When connectivity returns, the client attempts to reconnect and refresh its data. To demonstrate offline behavior, first sign in online, let trip history synchronize, and only then disconnect the network or stop the server.

### 🚪 8. Logout and switch accounts

Select **Logout**. To use another account, return to the login screen and enter its credentials. Cached trip history is associated with the relevant account and must not be treated as shared across different DRIVER accounts.

### 🛠️ 9. Troubleshooting

| Issue | What to check |
|---|---|
| Login fails | Username, password, and server reachability |
| Trip does not start | Connection and whether another trip is already active |
| Active trip is not resumed | Reconnection and the client instance authorized for tracking |
| Trip history is missing | Correct account and whether history was previously synchronized |
| Statistics do not refresh | Selected period, connectivity, and incoming position updates |
| Messages cannot be sent | Server connection and availability |
| Android emulator cannot contact PC server | Android Studio emulators generally use `10.0.2.2` for the host, not `localhost`; also verify the gRPC port and firewall |

### 📱 10. Platform verification

| Platform | Available evidence |
|---|---|
| **Windows** | Desktop application launched and functionally tested |
| **Android** | App launched and functionally tested on an emulator |
| **macOS** | CI compilation and application launch on a Mac by a team member |
| **iOS** | App launched by a team member; simulator vs physical device not documented |
| **Linux** | Compiled through GitHub Actions; GUI execution not documented |

These instructions describe features by role, but do not imply every scenario was manually reproduced on all platforms.

### 📸 11. Screenshots and further documentation

All image links in this guide point to actual files expected under `georuggine/documentation/screenshots/`. Capture the **GeoRuggine** interface with anonymized test data and save images under the exact filenames shown in the [Screenshot Guide](ScreenshotGuide.md).

**Documents:** [Main README](../../README.md) · [Developer Manual](DeveloperManual.md) · [gRPC Protocol Guide](../proto/README.md) · [Testing Report](Testing.md).

[⬆️ Back to top](#georuggine--user-manual--)
