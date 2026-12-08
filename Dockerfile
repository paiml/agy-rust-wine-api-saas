# Build stage: compile a static-enough release binary.
FROM rust:1.99-slim-bookworm AS builder
WORKDIR /app

# Cache dependencies separately from the source code.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs \
    && cargo build --release && rm -rf src

COPY src ./src
COPY openapi.yaml ./
RUN touch src/main.rs src/lib.rs && cargo build --release

# Runtime stage: distroless, no shell, runs as non-root.
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=builder /app/target/release/wine-api /app/wine-api
COPY --chmod=0444 data/wine-ratings.csv /app/wine-ratings.csv

# The database is rebuilt from the CSV on startup. API keys live in it too,
# so they reset on redeploy: acceptable for an MVP, called out in the course.
ENV PORT=8080 \
    DATABASE_URL=sqlite:///tmp/wine.db \
    WINE_CSV=/app/wine-ratings.csv
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD ["/app/wine-api", "healthcheck"]
ENTRYPOINT ["/app/wine-api"]
