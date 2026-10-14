use tonic::{
    Request,
    Response,
    Status,
};

use proto::georuggine::{
    Ack,
    EndTripRequest,
    GetActiveTripRequest,
    GetActiveTripResponse,
    PositionUpdate,
    StartTripRequest,
    StartTripResponse,
};

use crate::domain::state::Coordinate;

use super::georuggine_controller::GeoRuggineController;


impl GeoRuggineController {

    /*
     * Verifica che le coordinate ricevute
     * rappresentino una posizione geografica valida.
     *
     * Controlliamo sia i limiti geografici
     * sia eventuali NaN / infinito.
     *
     * PostgreSQL applicherà inoltre gli stessi
     * limiti tramite i CHECK definiti nello schema.
     */
    fn validate_coordinates(
        latitude: f64,
        longitude: f64,
    ) -> Result<(), Status> {
        if !latitude.is_finite()
            || !longitude.is_finite()
        {
            return Err(
                Status::invalid_argument(
                    "Latitudine e longitudine devono essere valori finiti"
                )
            );
        }

        if !(-90.0..=90.0)
            .contains(
                &latitude
            )
        {
            return Err(
                Status::invalid_argument(
                    "Latitudine non valida: deve essere compresa tra -90 e 90"
                )
            );
        }

        if !(-180.0..=180.0)
            .contains(
                &longitude
            )
        {
            return Err(
                Status::invalid_argument(
                    "Longitudine non valida: deve essere compresa tra -180 e 180"
                )
            );
        }

        Ok(())
    }


    /*
     * START TRIP
     */
    pub async fn handle_start_trip(
        &self,
        request: Request<StartTripRequest>,
    ) -> Result<Response<StartTripResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        /*
         * ------------------------------------------------
         * 1. CONTROLLO DELLO STATO RUNTIME
         * ------------------------------------------------
         *
         * Se il runtime conosce già un trip attivo,
         * non dobbiamo crearne o recuperane un altro.
         *
         * Soprattutto non dobbiamo chiamare
         * reset_for_new_trip(), perché perderemmo
         * posizione, stato e timer del trip corrente.
         */
        let runtime_trip_id = {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            user.current_trip_id
        };

        if let Some(
            trip_id
        ) = runtime_trip_id
        {
            return Ok(
                Response::new(
                    StartTripResponse {
                        success: false,

                        message:
                            "Esiste già un trip attivo per questo utente"
                                .to_string(),

                        /*
                         * Restituiamo comunque l'id
                         * del trip già attivo.
                         */
                        trip_id:
                            trip_id.to_string(),
                    }
                )
            );
        }

