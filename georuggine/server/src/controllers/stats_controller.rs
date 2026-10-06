use tonic::{Request, Response, Status};

use proto::georuggine::{
    StatsRequest,
    StatsResponse,
    TrajectoryPoint,
    UserStatsRequest,
};

use crate::domain::stats::TimeRange;

use super::georuggine_controller::GeoRuggineController;


impl GeoRuggineController {

    /*
     * Conversione dal valore protobuf
     * al TimeRange interno.
     *
     * .proto:
     *
     * 0 = UNSPECIFIED
     * 1 = DAY
     * 2 = WEEK
     * 3 = MONTH
     */
    fn parse_stats_range(
        value: i32,
    ) -> Result<TimeRange, Status> {
        match value {
            1 => Ok(TimeRange::Day),
            2 => Ok(TimeRange::Week),
            3 => Ok(TimeRange::Month),

            _ => Err(
                Status::invalid_argument(
                    "Specificare DAY, WEEK oppure MONTH"
                )
            ),
        }
    }


    /*
     * GET MY STATS
     */
    pub async fn handle_get_my_stats(
        &self,
        request: Request<StatsRequest>,
    ) -> Result<Response<StatsResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;


        let data =
            request.into_inner();


        let range =
            Self::parse_stats_range(
                data.range
            )?;


        let analysis =
            self.stats_service
                .get_user_stats(
                    user_id,
                    range,
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel calcolo delle statistiche: {}",
                            error
                        )
                    )
                })?;


        let trajectory =
            analysis
                .trajectory
                .into_iter()
                .map(|position| {
                    TrajectoryPoint {
                        trip_id:
                            position
                                .trip_id
                                .to_string(),

                        latitude:
                            position.latitude,

                        longitude:
                            position.longitude,

                        timestamp:
                            position
                                .created_at
                                .timestamp(),
                    }
                })
                .collect();


        Ok(
            Response::new(
                StatsResponse {
                    success: true,

                    message:
                        "Statistiche calcolate correttamente"
                            .to_string(),

                    total_distance_km:
                        analysis
                            .stats
                            .total_distance_km,

                    average_speed_kmh:
                        analysis
                            .stats
                            .average_speed_kmh,

                    movement_duration_secs:
                        analysis
                            .stats
                            .movement_duration_secs,

                    pause_duration_secs:
                        analysis
                            .stats
                            .pause_duration_secs,

                    trajectory,
                }
            )
        )
    }


    /*
     * GET USER STATS
     */
    pub async fn handle_get_user_stats(
        &self,
        request: Request<UserStatsRequest>,
    ) -> Result<Response<StatsResponse>, Status> {
        /*
         * Per ora verifichiamo che
         * il richiedente sia autenticato.
         *
         * La gestione di un vero ruolo admin
         * verrà eventualmente aggiunta
         * nella fase di rifinitura.
         */
        let _requesting_user_id =
            self.get_user_id_from_request(
                &request
            )?;


        let data =
            request.into_inner();


        let requested_user_id =
            Self::parse_uuid(
                &data.user_id,
                "user_id",
            )?;


        let range =
            Self::parse_stats_range(
                data.range
            )?;


        let analysis =
            self.stats_service
                .get_user_stats(
                    requested_user_id,
                    range,
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel calcolo delle statistiche: {}",
                            error
                        )
                    )
                })?;


        let trajectory =
            analysis
                .trajectory
                .into_iter()
                .map(|position| {
                    TrajectoryPoint {
                        trip_id:
                            position
                                .trip_id
                                .to_string(),

                        latitude:
                            position.latitude,

                        longitude:
                            position.longitude,

                        timestamp:
                            position
                                .created_at
                                .timestamp(),
                    }
                })
                .collect();


        Ok(
            Response::new(
                StatsResponse {
                    success: true,

                    message:
                        "Statistiche utente calcolate correttamente"
                            .to_string(),

                    total_distance_km:
                        analysis
                            .stats
                            .total_distance_km,

                    average_speed_kmh:
                        analysis
                            .stats
                            .average_speed_kmh,

                    movement_duration_secs:
                        analysis
                            .stats
                            .movement_duration_secs,

                    pause_duration_secs:
                        analysis
                            .stats
                            .pause_duration_secs,

                    trajectory,
                }
            )
        )
    }
}