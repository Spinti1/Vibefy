# Source-access probe only: no HTTP server, accounts or persistent music storage.
FROM node:22-bookworm-slim
ENV NODE_ENV=production
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --omit=dev --ignore-scripts --no-audit --no-fund && npm cache clean --force
COPY --chown=node:node source.mjs probe.mjs ./
USER node
CMD ["node", "probe.mjs"]
