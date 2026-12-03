say() {
    printf '%s=%s\n' "$1" "$2"
}

found() {
    command -v "$1" >/dev/null 2>&1
}

listens_on() {
    ss -Hltn "sport = :$1" 2>/dev/null | grep -q .
}

data_dir=$1

[ ! -r /etc/os-release ] || say os "$(. /etc/os-release && printf '%s' "${PRETTY_NAME:-$ID}")"
say arch "$(uname -m)"
say cpus "$(getconf _NPROCESSORS_ONLN 2>/dev/null)"
say memory_mb "$(awk '/^MemTotal:/ { print int($2 / 1024) }' /proc/meminfo)"
say disk_total_mb "$(df -Pm / | awk 'NR == 2 { print $2 }')"
say disk_free_mb "$(df -Pm / | awk 'NR == 2 { print $4 }')"

if [ "$(id -u)" = 0 ] || sudo -n true 2>/dev/null; then
    say administrator yes
fi
[ ! -f /etc/ferrodock/docker-compose.yml ] || say panel yes
! found docker || say docker yes
if found docker && version=$(docker version --format '{{.Server.Version}}' 2>/dev/null); then
    say docker_version "$version"
    ! docker network inspect ferrodock-network >/dev/null 2>&1 || say network yes
    running=$(docker ps -q --filter label=com.docker.compose.project=ferrodock --filter label=com.docker.compose.service=traefik)
    [ -z "$running" ] || say proxy yes
fi
if [ -w "$data_dir/apps" ] && [ -w /etc/ferrodock/traefik/dynamic ]; then
    say folders yes
fi
if listens_on 80 || listens_on 443; then
    say web_ports_taken yes
fi
exit 0
