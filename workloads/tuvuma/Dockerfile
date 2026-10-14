FROM node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212 AS web
WORKDIR /app/web-client
COPY web-client/package*.json ./
RUN --mount=type=secret,id=proxy_ca \
    set -eu; \
    if [ -s /run/secrets/proxy_ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/proxy_ca; fi; \
    npm ci
COPY web-client/ ./
RUN npm run build

FROM node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212 AS server
WORKDIR /app/server
COPY server/package*.json ./
RUN --mount=type=secret,id=proxy_ca \
    set -eu; \
    if [ -s /run/secrets/proxy_ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/proxy_ca; fi; \
    npm ci
COPY server/build.mjs ./
COPY server/src ./src
RUN npm run build && npm prune --omit=dev --ignore-scripts && npm cache clean --force

FROM server AS artifact-files
RUN rm -rf /app/server/node_modules/.bin

FROM scratch AS artifact
COPY --from=artifact-files /app/server/dist /server/dist
COPY --from=artifact-files /app/server/node_modules /server/node_modules
COPY --from=web /app/web-client/dist /web-client/dist

FROM node:26.9.0-bookworm-slim@sha256:582460f614631b59b824ac6020533b9bf339c7fdf3a6d7db31abb6b4065f0212
WORKDIR /app/server
COPY --from=server /app/server/dist ./dist
COPY --from=server /app/server/node_modules ./node_modules
COPY --from=web /app/web-client/dist /app/web-client/dist
RUN ln -s /app/server/dist/tuvuma-server /usr/local/bin/tuvuma-server
ENV WEB_DIST_DIR=/app/web-client/dist
USER 1000:1000
EXPOSE 9340
CMD ["tuvuma-server"]
