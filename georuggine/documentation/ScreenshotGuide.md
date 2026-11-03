# GeoRuggine — Screenshot Guide 📸

[🇮🇹 Italiano](#italiano) · [🇬🇧 English](#english) · [User Manual](UserManual.md)

<a id="italiano"></a>
## 🇮🇹 Quali screenshot acquisire

Salva gli screenshot **esattamente** nella cartella:

```text
G28/
└── georuggine/
    └── documentation/
        ├── UserManual.md
        ├── ScreenshotGuide.md
        └── screenshots/
            ├── 01-login.png
            ├── 02-register.png
            ├── ...
            └── 15-offline-connection.png
```

I link nel `UserManual.md` sono già `screenshots/nomefile.png`: **non scrivere `documentation/screenshots/` dentro i link**, perché il manuale si trova già in `documentation/`.

### Elenco esatto delle immagini

| Nome del file | Cosa deve mostrare | Quando e dove acquisirla |
|---|---|---|
| `01-login.png` | **Login** — Schermata iniziale con campi username/password e pulsante di accesso | Desktop Windows, senza credenziali visibili |
| `02-register.png` | **Registrazione DRIVER** — Modulo con username, password e conferma password | Desktop o Android; oscurare ogni password |
| `03-navigation-desktop.png` | **Navigazione desktop** — Dashboard dopo login, menu laterale/superiore e logout | Windows; catturare il menu completo |
| `04-navigation-mobile.png` | **Navigazione mobile** — Layout Android con le voci di navigazione effettivamente disponibili | Emulatore Android, schermata verticale |
| `05-driver-dashboard.png` | **Dashboard DRIVER prima del viaggio** — Stato iniziale con azione Avvia viaggio | DRIVER, online, senza viaggio attivo |
| `06-active-trip.png` | **Viaggio attivo** — Stato di tracking, eventuale posizione, Termina viaggio | DRIVER, aspettare almeno un aggiornamento di posizione |
| `07-trip-history.png` | **Elenco viaggi** — Elenco con uno o più viaggi conclusi e dati essenziali | DRIVER, dopo almeno un viaggio terminato |
| `08-trip-details.png` | **Dettagli e traiettoria** — Dettaglio di un viaggio con punti/traiettoria visibili | DRIVER, scegliere un viaggio con posizioni salvate |
| `09-driver-stats.png` | **Statistiche DRIVER** — Distanza, velocità media, tempo di movimento/pausa e selettore periodo | DRIVER, scegliere un periodo con dati |
| `10-driver-messages.png` | **Messaggi DRIVER** — Conversazione con almeno un messaggio DRIVER e una risposta/broadcast | DRIVER, dati inventati ma realistici |
| `11-admin-dashboard.png` | **Dashboard ADMIN** — Lista/selettore conducenti e controlli disponibili | Windows ADMIN, almeno un DRIVER creato |
| `12-admin-driver-stats.png` | **Statistiche lato ADMIN** — Statistiche del conducente selezionato, con periodo e dati | ADMIN, selezionare DRIVER con viaggio concluso |
| `13-admin-direct-messages.png` | **Messaggi diretti ADMIN** — Conducente selezionato, cronologia e campo invio diretto | ADMIN, conversazione di prova |
| `14-admin-broadcast.png` | **Broadcast ADMIN** — Modalità broadcast e campo per il messaggio collettivo | ADMIN, non mostrare password/token |
| `15-offline-connection.png` | **Offline e riconnessione** — Indicatore server offline con storico precedentemente sincronizzato visibile | DRIVER, creare cache online prima di fermare server |

### Consigli per le acquisizioni

1. **Non inserire schermate dell'app Ruggine**: GeoRuggine non ha gruppi o inviti alle chat.
2. Usa account demo e messaggi fittizi; non includere JWT, password, dati personali o terminali con segreti.
3. Per lo storico crea almeno un viaggio concluso, con posizioni effettivamente registrate.
4. Preferisci immagini ritagliate sull'app, leggibili e senza porzioni inutili di desktop.
5. Conserva la stessa risoluzione/aspect ratio per schermate dello stesso dispositivo.
6. Per gli screenshot Android usa l'emulatore; per quelli ADMIN è comodo Windows.
7. Non serve produrre due copie per italiano/inglese: **le 15 immagini vengono riutilizzate** nelle due sezioni del manuale.
8. Se hai immagini macOS/iOS, puoi aggiungerle facoltativamente nella cartella e creare una breve sezione aggiuntiva, senza dichiarare test che non sono stati eseguiti.

### Come verificare i file da PowerShell

Dalla cartella `georuggine`:

```powershell
Get-ChildItem .\documentation\screenshots\*.png | Select-Object Name
```

Se il manuale viene visualizzato in GitHub prima di aggiungere le immagini, vedrai icone di immagini mancanti: è normale finché non avrai salvato i `.png` nei percorsi indicati. La cartella vuota non viene registrata da Git, quindi nello ZIP è incluso `screenshots/.gitkeep`.

---

<a id="english"></a>
## 🇬🇧 Screenshot instructions

Save 15 real screenshots of the **GeoRuggine** application under `georuggine/documentation/screenshots/`, with the exact filenames in the table above. The image links inside `UserManual.md` already use relative paths like `screenshots/01-login.png`; the same 15 files are reused in both Italian and English.

Capture login, registration, desktop/mobile navigation, driver dashboard and tracking, trip history and trajectory, personal statistics, driver messaging, admin dashboard and statistics, admin direct messaging and broadcast, and the offline indicator. Use test accounts, conceal secrets, and capture a completed trip with stored positions before taking history screenshots.

For a consistent result, use Windows for the ADMIN views and an Android emulator for the mobile view. Additional macOS/iOS images are optional and should reflect only workflows actually verified on those devices.
