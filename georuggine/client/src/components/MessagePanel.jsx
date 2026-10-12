import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import {
    getMessageHistory,
    sendMessageToServer,
    sendDirectMessage,
    sendBroadcastMessage,
} from "../api/messageApi";

import { useAuth } from "../context/AuthContext";

// Aggiunge un messaggio solo se non è già presente.
// L'ID univoco permette di evitare duplicati tra storico e streaming.
function addMessageIfNew(previousMessages, newMessage) {
    if (previousMessages.some(message => message.id === newMessage.id)) {
        return previousMessages;
    }

    return [...previousMessages, newMessage]
        .sort((a, b) => a.timestamp - b.timestamp);
}

function MessagePanel() {
    
    // conterrà i messaggi da visualizzare
    const [messages, setMessages] = useState([]);
    // indica se i messaggi sono in fase di caricamento
    const [loading, setLoading] = useState(true);
    // conterrà eventuali errori durante il caricamento dei messaggi
    const [error, setError] = useState("");
    // Recupera la sessione dell'utente autenticato.
    const { session } = useAuth();
    // Testo del messaggio che l'utente sta scrivendo.
    const [content, setContent] = useState("");
    // Indica se è in corso una richiesta di invio.
    const [sending, setSending] = useState(false);
    // Messaggio di errore relativo all'invio.
    const [sendError, setSendError] = useState("");
    // Messaggio di conferma dopo un invio riuscito.
    const [sendSuccess, setSendSuccess] = useState("");
    // Tipo di messaggio che l'ADMIN vuole inviare.
    // "direct" = messaggio a un singolo DRIVER.
    // "broadcast" = messaggio a tutti i DRIVER.
    const [messageType, setMessageType] = useState("direct");
    // UUID del destinatario per i messaggi diretti.
    const [receiverId, setReceiverId] = useState("");

    useEffect(() => {
        let unlisten = null;
        let cancelled = false;

        async function initializeMessages() {
            // Registra il listener per i nuovi messaggi.
            const stopListening = await listen("new-message", (event) => {
                if (!cancelled) {
                    setMessages(previousMessages =>
                        addMessageIfNew(previousMessages, event.payload)
                    );
                }
            });

            // Se il componente è stato smontato durante la registrazione,
            // rimuove immediatamente il listener.
            if (cancelled) {
                stopListening();
                return;
            }

            unlisten = stopListening;

            // Recupera lo storico dopo aver registrato il listener.
            try {
                const history = await getMessageHistory();

                if (cancelled) return;

                // Unisce lo storico ai messaggi eventualmente ricevuti in tempo reale.
                setMessages(previousMessages => {
                    return history.reduce(
                        (currentMessages, message) =>
                            addMessageIfNew(currentMessages, message),
                        previousMessages
                    );
                });

            } catch (err) {
                if (!cancelled) {
                    setError(
                        typeof err === "string"
                            ? err
                            : err?.message ?? "Errore durante il recupero dei messaggi."
                    );
                }
            } finally {
                if (!cancelled) {
                    setLoading(false);
                }
            }
        }

        initializeMessages().catch(err => {
            if (!cancelled) {
                setError(String(err));
            }
        });

        return () => {
            cancelled = true;

            if (unlisten) {
                unlisten();
            }
        };
    }, []);

    // Gestisce l'invio dei messaggi in base al ruolo dell'utente.
    async function handleSendMessage(event) {
        event.preventDefault();

        const trimmedContent = content.trim();
        const role = session?.role?.toUpperCase();

        // Evita messaggi vuoti e invii ripetuti.
        if (!trimmedContent || sending) {
            return;
        }

        // Il messaggio diretto richiede un destinatario.
        if (
            role === "ADMIN" &&
            messageType === "direct" &&
            !receiverId.trim()
        ) {
            setSendError("Inserisci l'UUID del destinatario.");
            return;
        }

        setSending(true);
        setSendError("");
        setSendSuccess("");

        try {
            let result;

            if (role === "DRIVER") {
                // DRIVER -> Server
                result = await sendMessageToServer(trimmedContent);

            } else if (role === "ADMIN") {
                if (messageType === "direct") {
                    // ADMIN -> Singolo DRIVER
                    result = await sendDirectMessage(
                        receiverId.trim(),
                        trimmedContent
                    );

                } else {
                    // ADMIN -> Tutti i DRIVER
                    result = await sendBroadcastMessage(trimmedContent);
                }

            } else {
                throw new Error("Ruolo utente non autorizzato.");
            }

            // Pulisce il testo soltanto dopo l'invio riuscito.
            setContent("");

            // Mostra la conferma restituita dal server.
            setSendSuccess(result);

        } catch (err) {
            setSendError(
                typeof err === "string"
                    ? err
                    : err?.message ?? "Errore durante l'invio del messaggio."
            );

        } finally {
            setSending(false);
        }
    }

    return (
        <section className="dashboard-card">
            <h2>Messaggi</h2>

            {/* Modulo di invio visibile soltanto ai DRIVER. */}
            {session?.role?.toUpperCase() === "DRIVER" && (
                <form className="message-form" onSubmit={handleSendMessage}>
                    <label htmlFor="message-content">
                        Scrivi un messaggio al server
                    </label>

                    <textarea
                        id="message-content"
                        value={content}
                        onChange={(event) => {
                            setContent(event.target.value);
                            setSendError("");
                            setSendSuccess("");
                        }}
                        placeholder="Scrivi qui il tuo messaggio..."
                        rows={3}
                        disabled={sending}
                        required
                    />

                    <button
                        type="submit"
                        disabled={sending || !content.trim()}
                    >
                        {sending ? "Invio in corso..." : "Invia messaggio"}
                    </button>

                    {sendError && (
                        <p className="form-error" role="alert">
                            {sendError}
                        </p>
                    )}

                    {sendSuccess && (
                        <p role="status">
                            {sendSuccess}
                        </p>
                    )}
                </form>
            )}

            {/* Modulo di invio visibile soltanto agli ADMIN. */}
            {session?.role?.toUpperCase() === "ADMIN" && (
            <form className="message-form" onSubmit={handleSendMessage}>
                <label htmlFor="admin-message-type">
                    Tipo di messaggio
                </label>

                <select
                    id="admin-message-type"
                    value={messageType}
                    onChange={(event) => {
                        setMessageType(event.target.value);
                        setSendError("");
                        setSendSuccess("");
                    }}
                    disabled={sending}
                >
                    <option value="direct">Messaggio diretto</option>
                    <option value="broadcast">Broadcast</option>
                </select>

                {messageType === "direct" && (
                    <>
                        <label htmlFor="admin-receiver-id">
                            UUID del DRIVER destinatario
                        </label>

                        <input
                            id="admin-receiver-id"
                            type="text"
                            value={receiverId}
                            onChange={(event) => {
                                setReceiverId(event.target.value);
                                setSendError("");
                            }}
                            placeholder="Inserisci l'UUID del DRIVER"
                            disabled={sending}
                            required
                        />
                    </>
                )}

                <label htmlFor="admin-message-content">
                    Testo del messaggio
                </label>

                <textarea
                    id="admin-message-content"
                    value={content}
                    onChange={(event) => {
                        setContent(event.target.value);
                        setSendError("");
                        setSendSuccess("");
                    }}
                    placeholder="Scrivi qui il tuo messaggio..."
                    rows={3}
                    disabled={sending}
                    required
                />

                <button
                    type="submit"
                    disabled={sending || !content.trim()}
                >
                    {sending ? "Invio in corso..." : "Invia messaggio"}
                </button>

                {sendError && (
                    <p className="form-error" role="alert">
                        {sendError}
                    </p>
                )}

                {sendSuccess && (
                    <p role="status">
                        {sendSuccess}
                    </p>
                )}
            </form>
        )}

            {loading && <p>Caricamento messaggi...</p>}

            {error && (
                <p className="form-error" role="alert">
                    {error}
                </p>
            )}

            {!loading && messages.length === 0 && !error && (
                <p>Nessun messaggio disponibile.</p>
            )}

            {messages.length > 0 && (
                <ul>
                    {messages.map(message => (
                        <li key={message.id}>
                            <p>{message.content}</p>

                            <small>
                                {message.is_broadcast
                                    ? "Broadcast"
                                    : message.sender_id
                                        ? "Messaggio inviato al server"
                                        : "Messaggio diretto"}
                                {" — "}
                                {new Date(
                                    message.timestamp * 1000
                                ).toLocaleString("it-IT")}
                            </small>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

export default MessagePanel;