# Giao diện Next.js cho SQL Judge.
FROM node:20-alpine AS builder
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

# Biến NEXT_PUBLIC_* được nhúng vào mã lúc build, đổi thì phải build lại.
ARG NEXT_PUBLIC_API_MODE=mock
ARG NEXT_PUBLIC_AXUM_URL=http://localhost:8080
ENV NEXT_PUBLIC_API_MODE=$NEXT_PUBLIC_API_MODE \
    NEXT_PUBLIC_AXUM_URL=$NEXT_PUBLIC_AXUM_URL \
    NEXT_TELEMETRY_DISABLED=1

COPY . .
# public/ có thể không có trong repo (git không lưu thư mục rỗng) nhưng stage sau cần copy nó.
RUN mkdir -p public && npm run build && npm prune --omit=dev

FROM node:20-alpine AS runtime
WORKDIR /app
ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1

COPY --from=builder --chown=node:node /app/package.json ./package.json
COPY --from=builder --chown=node:node /app/next.config.mjs ./next.config.mjs
COPY --from=builder --chown=node:node /app/node_modules ./node_modules
COPY --from=builder --chown=node:node /app/public ./public
COPY --from=builder --chown=node:node /app/.next ./.next

USER node
EXPOSE 3000
CMD ["node_modules/.bin/next", "start", "-H", "0.0.0.0", "-p", "3000"]
