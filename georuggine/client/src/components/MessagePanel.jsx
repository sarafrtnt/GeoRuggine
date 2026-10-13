
import {
  useEffect,
  useRef,
  useState
} from "react";

import { listen } from "@tauri-apps/api/event";

import {
  getCachedMessageHistory,
  getMessageHistory,
  sendMessageToServer,
  sendDirectMessage,
  sendBroadcastMessage
} from "../api/messageApi";

import { getDrivers } from "../api/driversApi";

import { useAuth } from "../context/AuthContext";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import "../styles/message.css";


/*
 * Inserisce un messaggio evitando duplicati
 * tra cache, storico e streaming.
 */
function addMessageIfNew(previous, incoming) {
  if (
    !incoming ||
    !incoming.id ||
    previous.some(message => message.id === incoming.id)
  ) {
    return previous;
  }

  return [...previous, incoming].sort((a, b) => {
    const difference =
      Number(a.timestamp) - Number(b.timestamp);

    return difference !== 0
      ? difference
      : String(a.id).localeCompare(String(b.id));
  });
}


function mergeMessages(previous, incoming) {
  if (!Array.isArray(incoming)) {
    return previous;
  }

  return incoming.reduce(
    (result, message) =>
      addMessageIfNew(result, message),
    previous
  );
}


function readableSendError(error) {
  const message =
    typeof error === "string"
      ? error
      : error?.message ?? "";

  const normalized = message.toLowerCase();

  if (
    normalized.includes("transport") ||
    normalized.includes("tcp connect") ||
    normalized.includes("connectionrefused") ||
    normalized.includes("currently unavailable") ||
    normalized.includes("connessione al server") ||
    normalized.includes("impossibile connettersi")
  ) {
    return "Messaggio non inviato. Il server non è raggiungibile.";
  }

  return message || "Impossibile inviare il messaggio.";
}


function formatMessageTime(timestamp) {
  const date = new Date(Number(timestamp) * 1000);

  if (Number.isNaN(date.getTime())) {
    return "";
  }

  return date.toLocaleString("it-IT", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  });
}


function isOutgoingMessage(message, isAdmin) {
  return isAdmin
    ? !message.sender_id
    : Boolean(message.sender_id);
}


