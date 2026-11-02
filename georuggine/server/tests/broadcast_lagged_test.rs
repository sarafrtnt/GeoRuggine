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
