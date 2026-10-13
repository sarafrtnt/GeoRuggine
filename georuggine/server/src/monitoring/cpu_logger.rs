use std::time::Duration;

use cpu_time::ProcessTime;

use tokio::{
    fs::OpenOptions,
    io::AsyncWriteExt,
};

use chrono::Utc;

/*
 * CPU LOGGER
 *
 * Monitora il tempo CPU utilizzato dal processo server.
 * Le misurazioni vengono effettuate ogni 120 secondi.
 */
pub async fn monitor_cpu_time() {

    // Intervallo di monitoraggio: 2 minuti.
    let mut interval = tokio::time::interval(
        Duration::from_secs(120)
    );

    // Il primo tick di Tokio è immediato.
    // Lo consumiamo per iniziare a misurare dal prossimo intervallo.
    interval.tick().await;

    // Memorizza il tempo CPU iniziale del processo.
    let initial_cpu_time = ProcessTime::now();
    let mut previous_cpu_time = initial_cpu_time;

    loop {
        // Attende 120 secondi prima della misurazione.
        interval.tick().await;

        // Legge il tempo CPU cumulativo attuale.
        let current_cpu_time = ProcessTime::now();

        // Calcola il tempo CPU consumato dall'ultima misurazione.
        let cpu_delta = current_cpu_time.duration_since(previous_cpu_time);

        // Aggiorna il riferimento per la misurazione successiva.
        previous_cpu_time = current_cpu_time;

        // Tempo CPU cumulativo dall'inizio del monitoraggio.
        let total_cpu_time =
            current_cpu_time.duration_since(initial_cpu_time);

        // Data e ora della misurazione.
        let timestamp = Utc::now().to_rfc3339();

        // Prepara una riga del file di log.
        let log_entry = format!(
            "[{}] CPU intervallo: {:.6} s | CPU cumulativa: {:.6} s\n",
            timestamp,
            cpu_delta.as_secs_f64(),
            total_cpu_time.as_secs_f64()
        );

        // Apre il file, creandolo se non esiste.
        match OpenOptions::new()
            .create(true)
            .append(true)
            .open("cpu_usage.log")
            .await
        {
            Ok(mut file) => {
                // Scrive la misurazione nel file.
                if let Err(error) = file.write_all(log_entry.as_bytes()).await {
                    eprintln!("Errore scrittura log CPU: {}", error);
                } else {
                    print!("{}", log_entry);
                }
            }

            Err(error) => {
                eprintln!("Errore apertura log CPU: {}", error);
            }
        }
    }
}