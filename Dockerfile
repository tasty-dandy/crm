# Les écrans, puis le programme qui les contient.
FROM node:22-slim AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web .
RUN npm run build

FROM rust:1-slim-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
COPY --from=web /src/web/dist web/dist
RUN cargo build --release --locked --bin crm

FROM debian:trixie-slim
# Pour joindre les services de connexion externes.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=server /src/target/release/crm /usr/local/bin/crm
USER nobody
ENV CRM_LISTEN=0.0.0.0:3000
EXPOSE 3000
# Reçoit directement l'ordre d'arrêt, et termine les requêtes en cours.
ENTRYPOINT ["crm"]
CMD ["serve"]
