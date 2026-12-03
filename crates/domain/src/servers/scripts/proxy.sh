set -eu

docker rm -f ferrodock-traefik >/dev/null 2>&1 || true
[ "$1" = on ] || exit 0

docker run -d \
    --name ferrodock-traefik \
    --restart unless-stopped \
    --network ferrodock-network \
    --label com.docker.compose.project=ferrodock \
    --label com.docker.compose.service=traefik \
    --security-opt no-new-privileges:true \
    --log-driver json-file --log-opt max-size=10m --log-opt max-file=3 \
    -p 80:80 -p 443:443 -p 443:443/udp \
    -v /etc/ferrodock/traefik:/etc/traefik \
    traefik:v3.8.0 --configFile=/etc/traefik/traefik.yml
