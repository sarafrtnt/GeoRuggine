use tokio::sync::broadcast;

#[tokio::test]
async fn test_broadcast_lagged() {
    // Creiamo un canale che può contenere solo 2 messaggi.
    let (sender, mut receiver) = broadcast::channel::<String>(2);

    // Inviamo più messaggi senza farli leggere al ricevitore.
    sender.send("Messaggio 1".to_string()).unwrap();
    sender.send("Messaggio 2".to_string()).unwrap();
    sender.send("Messaggio 3".to_string()).unwrap();
    sender.send("Messaggio 4".to_string()).unwrap();

    // Il ricevitore ha perso i primi due messaggi.
    match receiver.recv().await {
        Err(broadcast::error::RecvError::Lagged(n)) => {
            assert_eq!(n, 2);
            println!("Test superato: {} messaggi persi", n);
        }
        other => panic!("Atteso errore Lagged(2), ottenuto: {:?}", other),
    }

    // Dopo l'errore, il ricevitore può leggere i messaggi rimasti.
    assert_eq!(receiver.recv().await.unwrap(), "Messaggio 3");
    assert_eq!(receiver.recv().await.unwrap(), "Messaggio 4");
}

/*
 * Verifica la distribuzione di un broadcast a due destinatari indipendenti.
 * Questo test esercita il canale Tokio utilizzato da MessageService.
 * Non sostituisce un test end-to-end di due client gRPC collegati al server.
 */
#[tokio::test]
async fn test_broadcast_reaches_two_subscribers() {
    let (sender, _) = broadcast::channel::<String>(16);

    // Ogni DRIVER crea una propria sottoscrizione prima dell'invio.
    let mut driver_one = sender.subscribe();
    let mut driver_two = sender.subscribe();

    let content = "Avviso a tutti i conducenti".to_string();
    assert_eq!(sender.send(content.clone()).unwrap(), 2);

    // Entrambi ricevono il medesimo messaggio senza sottrarselo a vicenda.
    assert_eq!(driver_one.recv().await.unwrap(), content);
    assert_eq!(driver_two.recv().await.unwrap(), content);

    // Una seconda notifica raggiunge ancora entrambi i destinatari.
    let second = "Secondo avviso".to_string();
    assert_eq!(sender.send(second.clone()).unwrap(), 2);
    assert_eq!(driver_two.recv().await.unwrap(), second);
    assert_eq!(driver_one.recv().await.unwrap(), second);
}

/*
 * Un destinatario che si iscrive dopo l'invio non riceve retroattivamente
 * i messaggi: l'eventuale storico va recuperato dal database.
 */
#[tokio::test]
async fn test_late_subscriber_receives_only_future_broadcasts() {
    let (sender, _) = broadcast::channel::<String>(16);
    let mut driver_one = sender.subscribe();

    sender.send("Avviso precedente".to_string()).unwrap();
    let mut driver_two = sender.subscribe();
    sender.send("Nuovo avviso".to_string()).unwrap();

    assert_eq!(driver_one.recv().await.unwrap(), "Avviso precedente");
    assert_eq!(driver_one.recv().await.unwrap(), "Nuovo avviso");
    assert_eq!(driver_two.recv().await.unwrap(), "Nuovo avviso");
    assert!(matches!(
        driver_two.try_recv(),
        Err(broadcast::error::TryRecvError::Empty)
    ));
}
