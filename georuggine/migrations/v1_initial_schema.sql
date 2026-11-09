DROP TABLE IF EXISTS message CASCADE;
DROP TABLE IF EXISTS status_event CASCADE;
DROP TABLE IF EXISTS user_positions CASCADE;
DROP TABLE IF EXISTS trip CASCADE;
DROP TABLE IF EXISTS users CASCADE;

CREATE EXTENSION IF NOT EXISTS "pgcrypto";


-- =========================================================
-- USERS
-- =========================================================

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    username VARCHAR(50) NOT NULL UNIQUE,

    password_hash VARCHAR(255) NOT NULL,

    role VARCHAR(20) NOT NULL DEFAULT 'DRIVER',

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_users_username_not_blank
        CHECK (BTRIM(username) <> ''),

    CONSTRAINT chk_users_role
        CHECK (role IN ('DRIVER', 'ADMIN'))
);


-- =========================================================
-- TRIP
-- =========================================================

CREATE TABLE trip (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    client_id UUID NOT NULL
        REFERENCES users(id)
        ON DELETE CASCADE,

    start_time TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    end_time TIMESTAMPTZ,

    CONSTRAINT chk_trip_time_order
        CHECK (
            end_time IS NULL
            OR end_time >= start_time
        )
);


-- Un utente può avere al massimo un trip ancora aperto.
CREATE UNIQUE INDEX idx_one_open_trip_per_user
    ON trip(client_id)
    WHERE end_time IS NULL;


-- =========================================================
-- POSITIONS
-- =========================================================

CREATE TABLE user_positions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    trip_id UUID NOT NULL
        REFERENCES trip(id)
        ON DELETE CASCADE,

    latitude DOUBLE PRECISION NOT NULL,

    longitude DOUBLE PRECISION NOT NULL,

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_position_latitude
        CHECK (
            latitude >= -90.0
            AND latitude <= 90.0
        ),

    CONSTRAINT chk_position_longitude
        CHECK (
            longitude >= -180.0
            AND longitude <= 180.0
        )
);


-- =========================================================
-- STATUS EVENTS
-- =========================================================

CREATE TABLE status_event (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    trip_id UUID NOT NULL
        REFERENCES trip(id)
        ON DELETE CASCADE,

    status VARCHAR(20) NOT NULL,

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_status_event_status
        CHECK (
            status IN (
                'DISCONNECTED',
                'MOVING',
                'STOPPED'
            )
        )
);


-- =========================================================
-- MESSAGES
-- =========================================================

CREATE TABLE message (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    sender_id UUID
        REFERENCES users(id)
        ON DELETE RESTRICT,

    receiver_id UUID
        REFERENCES users(id)
        ON DELETE RESTRICT,

    content TEXT NOT NULL,

    is_broadcast BOOLEAN NOT NULL DEFAULT FALSE,

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_message_content_not_blank
        CHECK (BTRIM(content) <> ''),

    /*
     * Sono ammessi soltanto tre tipi di messaggio:
     *
     * 1. utente -> server
     *    sender_id != NULL
     *    receiver_id = NULL
     *    is_broadcast = FALSE
     *
     * 2. server -> singolo utente
     *    sender_id = NULL
     *    receiver_id != NULL
     *    is_broadcast = FALSE
     *
     * 3. server -> broadcast
     *    sender_id = NULL
     *    receiver_id = NULL
     *    is_broadcast = TRUE
     */
    CONSTRAINT chk_message_direction
        CHECK (
            (
                sender_id IS NOT NULL
                AND receiver_id IS NULL
                AND is_broadcast = FALSE
            )
            OR
            (
                sender_id IS NULL
                AND receiver_id IS NOT NULL
                AND is_broadcast = FALSE
            )
            OR
            (
                sender_id IS NULL
                AND receiver_id IS NULL
                AND is_broadcast = TRUE
            )
        )
);


-- =========================================================
-- INDEXES
-- =========================================================

CREATE INDEX idx_trip_client
    ON trip(client_id);

CREATE INDEX idx_positions_trip_timestamp
    ON user_positions(trip_id, created_at);

CREATE INDEX idx_status_trip_timestamp
    ON status_event(trip_id, created_at);

CREATE INDEX idx_message_receiver_timestamp
    ON message(receiver_id, created_at);

CREATE INDEX idx_message_sender_timestamp
    ON message(sender_id, created_at);