        /*
         * ------------------------------------------------
         * 2. CONTROLLO DEL DATABASE
         * ------------------------------------------------
         *
         * Il runtime è vuoto.
         *
         * Potrebbe trattarsi:
         *
         * - di un utente che non ha nessun trip;
         * - oppure di un server appena riavviato,
         *   mentre PostgreSQL contiene ancora
         *   un trip aperto.
         */
        let existing_trip =
            self.trip_service
                .get_active_trip(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nella ricerca del trip attivo: {}",
                            error
                        )
                    )
                })?;

        /*
         * ------------------------------------------------
         * 3. RECOVERY DOPO RESTART
         * ------------------------------------------------
         */
        if let Some(
            trip
        ) = existing_trip
        {
            {
                let mut state =
                    self.state
                        .lock()
                        .await;

                let user =
                    state.get_or_create_user(
                        user_id
                    );

                /*
                 * Nel tempo intercorso durante
                 * la query al DB un'altra richiesta
                 * potrebbe aver già ripristinato
                 * lo stesso trip.
                 *
                 * In quel caso non resettiamo
                 * nuovamente il runtime.
                 */
                if user.current_trip_id
                    .is_none()
                {
                    user.reset_for_new_trip(
                        trip.id
                    );
                }
            }

            println!(
                "Trip {} recuperato dal database per utente {}",
                trip.id,
                user_id
            );

            return Ok(
                Response::new(
                    StartTripResponse {
                        success: true,

                        message:
                            "Trip attivo recuperato correttamente"
                                .to_string(),

                        trip_id:
                            trip.id.to_string(),
                    }
                )
            );
        }

        /*
         * ------------------------------------------------
         * 4. TENTATIVO ATOMICO DI CREAZIONE
         * ------------------------------------------------
         *
         * Al momento del controllo precedente
         * il database non conteneva alcun trip.
         *
         * Tuttavia un'altra richiesta dello stesso
         * utente potrebbe arrivare esattamente
         * nello stesso momento.
         *
         * Il repository utilizza:
         *
         * ON CONFLICT (...) DO NOTHING
         *
         * quindi:
         *
         * Some(trip) -> questa richiesta lo ha creato;
         * None       -> un'altra richiesta lo ha creato.
         */
        let created_trip =
            self.trip_service
                .start_trip(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nella creazione del trip: {}",
                            error
                        )
                    )
                })?;

        /*
         * ------------------------------------------------
         * 5. QUESTA RICHIESTA HA CREATO IL TRIP
         * ------------------------------------------------
         */
        if let Some(
            trip
        ) = created_trip
        {
            {
                let mut state =
                    self.state
                        .lock()
                        .await;

                let user =
                    state.get_or_create_user(
                        user_id
                    );

                /*
                 * Un'altra richiesta concorrente
                 * potrebbe aver già sincronizzato
                 * il runtime.
                 *
                 * In quel caso non resettiamo
                 * posizione, stato e timer.
                 */
                if user.current_trip_id
                    .is_none()
                {
                    user.reset_for_new_trip(
                        trip.id
                    );
                }
            }

            println!(
                "Trip {} creato per utente {}",
                trip.id,
                user_id
            );

            return Ok(
                Response::new(
                    StartTripResponse {
                        success: true,

                        message:
                            "Trip iniziato correttamente"
                                .to_string(),

                        trip_id:
                            trip.id.to_string(),
                    }
                )
            );
        }

        /*
         * ------------------------------------------------
         * 6. RECOVERY DELLA RICHIESTA CONCORRENTE
         * ------------------------------------------------
         *
         * create_trip() ha restituito None.
         *
         * Significa che un'altra richiesta
         * ha creato un trip aperto tra:
         *
         * - il precedente SELECT;
         * - il nostro INSERT.
         *
         * Recuperiamo quindi il trip che
         * PostgreSQL ha mantenuto.
         */
        let trip =
            self.trip_service
                .get_active_trip(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel recupero del trip concorrente: {}",
                            error
                        )
                    )
                })?
                .ok_or_else(|| {
                    Status::internal(
                        "Trip attivo non trovato dopo il conflitto di creazione"
                    )
                })?;

        /*
         * Sincronizziamo il runtime soltanto
         * se nessun'altra richiesta lo ha già fatto.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            if user.current_trip_id
                .is_none()
            {
                user.reset_for_new_trip(
                    trip.id
                );
            }
        }

        println!(
            "Trip {} recuperato dopo richiesta concorrente per utente {}",
            trip.id,
            user_id
        );

        Ok(
            Response::new(
                StartTripResponse {
                    success: true,

                    message:
                        "Trip attivo recuperato correttamente"
                            .to_string(),

                    trip_id:
                        trip.id.to_string(),
                }
            )
        )
    }


    /*
     * GET ACTIVE TRIP
     *
     * Recupera l'eventuale trip ancora aperto
     * dell'utente autenticato.
     *
     * Questa operazione non crea nuovi trip:
     * serve al client per ricostruire il proprio
     * stato dopo una riconnessione o un riavvio.
     *
     * client_instance_id permette inoltre
     * di distinguere più istanze dello stesso
     * utente e determinare quale può produrre
     * il tracking.
     */
    pub async fn handle_get_active_trip(
        &self,
        request: Request<GetActiveTripRequest>,
    ) -> Result<Response<GetActiveTripResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        let data =
            request.into_inner();

        /*
         * Ogni processo Tauri possiede
         * un client_instance_id differente.
         */
        let client_instance_id =
            Self::parse_uuid(
                &data.client_instance_id,
                "client_instance_id",
            )?;

        /*
         * Prima controlliamo lo stato runtime.
         *
         * Oltre al trip_id restituiamo:
         * - se questa istanza può produrre coordinate;
         * - lo stato autorevole corrente;
         * - l'ultima posizione confermata dal server.
         *
         * In questo modo anche un'istanza in standby
         * può mostrare dati coerenti senza diventare
         * un secondo produttore di coordinate.
         */
        let runtime_trip = {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            user.current_trip_id
                .map(
                    |trip_id| {
                        let can_track =
                            match user
                                .tracking_owner_instance_id
                            {
                                Some(owner_id) =>
                                    owner_id
                                        == client_instance_id,

                                None =>
                                    true,
                            };

                        (
                            trip_id,
                            can_track,
                            user.current_status,
                            user.last_position,
                        )
                    }
                )
        };

        if let Some((
            trip_id,
            can_track,
            status,
            last_position,
        )) = runtime_trip
        {
            let (
                has_position,
                latitude,
                longitude,
            ) =
                match last_position {
                    Some(position) => {
                        (
                            true,
                            position.lat,
                            position.long,
                        )
                    }

                    None => {
                        (
                            false,
                            0.0,
                            0.0,
                        )
                    }
                };

            return Ok(
                Response::new(
                    GetActiveTripResponse {
                        active: true,

                        trip_id:
                            trip_id.to_string(),

                        can_track,

                        status:
                            status
                                .as_db_str()
                                .to_string(),

                        has_position,

                        latitude,

                        longitude,
                    }
                )
            );
        }

        /*
         * Se il runtime non contiene un trip,
         * controlliamo PostgreSQL.
         */
        let active_trip =
            self.trip_service
                .get_active_trip(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel recupero del trip attivo: {}",
                            error
                        )
                    )
                })?;

        match active_trip {
            Some(trip) => {
                /*
                 * Ricostruiamo anche lo stato runtime.
                 *
                 * Dopo un restart del server
                 * nessuna istanza possiede ancora
                 * il tracking. Finché non arriva
                 * una nuova posizione, lo stato
                 * runtime ricostruito è DISCONNECTED
                 * e non esiste ancora una posizione
                 * runtime valida da restituire.
                 */
                let (
                    status,
                    last_position,
                ) = {
                    let mut state =
                        self.state
                            .lock()
                            .await;

                    let user =
                        state.get_or_create_user(
                            user_id
                        );

                    if user.current_trip_id
                        .is_none()
                    {
                        user.reset_for_new_trip(
                            trip.id
                        );
                    }

                    (
                        user.current_status,
                        user.last_position,
                    )
                };

                let (
                    has_position,
                    latitude,
                    longitude,
                ) =
                    match last_position {
                        Some(position) => {
                            (
                                true,
                                position.lat,
                                position.long,
                            )
                        }

                        None => {
                            (
                                false,
                                0.0,
                                0.0,
                            )
                        }
                    };

                Ok(
                    Response::new(
                        GetActiveTripResponse {
                            active: true,

                            trip_id:
                                trip.id.to_string(),

                            can_track: true,

                            status:
                                status
                                    .as_db_str()
                                    .to_string(),

                            has_position,

                            latitude,

                            longitude,
                        }
                    )
                )
            }

            None => {
                Ok(
                    Response::new(
                        GetActiveTripResponse {
                            active: false,

                            trip_id:
                                String::new(),

                            can_track: false,

                            status:
                                "DISCONNECTED"
                                    .to_string(),

                            has_position: false,

                            latitude: 0.0,

                            longitude: 0.0,
                        }
                    )
                )
            }
        }
    }


    /*
     * SEND POSITION
     */
    pub async fn handle_send_position(
        &self,
        request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        let data =
            request.into_inner();

        /*
         * Validazione dello UUID del trip.
         */
        let trip_id =
            Self::parse_uuid(
                &data.trip_id,
                "trip_id",
            )?;

        /*
         * Validazione dello UUID dell'istanza client.
         */
        let client_instance_id =
            Self::parse_uuid(
                &data.client_instance_id,
                "client_instance_id",
            )?;

        /*
         * Validazione geografica.
         */
        Self::validate_coordinates(
            data.latitude,
            data.longitude,
        )?;

        let coordinate =
            Coordinate::new(
                data.latitude,
                data.longitude,
            );

        /*
         * Costruiamo uno stato candidato.
         *
         * L'ownership viene acquisita sotto lock
         * per impedire che due istanze possano
         * diventare owner contemporaneamente.
         */
        let (
            candidate_user,
            status,
            transition,
            acquired_ownership,
        ) = {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            /*
             * La posizione può essere associata
             * soltanto al trip runtime attivo
             * dell'utente autenticato.
             */
            match user.current_trip_id {

                Some(current_trip_id)
                    if current_trip_id
                        == trip_id =>
                {
                    /*
                     * Trip corretto:
                     * possiamo procedere.
                     */
                }

                Some(_) => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,

                                message:
                                    "Trip indicato non corrisponde a quello attivo per l'utente"
                                        .to_string(),
                            }
                        )
                    );
                }

                None => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,

                                message:
                                    "L'utente non ha un trip attivo"
                                        .to_string(),
                            }
                        )
                    );
                }
            }

            /*
             * Gestione ownership del tracking.
             *
             * La prima istanza che invia una posizione
             * acquisisce il diritto di produrre
             * coordinate per il trip.
             *
             * Finché quell'istanza rimane attiva,
             * le altre istanze dello stesso utente
             * non possono salvare posizioni.
             */
            let acquired_ownership =
                match user.tracking_owner_instance_id {

                    Some(owner_id)
                        if owner_id
                            != client_instance_id =>
                    {
                        return Ok(
                            Response::new(
                                Ack {
                                    success: false,

                                    message:
                                        "Tracking già gestito da un'altra istanza client"
                                            .to_string(),
                                }
                            )
                        );
                    }

                    Some(_) =>
                        false,

                    None => {
                        user.tracking_owner_instance_id =
                            Some(client_instance_id);

                        true
                    }
                };

            /*
             * Cloniamo lo stato runtime dopo
             * l'eventuale acquisizione della ownership.
             */
            let mut candidate_user =
                user.clone();

            let (
                status,
                transition,
            ) =
                candidate_user
                    .update_position_with_transition(
                        coordinate
                    );

            (
                candidate_user,
                status,
                transition,
                acquired_ownership,
            )
        };

        /*
         * Se è avvenuta una vera transizione,
         * ricaviamo il valore canonico previsto
         * dal database:
         *
         * MOVING
         * STOPPED
         * DISCONNECTED
         */
        let new_status =
            transition
                .as_ref()
                .map(
                    |transition| {
                        transition
                            .to
                            .as_db_str()
                    }
                );

        /*
         * Posizione ed eventuale status_event
         * vengono salvati nella stessa transaction.
         */
        let save_result =
            self.tracking_service
                .save_tracking_update(
                    trip_id,
                    data.latitude,
                    data.longitude,
                    new_status,
                )
                .await;

        if let Err(error) = save_result {
            /*
             * Se questa richiesta aveva appena
             * acquisito la ownership e il salvataggio
             * fallisce, la liberiamo nuovamente.
             */
            if acquired_ownership {
                let mut state =
                    self.state
                        .lock()
                        .await;

                let user =
                    state.get_or_create_user(
                        user_id
                    );

                if user.current_trip_id
                    == Some(trip_id)
                    && user.tracking_owner_instance_id
                        == Some(client_instance_id)
                {
                    user.tracking_owner_instance_id =
                        None;
                }
            }

            return Err(
                Status::internal(
                    format!(
                        "Errore nel salvataggio dell'aggiornamento di tracking: {}",
                        error
                    )
                )
            );
        }

        /*
         * Solo dopo il commit PostgreSQL
         * rendiamo definitivo il nuovo
         * stato runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            /*
             * Il trip e la ownership devono essere
             * ancora quelli della richiesta appena
             * salvata.
             */
            if user.current_trip_id
                == Some(trip_id)
                && user.tracking_owner_instance_id
                    == Some(client_instance_id)
            {
                *user =
                    candidate_user;
            }
        }

        /*
         * Logghiamo soltanto le vere transizioni.
         */
        if let Some(
            transition
        ) = transition
        {
            println!(
                "Cambio stato user_id {}: {:?} -> {:?}",
                user_id,
                transition.from,
                transition.to
            );
        }

        println!(
            "Posizione ricevuta - user_id: {}, trip_id: {}, lat: {}, long: {}, stato: {:?}",
            user_id,
            trip_id,
            data.latitude,
            data.longitude,
            status
        );

        Ok(
            Response::new(
                Ack {
                    success: true,

                    message:
                        format!(
                            "Posizione ricevuta. Stato: {:?}",
                            status
                        ),
                }
            )
        )
    }


    /*
     * END TRIP
     */
    pub async fn handle_end_trip(
        &self,
        request: Request<EndTripRequest>,
    ) -> Result<Response<Ack>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        let data =
            request.into_inner();

        let trip_id =
            Self::parse_uuid(
                &data.trip_id,
                "trip_id",
            )?;

        /*
         * Verifica del trip runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            match user.current_trip_id {

                Some(current_trip_id)
                    if current_trip_id
                        == trip_id =>
                {
                    /*
                     * Trip corretto.
                     */
                }

                Some(_) => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,

                                message:
                                    "Trip indicato non corrisponde a quello attivo per l'utente"
                                        .to_string(),
                            }
                        )
                    );
                }

                None => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,

                                message:
                                    "L'utente non ha un trip attivo"
                                        .to_string(),
                            }
                        )
                    );
                }
            }
        }

        /*
         * Chiusura persistente del trip.
         *
         * Il runtime non viene pulito
         * finché PostgreSQL non conferma
         * la chiusura.
         *
         * PostgreSQL verifica inoltre
         * che il trip appartenga davvero
         * all'utente autenticato.
         */
        let closed_trip =
            self.trip_service
                .end_trip(
                    trip_id,
                    user_id,
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nella chiusura del trip: {}",
                            error
                        )
                    )
                })?;

        if closed_trip.is_none() {
            return Ok(
                Response::new(
                    Ack {
                        success: false,

                        message:
                            "Trip non trovato, non appartenente all'utente o già terminato"
                                .to_string(),
                    }
                )
            );
        }

        /*
         * PostgreSQL ha confermato
         * la chiusura del trip.
         *
         * Puliamo quindi completamente:
         *
         * - current_trip_id;
         * - posizione precedente;
         * - stato;
         * - timer runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            user.reset_after_trip();
        }

        println!(
            "Trip {} terminato per utente {}",
            trip_id,
            user_id
        );

        Ok(
            Response::new(
                Ack {
                    success: true,

                    message:
                        "Trip terminato correttamente"
                            .to_string(),
                }
            )
        )
    }
}

/*
 * STORICO VIAGGI - ELENCO PAGINATO
 * I metodi sul viaggio corrente non sono modificati.
 */
