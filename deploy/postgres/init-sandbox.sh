#!/bin/bash
set -e

# Provision dedicated isolated sandbox user and database for PostgreSQL grading
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<-EOSQL
    DO \$\$
    BEGIN
        IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = 'sqljudge_sandbox') THEN
            CREATE USER sqljudge_sandbox WITH PASSWORD '${POSTGRES_SANDBOX_PASSWORD:-DoiMatKhauPgSandbox-2026}';
        END IF;
    END
    \$\$;

    SELECT 'CREATE DATABASE sqljudge_sandbox OWNER sqljudge_sandbox'
    WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'sqljudge_sandbox')\gexec

    GRANT ALL PRIVILEGES ON DATABASE sqljudge_sandbox TO sqljudge_sandbox;
EOSQL
