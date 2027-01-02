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
# `quick`, bien plus rapide à compiler, pour l'image que dev se construit.
ARG CARGO_PROFILE=release
# Ces deux caches restent sur la machine qui construit : les dépendances n'y sont
# compilées qu'une fois. cargo se fie aux dates, et un fichier revenu à un ancien
# contenu garde ici son ancienne date : sans `touch`, le programme d'avant
# resterait. Le programme est sorti du cache, qui n'est pas dans l'image.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,sharing=locked \
    find crates web/dist -type f -exec touch {} + \
    && cargo build --profile $CARGO_PROFILE --locked --bin crm \
    && cp target/$CARGO_PROFILE/crm /usr/local/bin/crm

FROM debian:trixie-slim AS tools
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl
COPY docker/tools.sh .
RUN ./tools.sh /usr/local/bin

FROM debian:trixie-slim
# ca-certificates : pour joindre les services de connexion externes.
# postgresql-client : Greenmask s'en sert pour lire et remplir les bases. Il en
# faut un de la même version que chaque serveur : 17 vient de Debian, 16 de
# l'image officielle, qui a la même Debian.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates postgresql-client \
    && rm -rf /var/lib/apt/lists/*
COPY --from=postgres:16-trixie /usr/lib/postgresql/16/bin/pg_dump \
    /usr/lib/postgresql/16/bin/pg_restore /usr/lib/postgresql/16/bin/
ENV PATH=/usr/lib/postgresql/16/bin:/usr/lib/postgresql/17/bin:$PATH
RUN pg_restore --version | grep --fixed-strings ' 16.' \
    && /usr/lib/postgresql/17/bin/pg_restore --version | grep --fixed-strings ' 17.'
COPY --from=tools /usr/local/bin/supabase /usr/local/bin/greenmask /usr/local/bin/
COPY --from=server /usr/local/bin/crm /usr/local/bin/crm
# Un volume neuf monté sur un de ces dossiers garde ce propriétaire.
RUN install -d -o nobody -g nogroup -m 700 /var/lib/crm/backups /var/lib/crm/files
USER nobody
ENV CRM_LISTEN=0.0.0.0:3000 CRM_BACKUPS=/var/lib/crm/backups CRM_FILES=/var/lib/crm/files
EXPOSE 3000
# Reçoit directement l'ordre d'arrêt, et termine les requêtes en cours.
ENTRYPOINT ["crm"]
CMD ["serve"]
