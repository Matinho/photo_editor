# The page, the server and the model runtime in one image.

FROM node:22-bookworm-slim AS web
WORKDIR /web
RUN corepack enable
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1.95-bookworm AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock frame-sizes.toml ./
COPY crates/ crates/
RUN cargo build --release --locked -p photo_editor_api

FROM debian:bookworm-slim AS runtime-library
ADD --checksum=sha256:8344d55f93d5bc5021ce342db50f62079daf39aaafb5d311a451846228be49b3 \
    https://github.com/microsoft/onnxruntime/releases/download/v1.22.0/onnxruntime-linux-x64-1.22.0.tgz /tmp/ort.tgz
RUN mkdir /opt/onnxruntime && tar -xzf /tmp/ort.tgz -C /opt/onnxruntime --strip-components=1

FROM debian:bookworm-slim
RUN useradd --uid 1000 --no-create-home app && mkdir /data && chown app /data
COPY --from=runtime-library /opt/onnxruntime/lib /opt/onnxruntime/lib
COPY --from=runtime-library /opt/onnxruntime/LICENSE /opt/onnxruntime/LICENSE
COPY --from=server /src/target/release/photo-editor-web /usr/local/bin/
COPY --from=web /web/dist /app/web
ENV PHOTO_EDITOR_DATA=/data \
    PHOTO_EDITOR_MODELS=/models \
    PHOTO_EDITOR_WEB=/app/web \
    PHOTO_EDITOR_BIND=0.0.0.0:8000 \
    ORT_DYLIB_PATH=/opt/onnxruntime/lib/libonnxruntime.so
USER app
EXPOSE 8000
CMD ["photo-editor-web"]
