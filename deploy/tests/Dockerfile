# Rien n'est monté depuis la machine : le code et le script de la base entrent
# dans les images. Komodo range le dépôt dans un volume, à un chemin que Docker
# ne retrouverait pas.
FROM postgres:16 AS base
COPY docker/init.sql /docker-entrypoint-initdb.d/init.sql

FROM rust:1-trixie AS tests
RUN rustup component add clippy rustfmt && rustup target add wasm32v1-none
COPY --from=node:22-trixie /usr/local/bin/node /usr/local/bin/node
COPY --from=node:22-trixie /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
RUN apt-get update \
    && apt-get install -y --no-install-recommends postgresql-client python3 rsync \
    && rm -rf /var/lib/apt/lists/*
# Les deux versions de PostgreSQL, comme dans l'image du CRM.
COPY --from=postgres:16-trixie /usr/lib/postgresql/16/bin/pg_dump \
    /usr/lib/postgresql/16/bin/pg_restore /usr/lib/postgresql/16/bin/
ENV PATH=/usr/lib/postgresql/16/bin:/usr/lib/postgresql/17/bin:$PATH
COPY docker/tools.sh /tmp/tools.sh
RUN /tmp/tools.sh /usr/local/bin
# Le navigateur, dans la version que demande web/package-lock.json.
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
WORKDIR /outils
COPY web/package.json web/package-lock.json ./
RUN npm ci && npx playwright install --with-deps chromium && rm -rf node_modules
WORKDIR /src
# En dernier : lui seul change à chaque push, les outils restent en cache.
COPY . /depot
