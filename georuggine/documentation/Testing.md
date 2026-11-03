# GeoRuggine — Test e verifiche

**Gruppo G28 · API Programming · novembre 2026**

Questo documento distingue i test Rust eseguiti automaticamente, le prove manuali osservate durante lo sviluppo e i limiti delle verifiche. Non è un certificato di copertura completa o di idoneità per la distribuzione pubblica.

## 1. Ambiente delle prove

- Server Rust/Tonic gRPC con PostgreSQL in Docker, porta di sviluppo `50051`.
- Client desktop Windows Tauri release, utilizzato con ruolo ADMIN.
- Client Android APK release x86_64 firmato con debug keystore, installato su emulatore `Medium_Phone_API_37.0` e utilizzato con ruolo DRIVER.
- macOS e iOS: avvio delle applicazioni verificato da Claudia sul Mac; non è disponibile un elenco dettagliato delle prove funzionali svolte su queste piattaforme.
- GitHub Actions: compilazione macOS e Linux riferita dal gruppo; risultati e nomi dei workflow da verificare nella directory aggiornata `.github/workflows/` e nella scheda Actions.

## 2. Test automatici

Eseguire, dalla radice del repository, con eventuali processi `server.exe` chiusi se bloccano la ricompilazione:

```bash
cargo test --workspace
cargo check --workspace
```

**Risultato osservato nell'ultima esecuzione comunicata:** 54 test superati, 0 falliti, 0 ignorati. L'ultima esecuzione di `cargo check --workspace` comunicata è riuscita dopo la correzione dei confini temporali; dopo l'aggiunta dei test broadcast è stata eseguita nuovamente l'intera suite `cargo test --workspace`.

| Gruppo di test | Numero | Esito |
|---|---:|---|
| Client Rust RandomWalker | 4 | Superato |
| Server macchina a stati | 20 | Superato |
| Server dominio statistiche | 10 | Superato |
| Server durata e riconoscimento pause | 5 | Superato |
| Server distanza ai confini temporali | 4 | Superato |
| Controller gRPC: autorizzazioni | 8 | Superato |
| Canale Tokio broadcast | 3 | Superato |
| **Totale** | **54** | **54 superati, 0 falliti** |

I test sulle autorizzazioni esercitano i controller con JWT DRIVER, token assente o non valido; quelli sul broadcast verificano subscriber Tokio multipli e subscriber in ritardo. Non equivalgono a test end-to-end di tutte le connessioni mobili.

## 3. Verifiche manuali svolte

La tabella riflette i riscontri raccolti nelle prove del progetto, senza inventare timestamp o screenshot non disponibili. Per una consegna formale si possono allegare immagini e registrazioni con i rispettivi riferimenti.

| ID | Scenario | Ambiente | Esito documentato |
|---|---|---|---|
| M01 | Avvio client Windows release | Windows | Superato |
| M02 | Avvio APK Android release | Emulatore Android x86_64 | Superato |
| M03 | Login ADMIN, login e registrazione DRIVER; credenziali errate respinte | Windows / Android | Superato |
| M04 | Avvio viaggio, posizioni simulate e termine viaggio | Android / server | Superato |
| M05 | Transizioni MOVING→STOPPED dopo 180 s senza movimento e STOPPED→MOVING | Android / server | Superato |
| M06 | Aggiornamento in tempo reale delle statistiche via gRPC | DRIVER Android → ADMIN Windows | Superato |
| M07 | Messaggi diretti bidirezionali | Windows ↔ Android | Superato |
| M08 | Broadcast ADMIN verso un DRIVER | Windows → Android | Superato, un destinatario |
| M09 | Consultazione offline dello storico e delle traiettorie precedentemente sincronizzati | Android | Superato |
| M10 | Riconnessione dopo indisponibilità/riavvio del server | Windows / Android | Superato |
| M11 | Aggiornamento automatico elenco DRIVER, incluso nuovo account | Windows ADMIN | Superato |
| M12 | Isolamento dati locali per account e persistenza cache | Client | Superato nelle prove svolte |
| M13 | Log CPU server a intervalli di circa 120 s | Server | Superato |
| M14 | Avvio applicazione macOS | Mac di Claudia | Confermato dal gruppo |
| M15 | Avvio applicazione iOS | Ambiente Apple di Claudia | Confermato dal gruppo; dispositivo/simulatore non precisato |
| M16 | Build macOS/Linux via GitHub Actions | CI GitHub | Riferita dal gruppo; verificare le run specifiche |

## 4. Verifiche non completate o da distinguere

- Broadcast verso **due app DRIVER collegate contemporaneamente**: testato con due subscriber Tokio, non end-to-end su due dispositivi.
- Conteggio retroattivo delle pause dopo ultima correzione: test automatici superati, senza una misurazione manuale finale documentata.
- Calcolo delle distanze a cavallo della mezzanotte: test unitari superati; non risulta una prova manuale con orari reali a cavallo del giorno.
- Linux: non risulta un avvio dell'interfaccia, anche se la compilazione CI è stata verificata dal gruppo.
- macOS/iOS: avvio riferito da Claudia, senza dettaglio delle singole funzionalità provate; niente deduzioni sul tipo di dispositivo iOS.
- Distribuzione su store e funzionamento su reti pubbliche/non fidate: fuori dalle verifiche descritte.

## 5. Evidenze e riproducibilità

Per la consegna, se disponibili, allegare screenshot di accesso, DRIVER con viaggio attivo, statistiche ADMIN, messaggi, cache offline, terminale con `cargo test --workspace`, workflow Actions riusciti e, separatamente, build/avvio Apple. Le evidenze devono mostrare dati di prova e non credenziali, token JWT o segreti del file `.env`.

Per riprodurre la demo locale seguire la sezione «Avvio della demo senza ricompilare» del [README](../README.md). Il [manuale utente](UserManual.md) descrive le operazioni dall'interfaccia.
