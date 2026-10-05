use argon2::{
    password_hash::{
        phc::PasswordHash,
        PasswordHasher,
        PasswordVerifier,
    },
    Argon2,
};

pub fn hash_password(
    password: &str,
) -> Result<String, argon2::password_hash::Error> {
    let argon2 = Argon2::default();

    let hash = argon2
        .hash_password(password.as_bytes())?
        .to_string();

    Ok(hash)
}

pub fn verify_password(
    password: &str,
    stored_hash: &str,
) -> Result<bool, argon2::password_hash::Error> {
    let parsed_hash = PasswordHash::new(stored_hash)?;

    let argon2 = Argon2::default();

    Ok(
        argon2
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify_correctly() {
        let password = "password123";

        let hash = hash_password(password)
            .expect("Hashing fallito");

        let valid = verify_password(password, &hash)
            .expect("Verifica fallita");

        assert!(valid);
    }

    #[test]
    fn wrong_password_is_rejected() {
        let hash = hash_password("password_corretta")
            .expect("Hashing fallito");

        let valid = verify_password(
            "password_sbagliata",
            &hash,
        )
        .expect("Verifica fallita");

        assert!(!valid);
    }
}