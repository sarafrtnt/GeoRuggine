
use proto::georuggine::geo_ruggine_service_client::GeoRuggineServiceClient;

use std::time::Duration;

use tonic::{
    metadata::MetadataValue,
    service::{
        interceptor::InterceptedService,
        Interceptor,
    },
    transport::{
        Channel,
        Endpoint,
    },
    Request,
    Status,
};


// Indirizzo di default del server GeoRuggine
// per l'emulatore Android.
//
// L'indirizzo 10.0.2.2 permette all'emulatore
// Android Studio di raggiungere il computer host.
//
// NOTA: questo indirizzo è specifico dell'emulatore.
// Su un dispositivo Android reale occorrerà
// configurare un indirizzo raggiungibile via rete.
#[cfg(target_os = "android")]
const DEFAULT_SERVER_ADDRESS: &str =
    "http://10.0.2.2:50051";


// Indirizzo di default del server GeoRuggine
// per Windows, Linux e macOS.
//
// Se non viene specificata una configurazione
// diversa, il client continua a collegarsi
// al server locale.
#[cfg(not(target_os = "android"))]
const DEFAULT_SERVER_ADDRESS: &str =
    "http://127.0.0.1:50051";


// Nome della variabile d'ambiente che permette
// di configurare l'indirizzo del server.
//
// Esempio:
//
// GEORUGGINE_SERVER_ADDRESS=http://192.168.1.10:50051
const SERVER_ADDRESS_ENV: &str =
    "GEORUGGINE_SERVER_ADDRESS";


// Tempo massimo per stabilire la connessione
// con il server gRPC.
const CONNECTION_TIMEOUT_SECONDS: u64 = 10;


// Restituisce l'indirizzo del server da utilizzare.
//
// Se la variabile d'ambiente non è presente
// oppure contiene soltanto spazi, viene utilizzato
// l'indirizzo di default.
fn configured_server_address()
    -> String
{
    std::env::var(
        SERVER_ADDRESS_ENV
    )
    .ok()
    .map(
        |address| {
            address
                .trim()
                .to_string()
        }
    )
    .filter(
        |address| {
            !address.is_empty()
        }
    )
    .unwrap_or_else(
        || {
            DEFAULT_SERVER_ADDRESS
                .to_string()
        }
    )
}


// Client gRPC senza autenticazione.
// Serve principalmente per Register e Login.
pub type PublicGrpcClient =
    GeoRuggineServiceClient<Channel>;


// Client gRPC autenticato.
// L'interceptor aggiunge automaticamente
// il JWT alle metadata di ogni richiesta.
pub type AuthenticatedGrpcClient =
    GeoRuggineServiceClient<
        InterceptedService<
            Channel,
            AuthInterceptor,
        >
    >;


// Interceptor utilizzato dalle RPC protette.
//
// Ogni richiesta inviata attraverso un
// AuthenticatedGrpcClient riceverà:
//
// authorization: Bearer <JWT>
#[derive(Clone)]
pub struct AuthInterceptor {
    token: MetadataValue<tonic::metadata::Ascii>,
}


impl AuthInterceptor {

    pub fn new(
        token: &str,
    ) -> Result<Self, String> {

        let authorization =
            format!(
                "Bearer {}",
                token
            );


        let metadata_value =
            MetadataValue::try_from(
                authorization
            )
            .map_err(|_| {
                "Token JWT non valido per le metadata gRPC"
                    .to_string()
            })?;


        Ok(
            Self {
                token: metadata_value,
            }
        )
    }
}


impl Interceptor for AuthInterceptor {

    fn call(
        &mut self,
        mut request: Request<()>,
    ) -> Result<Request<()>, Status> {

        request
            .metadata_mut()
            .insert(
                "authorization",
                self.token.clone(),
            );


        Ok(request)
    }
}