function MessagePanel() {
  const { session } = useAuth();

  const {
    connected,
    online,
    offline
  } = useServerConnection();

  const role = session?.role?.toUpperCase();

  const isAdmin = role === "ADMIN";
  const isDriver = role === "DRIVER";

  const [messages, setMessages] = useState([]);
  const [loading, setLoading] = useState(true);
  const [historyError, setHistoryError] = useState("");

  const [drivers, setDrivers] = useState([]);
  const [driversLoading, setDriversLoading] = useState(false);
  const [driversError, setDriversError] = useState("");

  const [selectedConversation, setSelectedConversation] =
    useState("all");

  const [content, setContent] = useState("");
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState("");
  const [sendSuccess, setSendSuccess] = useState("");

  const messagesContainerRef = useRef(null);


  /*
   * 1. Cache messaggi + listener streaming.
   *
   * La cache Sled viene letta anche offline.
   */
  useEffect(() => {
    let cancelled = false;
    let unlisten = null;

    async function initializeMessages() {
      try {
        const stopListening = await listen(
          "new-message",
          event => {
            if (!cancelled) {
              setMessages(previous =>
                addMessageIfNew(previous, event.payload)
              );
            }
          }
        );

        if (cancelled) {
          stopListening();
          return;
        }

        unlisten = stopListening;

        const cachedMessages =
          await getCachedMessageHistory();

        if (!cancelled) {
          setMessages(previous =>
            mergeMessages(previous, cachedMessages)
          );
        }
      } catch (error) {
        console.error(
          "Errore inizializzazione messaggi:",
          error
        );
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    initializeMessages();

    return () => {
      cancelled = true;

      if (unlisten) {
        unlisten();
      }
    };
  }, []);


  /*
   * 2. Aggiornamento dello storico quando
   * il server è disponibile.
   */
  useEffect(() => {
    let cancelled = false;

    async function synchronizeMessages() {
      if (connected === null) {
        return;
      }

      if (offline) {
        setHistoryError(
          "Sei offline. I messaggi salvati sul dispositivo restano disponibili."
        );

        setSendError("");
        setSendSuccess("");
        return;
      }

      if (!online) {
        return;
      }

      try {
        const history = await getMessageHistory();

        if (cancelled) {
          return;
        }

        setMessages(previous =>
          mergeMessages(previous, history)
        );

        setHistoryError("");
      } catch (error) {
        console.error(
          "Errore sincronizzazione messaggi:",
          error
        );

        if (!cancelled) {
          setHistoryError(
            "Impossibile aggiornare la cronologia dal server."
          );
        }
      }
    }

    synchronizeMessages();

    return () => {
      cancelled = true;
    };
  }, [connected, online, offline]);


  /*
   * 3. Conducenti ADMIN.
   *
   * La command Tauri restituisce:
   * - lista server quando online;
   * - ultima lista salvata in Sled quando offline.
   *
   * La invochiamo quindi anche offline.
   */
  useEffect(() => {
    if (!isAdmin) {
      return;
    }

    let cancelled = false;

    async function loadDrivers() {
      setDriversLoading(true);
      setDriversError("");

      try {
        const result = await getDrivers();

        if (cancelled) {
          return;
        }

        const list = Array.isArray(result)
          ? result
          : result?.drivers ?? [];

        const normalizedDrivers = list
          .map(driver => ({
            user_id: driver.user_id ?? driver.id,
            username: driver.username
          }))
          .filter(driver =>
            driver.user_id && driver.username
          )
          .sort((a, b) =>
            a.username.localeCompare(
              b.username,
              "it",
              { sensitivity: "base" }
            )
          );

        setDrivers(normalizedDrivers);

      } catch (error) {
        console.error(
          "Errore caricamento conducenti:",
          error
        );

        if (!cancelled) {
          /*
           * Manteniamo eventuali conducenti
           * già caricati in memoria.
           */
          setDriversError(
            "Elenco conducenti non disponibile. Se non è stato salvato in precedenza, serve una connessione al server."
          );
        }

      } finally {
        if (!cancelled) {
          setDriversLoading(false);
        }
      }
    }

    loadDrivers();

    return () => {
      cancelled = true;
    };
  }, [isAdmin, online]);


  /*
   * 4. Filtraggio della conversazione.
   */
  const visibleMessages = messages.filter(message => {
    if (!isAdmin) {
      return true;
    }

    if (selectedConversation === "all") {
      return true;
    }

    if (selectedConversation === "broadcast") {
      return Boolean(message.is_broadcast);
    }

    return (
      !message.is_broadcast &&
      (
        message.sender_id === selectedConversation ||
        message.receiver_id === selectedConversation
      )
    );
  });


  const selectedDriver = drivers.find(
    driver => driver.user_id === selectedConversation
  );

  const conversationTitle = isDriver
    ? "Server GeoRuggine"
    : selectedConversation === "all"
      ? "Archivio messaggi"
      : selectedConversation === "broadcast"
        ? "Broadcast"
        : selectedDriver?.username ?? "Conducente";

  const canCompose =
    isDriver ||
    (
      isAdmin &&
      selectedConversation !== "all"
    );

  const sendDisabled =
    sending ||
    !content.trim() ||
    !online ||
    !canCompose;


  /*
   * Scorrimento soltanto nella cronologia chat.
   */
  useEffect(() => {
    const container = messagesContainerRef.current;

    if (container) {
      container.scrollTop = container.scrollHeight;
    }
  }, [visibleMessages.length, selectedConversation]);


  function selectConversation(conversation) {
    setSelectedConversation(conversation);

    setContent("");
    setSendError("");
    setSendSuccess("");
  }


  /*
   * 5. Invio.
   *
   * Resta disabilitato offline.
   * Dopo l'invio recuperiamo lo storico autentico
   * per ottenere anche il messaggio del mittente.
   */
  async function handleSendMessage(event) {
    event.preventDefault();

    const trimmedContent = content.trim();

    if (!trimmedContent || sending) {
      return;
    }

    if (!online) {
      setSendError(
        "Sei offline. Il messaggio non è stato inviato."
      );
      return;
    }

    if (!canCompose) {
      setSendError(
        "Seleziona una conversazione per inviare un messaggio."
      );
      return;
    }

    setSending(true);
    setSendError("");
    setSendSuccess("");

    try {
      let result;

      if (isDriver) {
        result = await sendMessageToServer(
          trimmedContent
        );
      } else if (isAdmin) {
        if (selectedConversation === "broadcast") {
          result = await sendBroadcastMessage(
            trimmedContent
          );
        } else {
          result = await sendDirectMessage(
            selectedConversation,
            trimmedContent
          );
        }
      } else {
        throw new Error(
          "Ruolo utente non autorizzato."
        );
      }

      setContent("");

      setSendSuccess(
        typeof result === "string"
          ? result
          : "Messaggio inviato."
      );

      try {
        const history = await getMessageHistory();

        setMessages(previous =>
          mergeMessages(previous, history)
        );
      } catch (syncError) {
        console.warn(
          "Messaggio inviato, sincronizzazione rinviata:",
          syncError
        );
      }

    } catch (error) {
      setSendError(readableSendError(error));
    } finally {
      setSending(false);
    }
  }


  function handleComposerKeyDown(event) {
    if (
      event.key === "Enter" &&
      (event.ctrlKey || event.metaKey)
    ) {
      event.preventDefault();

      if (!sendDisabled) {
        event.currentTarget.form?.requestSubmit();
      }
    }
  }


  return (
    <section className="chat-layout">

      {isAdmin && (
        <aside className="chat-sidebar">

          <div className="chat-sidebar-header">
            <h2>Conversazioni</h2>

            <span className="chat-sidebar-count">
              {drivers.length}
            </span>
          </div>


          <div className="chat-conversation-list">

            <button
              type="button"
              className={`chat-conversation-item ${
                selectedConversation === "all"
                  ? "chat-conversation-active"
                  : ""
              }`}
              onClick={() => selectConversation("all")}
            >
              <span className="chat-conversation-avatar chat-avatar-all">
                A
              </span>

              <span className="chat-conversation-details">
                <strong>Archivio generale</strong>
                <small>Tutti i messaggi</small>
              </span>
            </button>


            <button
              type="button"
              className={`chat-conversation-item ${
                selectedConversation === "broadcast"
                  ? "chat-conversation-active"
                  : ""
              }`}
              onClick={() => selectConversation("broadcast")}
            >
              <span className="chat-conversation-avatar chat-avatar-broadcast">
                B
              </span>

              <span className="chat-conversation-details">
                <strong>Broadcast</strong>
                <small>Messaggi globali</small>
              </span>
            </button>


            <div className="chat-sidebar-divider">
              <span>CONDUCENTI</span>
            </div>


            {driversLoading && (
              <p className="chat-sidebar-message">
                Caricamento conducenti...
              </p>
            )}


            {driversError && drivers.length === 0 && (
              <p
                className="chat-sidebar-message chat-sidebar-error"
                role="status"
              >
                {driversError}
              </p>
            )}


            {!driversLoading &&
              drivers.length === 0 &&
              !driversError && (
                <p className="chat-sidebar-message">
                  Nessun conducente disponibile.
                </p>
              )}


            {drivers.map(driver => (
              <button
                key={driver.user_id}
                type="button"
                className={`chat-conversation-item ${
                  selectedConversation === driver.user_id
                    ? "chat-conversation-active"
                    : ""
                }`}
                onClick={() =>
                  selectConversation(driver.user_id)
                }
              >
                <span className="chat-conversation-avatar">
                  {driver.username.charAt(0).toUpperCase()}
                </span>

                <span className="chat-conversation-details">
                  <strong>{driver.username}</strong>
                  <small>Conducente</small>
                </span>
              </button>
            ))}

          </div>
        </aside>
      )}


      <div className="chat-main">

        <header className="chat-header">

          <div className="chat-header-user">

            <span className="chat-header-avatar">
              {isDriver
                ? "G"
                : selectedConversation === "broadcast"
                  ? "B"
                  : selectedConversation === "all"
                    ? "A"
                    : conversationTitle.charAt(0).toUpperCase()}
            </span>

            <div>
              <h2>{conversationTitle}</h2>

              <p>
                {selectedConversation === "all" && isAdmin
                  ? "Visualizzazione di tutti i messaggi"
                  : selectedConversation === "broadcast"
                    ? "Comunicazioni a tutti i conducenti"
                    : isAdmin
                      ? "Messaggi diretti"
                      : "Comunicazione con il server"}
              </p>
            </div>

          </div>

        </header>


        {offline && (
          <div
            className="chat-offline-notice"
            role="status"
          >
            Sei offline. Puoi leggere i messaggi salvati,
            ma non inviarne di nuovi.
          </div>
        )}


        <div
          className="chat-messages"
          ref={messagesContainerRef}
          role="log"
          aria-label="Cronologia messaggi"
        >

          {loading && (
            <div className="chat-empty">
              Caricamento messaggi...
            </div>
          )}


          {!loading && visibleMessages.length === 0 && (
            <div className="chat-empty">
              <span className="chat-empty-icon">✉</span>

              <strong>Nessun messaggio</strong>

              <p>
                {canCompose
                  ? "La conversazione è ancora vuota."
                  : "Non ci sono messaggi da visualizzare."}
              </p>
            </div>
          )}


          {visibleMessages.map(message => {
            const outgoing =
              isOutgoingMessage(message, isAdmin);

            const senderName = drivers.find(
              driver =>
                driver.user_id === message.sender_id
            )?.username ?? "conducente";

            const receiverName = drivers.find(
              driver =>
                driver.user_id === message.receiver_id
            )?.username ?? "conducente";

            return (
              <div
                key={message.id}
                className={`chat-message-row ${
                  outgoing
                    ? "chat-message-outgoing"
                    : "chat-message-incoming"
                }`}
              >
                <div
                  className={`chat-bubble ${
                    outgoing
                      ? "chat-bubble-outgoing"
                      : "chat-bubble-incoming"
                  }`}
                >

                  {message.is_broadcast && (
                    <span className="chat-broadcast-label">
                      Broadcast
                    </span>
                  )}


                  {isAdmin &&
                    selectedConversation === "all" &&
                    !message.is_broadcast && (
                      <span className="chat-message-context">
                        {message.sender_id
                          ? `Da ${senderName}`
                          : `A ${receiverName}`}
                      </span>
                    )}


                  <p className="chat-message-text">
                    {message.content}
                  </p>


                  <span className="chat-message-time">
                    {formatMessageTime(message.timestamp)}
                  </span>

                </div>
              </div>
            );
          })}

        </div>


        {historyError && !offline && (
          <p
            className="chat-feedback chat-feedback-error"
            role="status"
          >
            {historyError}
          </p>
        )}


        {canCompose ? (
          <form
            className="chat-composer"
            onSubmit={handleSendMessage}
          >

            {sendError && (
              <p
                className="chat-feedback chat-feedback-error"
                role="alert"
              >
                {sendError}
              </p>
            )}


            {sendSuccess && (
              <p
                className="chat-feedback chat-feedback-success"
                role="status"
              >
                {sendSuccess}
              </p>
            )}


            <div className="chat-composer-row">

              <textarea
                id="chat-message-content"
                aria-label="Testo del messaggio"
                value={content}
                onChange={event => {
                  setContent(event.target.value);
                  setSendError("");
                  setSendSuccess("");
                }}
                onKeyDown={handleComposerKeyDown}
                placeholder={
                  offline
                    ? "Scrivi un messaggio (invio disponibile quando torni online)..."
                    : "Scrivi un messaggio..."
                }
                rows={2}
                disabled={sending}
                required
              />

              <button
                type="submit"
                className="chat-send-button"
                disabled={sendDisabled}
              >
                {sending ? "Invio..." : "Invia"}
              </button>

            </div>

            <span className="chat-composer-hint">
              Ctrl + Invio per inviare
            </span>

          </form>
        ) : (
          <div className="chat-readonly-notice">
            Seleziona un conducente o Broadcast per
            scrivere un messaggio.
          </div>
        )}

      </div>

    </section>
  );
}

export default MessagePanel;
