# GeoRuggine — User Manual 

<div align="center">

**G28 · API Programming · User Guide**

</div>



### 1. Introduzione

**GeoRuggine** è un'applicazione client/server per il monitoraggio di viaggi mediante **posizioni geografiche simulate**, la consultazione delle statistiche e la comunicazione tra conducenti e amministrazione.

L'applicazione prevede due ruoli:

| Ruolo | Operazioni principali |
|---|---|
|  **DRIVER** | Registrazione e login, avvio e termine di viaggi, simulazione delle posizioni, statistiche personali, storico e traiettorie, invio e ricezione messaggi |
|  **ADMIN** | Login amministrativo, elenco conducenti, statistiche dei conducenti, ricezione messaggi, invio diretto e broadcast |

Le coordinate sono generate dal **RandomWalker**: non rappresentano i movimenti reali del telefono o del computer. Le funzioni che inviano o aggiornano dati richiedono che il server sia raggiungibile; alcune informazioni già sincronizzate possono essere consultate offline.


###  2. Login e registrazione

#### 2.1 Accedere

1. Aprire GeoRuggine sul dispositivo.
2. Inserire **username** e **password** nella schermata di accesso.
3. Confermare il login. La dashboard visualizzata dipende dal ruolo dell'account: DRIVER o ADMIN.

![GeoRuggine — schermata di login](./georuggine/documentation/images/screenshots/01-login.png)

Se l'accesso non riesce, controllare le credenziali e la disponibilità della connessione al server. La disponibilità di dati in cache non garantisce che sia possibile effettuare un nuovo login quando il server non è raggiungibile.

#### 2.2 Creare un account DRIVER

1. Dalla schermata di accesso selezionare la funzione di **registrazione**.
2. Inserire **username**, **password** e **conferma password**.
3. Confermare la registrazione e accedere con le nuove credenziali.

![GeoRuggine — registrazione conducente](./georuggine/documentation/images/screenshots/02-register.png)

Gli account **ADMIN non vengono creati tramite la registrazione pubblica**: vengono predisposti con una procedura amministrativa descritta nel README principale.

### 3. Navigazione e indicatore di connessione

Dopo il login è disponibile la navigazione verso le sezioni del ruolo corrente. Il DRIVER può accedere alla **Dashboard**, a **Viaggi** e a **Messaggi**; l'ADMIN dispone della propria dashboard e della sezione messaggi. Il comando di **logout** consente di terminare la sessione.

![GeoRuggine — navigazione desktop](./georuggine/documentation/images/screenshots/03-navigation-desktop.png)

Su Android e sugli schermi piccoli, la disposizione della navigazione si adatta allo spazio disponibile. Le funzioni continuano a dipendere dal ruolo, non dalla piattaforma.

![GeoRuggine — navigazione mobile](./georuggine/documentation/images/screenshots/04-navigation-mobile.png)

L'indicatore di connessione segnala se il server è raggiungibile. **Offline** significa che le operazioni remote potrebbero non essere disponibili; non implica necessariamente che tutta la cache locale sia vuota.

### 4. Funzioni DRIVER

#### 4.1 Avviare un viaggio

1. Accedere con un account DRIVER.
2. Aprire la **Dashboard conducente** e individuare la sezione dedicata al viaggio corrente.
3. Se non è presente un viaggio aperto, scegliere **Avvia viaggio**.
4. Verificare che l'interfaccia mostri il viaggio come attivo.

