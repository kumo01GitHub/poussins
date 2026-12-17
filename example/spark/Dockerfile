FROM rust:latest AS rust-toolchain

FROM apache/spark:4.2.0-python3

COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /bin/
COPY --from=rust-toolchain /usr/local/cargo /usr/local/cargo
COPY --from=rust-toolchain /usr/local/rustup /usr/local/rustup

USER root
WORKDIR /app

COPY . /app/

ENV CARGO_HOME=/usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup
ENV PATH=/usr/local/cargo/bin:$PATH

RUN apt-get update && \
    apt-get install -y --no-install-recommends \
        build-essential \
        software-properties-common && \
    add-apt-repository ppa:deadsnakes/ppa -y && \
    apt-get update && \
    apt-get install -y --no-install-recommends python3.14 python3.14-dev python3.14-venv && \
    update-alternatives --install /usr/bin/python3 python3 /usr/bin/python3.14 1 && \
    update-alternatives --set python3 /usr/bin/python3.14 && \
    rm -rf /var/lib/apt/lists/* && \
    uv pip install --python /usr/bin/python3.14 --system --no-cache .[spark]

USER spark
