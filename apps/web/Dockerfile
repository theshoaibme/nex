# Build from repository root: docker build -f apps/web/Dockerfile .
FROM oven/bun:1 AS builder
WORKDIR /app
COPY package.json bun.lock ./
COPY apps/web/package.json apps/web/package.json
COPY apps/core/package.json apps/core/package.json
COPY packages/nex-core/package.json packages/nex-core/package.json
COPY packages/nex-hal/package.json packages/nex-hal/package.json
COPY packages/nex-health/package.json packages/nex-health/package.json
COPY packages/nex-mem/package.json packages/nex-mem/package.json
COPY packages/nex-net/package.json packages/nex-net/package.json
COPY packages/nex-sec/package.json packages/nex-sec/package.json
COPY packages/nex-store/package.json packages/nex-store/package.json
RUN bun install --frozen-lockfile
COPY apps/web apps/web
RUN cd apps/web && bun run build

FROM nginx:alpine
COPY --from=builder /app/apps/web/dist /usr/share/nginx/html
COPY apps/web/nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
