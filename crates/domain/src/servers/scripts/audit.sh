say() {
    printf '%s=%s\n' "$1" "$2"
}

found() {
    command -v "$1" >/dev/null 2>&1
}

active() {
    systemctl is-active --quiet "$1" 2>/dev/null
}

firewall() {
    if found ufw && ufw status 2>/dev/null | grep -q '^Status: active'; then
        say firewall on
    elif active firewalld; then
        say firewall on
    elif found nft && nft list ruleset 2>/dev/null | grep -q 'hook input.*policy drop'; then
        say firewall on
    elif found iptables && iptables -S INPUT 2>/dev/null | grep -Eq '^-P INPUT (DROP|REJECT)'; then
        say firewall on
    else
        say firewall off
    fi
}

ssh_settings() {
    daemon=$(command -v sshd || echo /usr/sbin/sshd)
    [ -x "$daemon" ] || return 0
    "$daemon" -T 2>/dev/null | while read -r key value; do
        case "$key" in
            permitrootlogin | passwordauthentication | permitemptypasswords) say "$key" "$value" ;;
        esac
    done
}

intrusion_guard() {
    if active fail2ban || active crowdsec || active sshguard; then
        say intrusion_guard on
    else
        say intrusion_guard off
    fi
}

updates() {
    if found apt-get; then
        pending=$(apt-get -s -o Debug::NoLocking=true upgrade 2>/dev/null | grep '^Inst ')
        say updates "$(printf '%s' "$pending" | grep -c '^Inst ')"
        say security_updates "$(printf '%s' "$pending" | grep -ci 'security')"
        if [ "$(apt-config shell v APT::Periodic::Unattended-Upgrade 2>/dev/null)" = "v='1'" ]; then
            say automatic_updates on
        else
            say automatic_updates off
        fi
    elif found dnf; then
        say updates "$(dnf -q check-update 2>/dev/null | grep -c '^[[:alnum:]]')"
        say security_updates "$(dnf -q updateinfo list --security 2>/dev/null | grep -c .)"
        if active dnf-automatic.timer || active dnf-automatic-install.timer; then
            say automatic_updates on
        else
            say automatic_updates off
        fi
    fi
    [ ! -f /var/run/reboot-required ] || say reboot_required yes
}

ports() {
    for protocol in tcp udp; do
        flag=$(printf '%s' "$protocol" | cut -c 1)
        ss -Hln"$flag"p 2>/dev/null | awk -v protocol="$protocol" '{
            address = $4
            process = ""
            if (match($0, /\(\("[^"]+"/)) {
                process = substr($0, RSTART + 3, RLENGTH - 4)
            }
            print "port=" protocol " " address " " process
        }'
    done
}

[ "$(id -u)" != 0 ] || say administrator yes
firewall
ssh_settings
intrusion_guard
updates
ports
exit 0