impl GeoRuggineController {
    pub async fn handle_get_my_trip_history(
        &self,
        request: Request<proto::georuggine::GetMyTripHistoryRequest>,
    ) -> Result<Response<proto::georuggine::GetMyTripHistoryResponse>, Status> {
        use proto::georuggine::{GetMyTripHistoryResponse, TripHistoryItem};

        let user_id = self.get_user_id_from_request(&request)?;
        let data = request.into_inner();

        let limit = if data.limit == 0 {
            20_i64
        } else {
            i64::from(data.limit).min(50)
        };

        let offset = i64::try_from(data.offset)
            .map_err(|_| Status::invalid_argument("Offset troppo grande"))?;

        let trips = self.trip_service
            .get_completed_trips(user_id, limit, offset)
            .await
            .map_err(|error| {
                eprintln!("Errore recupero storico viaggi: {}", error);
                Status::internal("Impossibile recuperare lo storico viaggi")
            })?;

        let total_count = self.trip_service
            .count_completed_trips(user_id)
            .await
            .map_err(|error| {
                eprintln!("Errore conteggio viaggi: {}", error);
                Status::internal("Impossibile contare i viaggi")
            })?;

        let items = trips
            .into_iter()
            .filter_map(|trip| {
                let end_time = trip.end_time?;
                let duration_secs = (end_time - trip.start_time)
                    .num_seconds()
                    .max(0) as u64;

                Some(TripHistoryItem {
                    trip_id: trip.id.to_string(),
                    start_time: trip.start_time.timestamp(),
                    end_time: end_time.timestamp(),
                    duration_secs,
                })
            })
            .collect();

        Ok(Response::new(GetMyTripHistoryResponse {
            trips: items,
            total_count: total_count.max(0) as u64,
        }))
    }
}
