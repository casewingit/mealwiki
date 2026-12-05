# Stage 1: Build React 19 + TypeScript + Vite 6 + Tailwind CSS v4 frontend
FROM node:22-alpine AS frontend-builder
WORKDIR /build
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust Axum + SQLite backend
FROM rust:1-slim-bookworm AS backend-builder
WORKDIR /build/backend
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs \
    && cargo build --release \
    && rm -rf src

COPY backend/src ./src
COPY frontend/src/constants/brand.json /build/frontend/src/constants/brand.json
RUN touch src/main.rs && cargo build --release

# Stage 3: Minimal hardened runtime
FROM debian:bookworm-slim AS runtime

ENV TZ=Asia/Seoul \
    APP_PORT=8000 \
    DATABASE_PATH=/app/data/mealwiki.db \
    MEALWIKI_STATIC_DIR=/app/static \
    MEALWIKI_AFFILIATES_PATH=/app/config/affiliates.json

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates tzdata curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd -g 1000 appgroup \
    && useradd -u 1000 -g 1000 -m -s /usr/sbin/nologin appuser

WORKDIR /app

COPY --from=backend-builder /build/backend/target/release/mealwiki-backend /app/mealwiki-backend
COPY --from=frontend-builder /build/dist /app/static
COPY config /app/config
RUN mkdir -p /app/data && chown -R 1000:1000 /app

USER 1000:1000
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8000/api/health || exit 1

CMD ["/app/mealwiki-backend"]
