#!/usr/bin/env sh
set -eu

ROLE="${CONTAINER_ROLE:-app}"

log() {
    printf '%s\n' "[entrypoint] $*"
}

cd /app
mkdir -p storage/app storage/logs

# Installs upgraded from the PHP image keep LOG_CHANNEL=stack (or single), which this
# application rejects; container logs go to stderr either way...
case "${LOG_CHANNEL:-stderr}" in
    stderr|stdout|daily|laravel-cloud-socket) ;;
    *)
        log "LOG_CHANNEL=${LOG_CHANNEL} is a PHP log channel; using stderr."
        export LOG_CHANNEL=stderr
        ;;
esac

if [ -z "${APP_KEY:-}" ]; then
    log "APP_KEY is empty. Set it in .env before starting."
    log "Generate one with:  echo \"base64:\$(openssl rand -base64 32)\""
    exit 1
fi

# Only the app container migrates; the queue and scheduler wait for it through
# compose's service_healthy dependency...
if [ "$ROLE" = "app" ]; then
    log "Running migrations..."
    i=0
    until campaigns migrate --force; do
        i=$((i + 1))
        if [ "$i" -ge 30 ]; then
            log "Migrations did not run; is the database reachable?"
            exit 1
        fi
        sleep 2
    done
fi

log "Starting (${ROLE}): $*"
exec "$@"
