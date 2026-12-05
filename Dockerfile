# syntax=docker/dockerfile:1

# -----------------------------------------------------------------------------
# Stage 1: the release binary
# -----------------------------------------------------------------------------
FROM rust:1-bookworm AS binary

WORKDIR /app

ENV CARGO_BUILD_BUILD_DIR=/app/target

COPY Cargo.toml Cargo.lock build.rs ./
COPY .cargo .cargo
COPY src src
COPY database database
COPY resources resources

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/campaigns /usr/local/bin/campaigns

# -----------------------------------------------------------------------------
# Stage 2: frontend assets (the route helpers are generated during the build)
# -----------------------------------------------------------------------------
FROM node:24-bookworm-slim AS assets

WORKDIR /app

COPY package.json package-lock.json .npmrc ./
RUN npm ci

COPY vite.config.ts tsconfig.json components.json ./
COPY resources resources
COPY public public

# The page title's app name is compiled into the assets, as the PHP image did by
# building with .env.example; override with --build-arg VITE_APP_NAME=...
ARG VITE_APP_NAME=Campaigns
ENV VITE_APP_NAME=${VITE_APP_NAME}

RUN npm run build

# -----------------------------------------------------------------------------
# Stage 3: runtime
# -----------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

WORKDIR /app

ENV CONTAINER_ROLE=app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    LOG_CHANNEL=stderr

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home /app --uid 10001 campaigns

COPY --from=binary /usr/local/bin/campaigns /usr/local/bin/campaigns
COPY --from=assets /app/public /app/public
COPY resources/views /app/resources/views
COPY --chmod=0755 docker/entrypoint.sh /usr/local/bin/entrypoint.sh

# Checkouts with a restrictive umask copy in files the runtime user can't read...
RUN chmod -R a+rX /app/public /app/resources \
    && mkdir -p storage/app storage/logs \
    && chown -R campaigns:campaigns /app/storage

USER campaigns

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/up || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
CMD ["campaigns"]
