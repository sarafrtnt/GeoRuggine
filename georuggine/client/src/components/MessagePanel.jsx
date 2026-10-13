import {
    useEffect,
    useState
} from "react";

import {
    listen
} from "@tauri-apps/api/event";

import {
    getCachedMessageHistory,
    getMessageHistory,
    sendMessageToServer,
    sendDirectMessage,
    sendBroadcastMessage,
} from "../api/messageApi";

import {
    useAuth
} from "../context/AuthContext";

import {
    useServerConnection
} from "../context/ServerConnectionContext";


function addMessageIfNew(
    previousMessages,
    newMessage
) {

    if (
        previousMessages.some(
            message =>
                message.id
                === newMessage.id
        )
    ) {
        return previousMessages;
    }


    return [
        ...previousMessages,
        newMessage
    ]
    .sort(
        (a, b) => {

            if (
                a.timestamp
                !== b.timestamp
            ) {

                return (
                    a.timestamp
                    - b.timestamp
                );
            }


            return a.id.localeCompare(
                b.id
            );
        }
    );
}


function mergeMessages(
    currentMessages,
    newMessages
) {

    return newMessages.reduce(
        (
            mergedMessages,
            message
        ) =>
            addMessageIfNew(
                mergedMessages,
                message
            ),

        currentMessages
    );
}


function readableSendError(err) {

    const message =
        typeof err === "string"
            ? err
            : err?.message ?? "";


    const normalized =
        message.toLowerCase();


    if (
        normalized.includes("transport")
        || normalized.includes("tcp connect")
        || normalized.includes("connectionrefused")
        || normalized.includes("currently unavailable")
        || normalized.includes("connessione al server")
        || normalized.includes("impossibile connettersi")
    ) {

        return (
            "Messaggio non inviato. "
            + "Il server non è raggiungibile."
        );
    }


    return (
        message
        || "Impossibile inviare il messaggio."
    );
}


