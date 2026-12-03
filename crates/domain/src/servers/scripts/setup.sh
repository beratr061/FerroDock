set -eu

user=$1
data_dir=$2

say() {
    printf '%s\n' "$1"
}

found() {
    command -v "$1" >/dev/null 2>&1
}

download() {
    if found curl; then
        curl -fsSL "$1" -o "$2"
    elif found wget; then
        wget -qO "$2" "$1"
    else
        say "curl or wget is needed to download Docker"
        exit 1
    fi
}

install_docker() {
    if found docker; then
        say "Docker is already installed"
        return
    fi
    say "Installing Docker Engine from get.docker.com"
    installer=$(mktemp)
    download https://get.docker.com "$installer"
    sh "$installer"
    rm -f "$installer"
}

start_docker() {
    docker version >/dev/null 2>&1 && return
    systemctl enable --now docker 2>/dev/null || service docker start 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
        docker version >/dev/null 2>&1 && return
        sleep 2
    done
    say "Docker does not respond"
    exit 1
}

allow_docker() {
    [ "$user" != root ] || return 0
    getent group docker >/dev/null || groupadd docker
    usermod -aG docker "$user"
    say "$user may use Docker"
}

prepare_folders() {
    mkdir -p "$data_dir/apps" /etc/ferrodock/traefik/dynamic /etc/ferrodock/traefik/acme
    chmod 700 /etc/ferrodock/traefik/acme
    group=$(id -gn "$user")
    chown "$user:$group" "$data_dir" "$data_dir/apps" /etc/ferrodock/traefik /etc/ferrodock/traefik/dynamic
    chmod 750 "$data_dir"
    say "Folders are ready"
}

if [ -f /etc/ferrodock/docker-compose.yml ]; then
    say "A FerroDock panel runs on this server"
    exit 1
fi
install_docker
start_docker
allow_docker
prepare_folders