// NetworkClient rappresenta il punto comune
// di accesso alla comunicazione gRPC.
//
// Mantiene il Channel verso il server.
// Dal Channel possiamo creare:
//
// - un client pubblico per Register/Login;
// - un client autenticato per tutte le RPC
//   che richiedono il JWT.
#[derive(Clone)]
pub struct NetworkClient {
    channel: Channel,
}


impl NetworkClient {

    // Connessione usando l'indirizzo configurato.
    //
    // Se GEORUGGINE_SERVER_ADDRESS non è
    // definita, viene utilizzato automaticamente
    // DEFAULT_SERVER_ADDRESS.
    pub async fn connect_default()
        -> Result<Self, String>
    {
        let server_address =
            configured_server_address();


        Self::connect(
            &server_address
        )
        .await
    }


    // Connessione a un indirizzo specifico.
    //
    // Questo metodo rimane utile nei test
    // oppure quando l'indirizzo viene fornito
    // direttamente dal chiamante.
    pub async fn connect(
        server_address: &str,
    ) -> Result<Self, String> {

        log::debug!(
            "Tentativo di connessione gRPC a {}",
            server_address
        );


        let endpoint =
            Endpoint::from_shared(
                server_address.to_string()
            )
            .map_err(|error| {

                log::error!(
                    "Indirizzo server non valido: {}",
                    error
                );

                format!(
                    "Indirizzo server non valido: {}",
                    error
                )
            })?;


        // Imposta un timeout sul tentativo
        // di connessione TCP.
        let endpoint =
            endpoint.connect_timeout(
                Duration::from_secs(
                    CONNECTION_TIMEOUT_SECONDS
                )
            );


        // Limita anche l'attesa complessiva
        // dell'operazione di connessione.
        let connection_result =
            tokio::time::timeout(
                Duration::from_secs(
                    CONNECTION_TIMEOUT_SECONDS
                ),
                endpoint.connect(),
            )
            .await;


        let channel =
            match connection_result {

                // Connessione stabilita.
                Ok(Ok(channel)) => {

                    log::debug!(
                        "Connessione gRPC stabilita con {}",
                        server_address
                    );

                    channel
                }

                // Errore restituito da Tonic.
                Ok(Err(error)) => {

                    log::warn!(
                        "Connessione gRPC fallita verso {}: {:?}",
                        server_address,
                        error
                    );

                    return Err(
                        format!(
                            "Impossibile connettersi al server: {}",
                            error
                        )
                    );
                }

                // Timeout complessivo.
                Err(_) => {

                    log::warn!(
                        "Timeout connessione gRPC verso {} dopo {} secondi",
                        server_address,
                        CONNECTION_TIMEOUT_SECONDS
                    );

                    return Err(
                        format!(
                            "Connessione al server non riuscita entro {} secondi",
                            CONNECTION_TIMEOUT_SECONDS
                        )
                    );
                }
            };


        Ok(
            Self {
                channel,
            }
        )
    }


    // Crea un client gRPC privo di JWT.
    //
    // Da utilizzare per RPC pubbliche:
    // Register e Login.
    pub fn public_client(
        &self,
    ) -> PublicGrpcClient {

        GeoRuggineServiceClient::new(
            self.channel.clone()
        )
    }


    // Crea un client gRPC che aggiunge
    // automaticamente il JWT alle metadata.
    //
    // Verrà utilizzato per:
    // StartTrip
    // SendPosition
    // EndTrip
    // statistiche
    // messaggistica
    pub fn authenticated_client(
        &self,
        token: &str,
    ) -> Result<
        AuthenticatedGrpcClient,
        String,
    > {

        if token.trim().is_empty() {
            return Err(
                "Token JWT mancante"
                    .to_string()
            );
        }


        let interceptor =
            AuthInterceptor::new(
                token
            )?;


        Ok(
            GeoRuggineServiceClient::with_interceptor(
                self.channel.clone(),
                interceptor,
            )
        )
    }
}