function MessagePanel() {

    const {
        connected,
        online,
        offline,
    } =
        useServerConnection();


    const {
        session
    } =
        useAuth();


    const [messages, setMessages] =
        useState([]);


    const [loading, setLoading] =
        useState(true);


    const [error, setError] =
        useState("");


    const [content, setContent] =
        useState("");


    const [sending, setSending] =
        useState(false);


    const [sendError, setSendError] =
        useState("");


    const [sendSuccess, setSendSuccess] =
        useState("");


    const [
        messageType,
        setMessageType
    ] =
        useState("direct");


    const [
        receiverId,
        setReceiverId
    ] =
        useState("");


    /*
     * Cache locale + listener dei messaggi live.
     *
     * Non dipende dalla disponibilità del server.
     */
    useEffect(() => {

        let cancelled = false;
        let unlisten = null;


        async function initializeLocalMessages() {

            const stopListening =
                await listen(
                    "new-message",
                    event => {

                        if (!cancelled) {

                            setMessages(
                                previousMessages =>
                                    addMessageIfNew(
                                        previousMessages,
                                        event.payload
                                    )
                            );
                        }
                    }
                );


            if (cancelled) {

                stopListening();

                return;
            }


            unlisten =
                stopListening;


            try {

                const cachedHistory =
                    await getCachedMessageHistory();


                if (cancelled) {
                    return;
                }


                setMessages(
                    previousMessages =>
                        mergeMessages(
                            previousMessages,
                            cachedHistory
                        )
                );


            } catch (err) {

                console.error(
                    "Errore caricamento cache messaggi:",
                    err
                );


            } finally {

                if (!cancelled) {
                    setLoading(false);
                }
            }
        }


        initializeLocalMessages();


        return () => {

            cancelled = true;


            if (unlisten) {
                unlisten();
            }
        };

    }, []);


    /*
     * Sincronizzazione con il server.
     *
     * Viene eseguita:
     * - all'avvio se siamo online;
     * - automaticamente dopo OFFLINE -> ONLINE.
     */
    useEffect(() => {

        let cancelled = false;


        async function synchronizeMessages() {

            if (connected === null) {
                return;
            }


            if (offline) {

                setError(
                    "Offline. I messaggi salvati sul dispositivo restano disponibili."
                );

                setSendError("");

                setSendSuccess("");

                return;
            }


            if (!online) {
                return;
            }


            try {

                const history =
                    await getMessageHistory();


                if (cancelled) {
                    return;
                }


                setMessages(
                    previousMessages =>
                        mergeMessages(
                            previousMessages,
                            history
                        )
                );


                setError("");

                setSendError("");


            } catch (err) {

                if (!cancelled) {

                    setError(
                        "Non è stato possibile aggiornare i messaggi."
                    );
                }
            }
        }


        synchronizeMessages();


        return () => {
            cancelled = true;
        };

    }, [
        connected
    ]);


    async function handleSendMessage(
        event
    ) {

        event.preventDefault();


        const trimmedContent =
            content.trim();


        const role =
            session
                ?.role
                ?.toUpperCase();


        if (
            !trimmedContent
            || sending
        ) {
            return;
        }


        if (offline) {

            setSendError(
                "Sei offline. Il messaggio non è stato inviato."
            );

            return;
        }


        if (
            role === "ADMIN"
            && messageType === "direct"
            && !receiverId.trim()
        ) {

            setSendError(
                "Seleziona un destinatario."
            );

            return;
        }


        setSending(true);

        setSendError("");

        setSendSuccess("");


        try {

            let result;


            if (
                role === "DRIVER"
            ) {

                result =
                    await sendMessageToServer(
                        trimmedContent
                    );


            } else if (
                role === "ADMIN"
            ) {

                if (
                    messageType
                    === "direct"
                ) {

                    result =
                        await sendDirectMessage(
                            receiverId.trim(),
                            trimmedContent
                        );


                } else {

                    result =
                        await sendBroadcastMessage(
                            trimmedContent
                        );
                }


            } else {

                throw new Error(
                    "Ruolo utente non autorizzato."
                );
            }


            setContent("");

            setSendError("");

            setSendSuccess(
                result
            );


        } catch (err) {

            setSendError(
                readableSendError(
                    err
                )
            );


        } finally {

            setSending(false);
        }
    }


    /*
     * Il testo rimane scrivibile anche offline:
     * l'utente non perde ciò che sta digitando.
     *
     * Solo l'invio viene impedito.
     */
    const sendDisabled =
        sending
        || !content.trim()
        || !online;


    return (
        <section className="dashboard-card">

            <h2>
                Messaggi
            </h2>


            {
                session
                    ?.role
                    ?.toUpperCase()
                === "DRIVER"
                && (
                    <form
                        className="message-form"
                        onSubmit={
                            handleSendMessage
                        }
                    >

                        <label
                            htmlFor="message-content"
                        >
                            Scrivi un messaggio al server
                        </label>


                        <textarea
                            id="message-content"
                            value={content}
                            onChange={
                                event => {

                                    setContent(
                                        event.target.value
                                    );

                                    setSendError("");

                                    setSendSuccess("");
                                }
                            }
                            placeholder="Scrivi qui il tuo messaggio..."
                            rows={3}
                            disabled={sending}
                            required
                        />


                        <button
                            type="submit"
                            disabled={
                                sendDisabled
                            }
                        >
                            {
                                sending
                                    ? "Invio in corso..."
                                    : "Invia messaggio"
                            }
                        </button>

                    </form>
                )
            }


            {
                session
                    ?.role
                    ?.toUpperCase()
                === "ADMIN"
                && (
                    <form
                        className="message-form"
                        onSubmit={
                            handleSendMessage
                        }
                    >

                        <label
                            htmlFor="admin-message-type"
                        >
                            Tipo di messaggio
                        </label>


                        <select
                            id="admin-message-type"
                            value={
                                messageType
                            }
                            onChange={
                                event => {

                                    setMessageType(
                                        event.target.value
                                    );

                                    setSendError("");

                                    setSendSuccess("");
                                }
                            }
                            disabled={sending}
                        >

                            <option value="direct">
                                Messaggio diretto
                            </option>

                            <option value="broadcast">
                                Broadcast
                            </option>

                        </select>


                        {
                            messageType
                            === "direct"
                            && (
                                <>
                                    <label
                                        htmlFor="admin-receiver-id"
                                    >
                                        DRIVER destinatario
                                    </label>


                                    <input
                                        id="admin-receiver-id"
                                        type="text"
                                        value={
                                            receiverId
                                        }
                                        onChange={
                                            event => {

                                                setReceiverId(
                                                    event.target.value
                                                );

                                                setSendError("");
                                            }
                                        }
                                        placeholder="UUID temporaneo del DRIVER"
                                        disabled={sending}
                                        required
                                    />
                                </>
                            )
                        }


                        <label
                            htmlFor="admin-message-content"
                        >
                            Testo del messaggio
                        </label>


                        <textarea
                            id="admin-message-content"
                            value={content}
                            onChange={
                                event => {

                                    setContent(
                                        event.target.value
                                    );

                                    setSendError("");

                                    setSendSuccess("");
                                }
                            }
                            placeholder="Scrivi qui il tuo messaggio..."
                            rows={3}
                            disabled={sending}
                            required
                        />


                        <button
                            type="submit"
                            disabled={
                                sendDisabled
                            }
                        >
                            {
                                sending
                                    ? "Invio in corso..."
                                    : "Invia messaggio"
                            }
                        </button>

                    </form>
                )
            }


            {
                offline
                && (
                    <p role="status">
                        Offline
                    </p>
                )
            }


            {
                sendError
                && (
                    <p
                        className="form-error"
                        role="alert"
                    >
                        {sendError}
                    </p>
                )
            }


            {
                sendSuccess
                && (
                    <p role="status">
                        {sendSuccess}
                    </p>
                )
            }


            {
                loading
                && (
                    <p>
                        Caricamento messaggi...
                    </p>
                )
            }


            {
                error
                && (
                    <p
                        className="form-error"
                        role="status"
                    >
                        {error}
                    </p>
                )
            }


            {
                !loading
                && messages.length === 0
                && !error
                && (
                    <p>
                        Nessun messaggio disponibile.
                    </p>
                )
            }


            {
                messages.length > 0
                && (
                    <ul>

                        {
                            messages.map(
                                message => (

                                    <li
                                        key={
                                            message.id
                                        }
                                    >

                                        <p>
                                            {message.content}
                                        </p>


                                        <small>

                                            {
                                                message.is_broadcast
                                                    ? "Broadcast"
                                                    : message.sender_id
                                                        ? "Messaggio inviato al server"
                                                        : "Messaggio diretto"
                                            }


                                            {" — "}


                                            {
                                                new Date(
                                                    message.timestamp
                                                    * 1000
                                                )
                                                .toLocaleString(
                                                    "it-IT"
                                                )
                                            }

                                        </small>

                                    </li>
                                )
                            )
                        }

                    </ul>
                )
            }

        </section>
    );
}


export default MessagePanel;