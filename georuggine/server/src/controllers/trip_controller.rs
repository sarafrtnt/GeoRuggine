use tonic::{Request, Response, Status};

use proto::georuggine::{
    Ack,
    EndTripRequest,
    PositionUpdate,
    StartTripRequest,
    StartTripResponse,
};

use crate::domain::state::Coordinate;

use super::georuggine_controller::GeoRuggineController;


impl GeoRuggineController {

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
         * Verifica che non esista già
         * un trip attivo.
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


            if user
                .current_trip_id
                .is_some()
            {
                return Ok(
                    Response::new(
                        StartTripResponse {
                            success: false,

                            message:
                                "Esiste già un trip attivo per questo utente"
                                    .to_string(),

                            trip_id:
                                String::new(),
                        }
                    )
                );
            }
        }


        /*
         * Creazione persistente del trip.
         */
        let trip =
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
         * Aggiornamento stato runtime.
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


            user.current_trip_id =
                Some(trip.id);
        }


        println!(
            "Trip {} creato per utente {}",
            trip.id,
            user_id
        );


        Ok(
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
        )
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


        let trip_id =
            Self::parse_uuid(
                &data.trip_id,
                "trip_id",
            )?;


        let coordinate =
            Coordinate::new(
                data.latitude,
                data.longitude,
            );


        /*
         * Aggiornamento della macchina
         * a stati runtime.
         *
         * Il lock viene rilasciato prima
         * delle operazioni DB.
         */
        let (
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


            match user.current_trip_id {
                Some(current_trip_id)
                    if current_trip_id
                        == trip_id =>
                {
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


            user
                .update_position_with_transition(
                    coordinate
                )
        };


        /*
         * Persistenza della posizione.
         */
        self.tracking_service
            .save_position(
                trip_id,
                data.latitude,
                data.longitude,
            )
            .await
            .map_err(|error| {
                Status::internal(
                    format!(
                        "Errore nel salvataggio della posizione: {}",
                        error
                    )
                )
            })?;


        /*
         * Persistiamo lo stato solamente
         * quando avviene una transizione.
         */
        if let Some(transition) =
            transition
        {
            let new_status =
                format!(
                    "{:?}",
                    transition.to
                );


            self.tracking_service
                .save_status_event(
                    trip_id,
                    &new_status,
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel salvataggio dello stato: {}",
                            error
                        )
                    )
                })?;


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
         */
        let closed_trip =
            self.trip_service
                .end_trip(
                    trip_id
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
                            "Trip non trovato o già terminato"
                                .to_string(),
                    }
                )
            );
        }


        /*
         * Pulizia stato runtime.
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


            user.current_trip_id =
                None;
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