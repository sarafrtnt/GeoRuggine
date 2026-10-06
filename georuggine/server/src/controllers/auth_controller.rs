use tonic::{
    Request,
    Response,
    Status,
};

use proto::georuggine::{
    LoginRequest,
    LoginResponse,
    RegisterRequest,
    RegisterResponse,
};

use crate::services::auth_service::AuthError;

use super::georuggine_controller::GeoRuggineController;


impl GeoRuggineController {

    /*
     * REGISTER
     */
    pub async fn handle_register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let data =
            request.into_inner();


        let result =
            self.auth_service
                .register(
                    &data.username,
                    &data.password,
                )
                .await;


        match result {
            Ok(user) => {
                Ok(
                    Response::new(
                        RegisterResponse {
                            success: true,

                            message:
                                "Registrazione riuscita"
                                    .to_string(),

                            user_id:
                                user.id.to_string(),
                        }
                    )
                )
            }


            Err(
                AuthError::UsernameAlreadyExists
            ) => {
                Err(
                    Status::already_exists(
                        "Username già utilizzato"
                    )
                )
            }


            Err(
                AuthError::InvalidInput(
                    message
                )
            ) => {
                Err(
                    Status::invalid_argument(
                        message
                    )
                )
            }


            Err(error) => {
                Err(
                    Status::internal(
                        format!(
                            "Errore durante la registrazione: {}",
                            error
                        )
                    )
                )
            }
        }
    }


    /*
     * LOGIN
     */
    pub async fn handle_login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let data =
            request.into_inner();


        match self
            .auth_service
            .login(
                &data.username,
                &data.password,
            )
            .await
        {
            Ok(token) => {
                Ok(
                    Response::new(
                        LoginResponse {
                            token,
                        }
                    )
                )
            }


            Err(
                AuthError::InvalidCredentials
            ) => {
                Err(
                    Status::unauthenticated(
                        "Credenziali non valide"
                    )
                )
            }


            Err(error) => {
                Err(
                    Status::internal(
                        format!(
                            "Errore durante il login: {}",
                            error
                        )
                    )
                )
            }
        }
    }
}