![GeoRuggine — dashboard DRIVER prima dell'avvio](./georuggine/documentation/images/screenshots/05-driver-dashboard.png)

#### 4.2 Monitoraggio e posizioni simulate

Durante il viaggio il client produce coordinate tramite RandomWalker e, quando è online, le invia al server **circa ogni 30 secondi**. L'interfaccia può mostrare lo stato del viaggio e gli indicatori disponibili. Le posizioni non provengono dal GPS fisico.

![GeoRuggine — viaggio attivo e tracking](./georuggine/documentation/images/screenshots/06-active-trip.png)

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

![GeoRuggine — elenco dei viaggi](./georuggine/documentation/images/screenshots/07-trip-history.png)

![GeoRuggine — dettaglio e traiettoria](./georuggine/documentation/images/screenshots/08-trip-details.png)

La traiettoria è composta dalle posizioni simulate effettivamente salvate. Può contenere pochi punti o essere vuota se il viaggio non ha prodotto coordinate memorizzate.

#### 4.6 Consultare le statistiche

Nella dashboard o nel pannello statistiche disponibile, selezionare **giorno**, **settimana** o **mese**. Vengono visualizzate, secondo i dati disponibili:

- **Distanza percorsa**, in chilometri.
- **Velocità media**, in km/h.
- **Tempo di movimento**, in secondi o nella rappresentazione dell'interfaccia.
- **Tempo di pausa**, calcolato a partire dagli stati registrati.
- **Traiettoria**, se rappresentata nel pannello corrente.

![GeoRuggine — statistiche DRIVER](./georuggine/documentation/images/screenshots/09-driver-stats.png)

Quando il server è disponibile, il pannello può aggiornarsi in risposta alle notifiche gRPC di nuove posizioni, transizioni di stato o fine viaggio. Selezionare un intervallo differente cambia il periodo di aggregazione, non modifica i viaggi registrati.

### 5. Messaggistica DRIVER

1. Aprire **Messaggi** dalla navigazione.
2. Leggere i messaggi ricevuti dall'amministrazione, sia **diretti** sia **broadcast**.
3. Inserire il testo nel campo di composizione e premere **Invia** per scrivere all'amministrazione.
4. Attendere la conferma dell'operazione.

![GeoRuggine — messaggi DRIVER](./georuggine/documentation/images/screenshots/10-driver-messages.png)

I messaggi vengono gestiti dal server e possono essere notificati in tempo reale. Se la connessione è assente, l'invio non può essere completato; la disponibilità della cronologia dipende dai dati già presenti nella cache locale.

### 6. Funzioni ADMIN

#### 6.1 Dashboard e selezione del conducente

1. Accedere con un account ADMIN già predisposto.
2. Nella dashboard consultare l'elenco dei conducenti.
3. Selezionare un conducente e richiederne le statistiche.
4. Se disponibili, cambiare l'intervallo temporale per consultare giorno, settimana o mese.

![GeoRuggine — dashboard ADMIN](./georuggine/documentation/images/screenshots/11-admin-dashboard.png)

![GeoRuggine — statistiche conducente selezionato](./georuggine/documentation/images/screenshots/12-admin-driver-stats.png)

L'elenco dei conducenti viene aggiornato periodicamente quando il server è raggiungibile. Le statistiche riguardano il conducente selezionato, non l'account ADMIN.

#### 6.2 Messaggi ricevuti e conversazioni dirette

1. Aprire la sezione **Messaggi** dell'ADMIN.
2. Consultare la cronologia disponibile e i messaggi inviati dai DRIVER.
3. Selezionare il conducente destinatario di una risposta diretta.
4. Comporre il messaggio e premere **Invia**.

![GeoRuggine — messaggistica diretta ADMIN](./georuggine/documentation/images/screenshots/13-admin-direct-messages.png)

Se nell'interfaccia è disponibile **Archivio generale**, utilizzarlo per leggere le comunicazioni indirizzate all'amministrazione.

#### 6.3 Invio broadcast

1. Nella sezione messaggi dell'ADMIN scegliere la modalità **Broadcast**.
2. Scrivere il messaggio destinato ai conducenti.
3. Confermare l'invio.

![GeoRuggine — invio broadcast ADMIN](./georuggine/documentation/images/screenshots/14-admin-broadcast.png)

Il broadcast è una comunicazione inviata ai destinatari previsti dal sistema; non richiede di selezionare un conducente singolo. La consegna immediata dipende dalla connessione dei destinatari e dal servizio di messaggistica.

### 7. Offline, cache e riconnessione

GeoRuggine utilizza **Sled**, una base dati locale che conserva informazioni e sessioni già sincronizzate. In particolare, lo storico dei viaggi e le traiettorie precedentemente scaricate possono essere consultati offline sul client DRIVER, per l'account al quale appartengono.

![GeoRuggine — indicatore offline o riconnessione](./georuggine/documentation/images/screenshots/15-offline-connection.png)

**Cosa è possibile fare offline:** consultare le informazioni effettivamente presenti nella cache, quando l'interfaccia le rende disponibili. **Cosa richiede connessione:** avviare operazioni che comunicano con il server, inviare nuovi messaggi e ottenere dati aggiornati non ancora sincronizzati.

Quando la connessione ritorna, il client tenta la riconnessione e aggiorna i dati. Per verificare il comportamento offline, è utile entrare prima online, sincronizzare uno storico e **solo dopo** scollegare la rete o fermare il server.

### 8. Logout e cambio account

Selezionare **Logout**. Per usare un account diverso, tornare alla schermata iniziale e inserire le relative credenziali. Lo storico in cache è organizzato per account: non deve essere interpretato come condiviso tra diversi DRIVER.

### 9. Risoluzione di eventuali problemi

| Problema | Controlli consigliati |
|---|---|
| Login non riuscito | Verificare username e password |
| Viaggio non avviabile | Controllare connessione e presenza di un viaggio già attivo |
| Viaggio non ripreso | Verificare la riconnessione e l'istanza autorizzata all'invio delle posizioni |
| Storico mancante | Usare l'account corretto e attendere una prima sincronizzazione online |
| Statistiche non aggiornate | Controllare periodo selezionato, connessione e nuove posizioni inviate |
| Messaggio non inviato | Verificare connessione |



### 10. Screenshot e documentazione correlata

Gli screenshot di questa guida non sono illustrazioni generiche: vanno acquisiti dall'app **GeoRuggine**, preferibilmente con dati di prova anonimi, e salvati in `./georuggine/documentation/images/screenshots/` con i nomi già indicati nelle immagini.

**Documenti:** [README principale](../../README.md) · [Developer Manual](DeveloperManual.md) · [gRPC Protocol Guide](../proto/README.md) · [Testing Report](Testing.md).