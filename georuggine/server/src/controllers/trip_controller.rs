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
     */
    pub async fn handle_get_active_trip(
        &self,
        request: Request<GetActiveTripRequest>,
    ) -> Result<Response<GetActiveTripResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        /*
         * Prima controlliamo lo stato runtime.
         * Se il server conosce già il trip attivo,
         * possiamo restituirlo senza interrogare il DB.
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

        if let Some(trip_id) =
            runtime_trip_id
        {
            return Ok(
                Response::new(
                    GetActiveTripResponse {
                        active: true,
                        trip_id:
                            trip_id.to_string(),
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
                 * La posizione verrà aggiornata
                 * dal prossimo SendPosition.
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

                Ok(
                    Response::new(
                        GetActiveTripResponse {
                            active: true,
                            trip_id:
                                trip.id.to_string(),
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
         * Costruiamo uno stato candidato
         * senza modificare ancora quello
         * effettivamente mantenuto dal server.
         *
         * In questo modo, se PostgreSQL fallisce,
         * il runtime rimane invariato.
         */
        let (
            candidate_user,
            status,
            transition,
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
             * Cloniamo lo stato runtime.
             *
             * La copia verrà modificata per calcolare
             * il nuovo stato, mentre l'originale
             * rimane invariato fino al commit DB.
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
         *
         * Se una delle operazioni fallisce,
         * PostgreSQL effettua il rollback
         * dell'intero aggiornamento.
         */
        self.tracking_service
            .save_tracking_update(
                trip_id,
                data.latitude,
                data.longitude,
                new_status,
            )
            .await
            .map_err(|error| {
                Status::internal(
                    format!(
                        "Errore nel salvataggio dell'aggiornamento di tracking: {}",
                        error
                    )
                )
            })?;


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
             * Il trip deve essere ancora
             * quello per cui abbiamo appena
             * salvato l'aggiornamento.
             *
             * Se nel frattempo il trip è stato
             * terminato, non ripristiniamo
             * uno stato runtime ormai obsoleto.
             */
            if user.current_trip_id
                == Some(trip_id)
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