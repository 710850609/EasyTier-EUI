# EasyTier-EUI Rust headless runtime image (Linux musl static eui + bundled EasyTier core).
# Designed for the release artifacts produced by rust-build.yml's build-eui job.

FROM alpine:3.20

LABEL org.opencontainers.image.source="https://github.com/710850609/EasyTier-EUI"
LABEL org.opencontainers.image.description="EasyTier-EUI - Web-based GUI for EasyTier"

RUN apk add --no-cache ca-certificates curl tzdata

WORKDIR /app

COPY eui /app/eui
COPY core/ /app/core/

RUN chmod +x /app/eui /app/core/easytier-core /app/core/easytier-cli \
    && mkdir -p /app/data /app/logs /app/config

VOLUME ["/app/config", "/app/logs"]

ENV EUI_HOST=0.0.0.0 \
    EUI_HOME=/app \
    PORT=5666

EXPOSE 5666

# Keep legacy docker-compose `PORT` support while mapping it to Rust's EUI_PORT.
ENTRYPOINT ["sh", "-c", "export EUI_PORT=\"${EUI_PORT:-${PORT:-5666}}\"; exec /app/eui serve"]
