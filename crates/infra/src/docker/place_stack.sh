set -eu
cd /stack
manifest=.ferrodock.files

placed() {
    [ -f "$1/$manifest" ] && grep -Fxq -- "$2" "$1/$manifest"
}

exists() {
    [ -e "$1" ] || [ -L "$1" ]
}

refuse_planted_links() {
    walked=
    rest=$2
    while [ -n "$rest" ]; do
        part=${rest%%/*}
        case "$rest" in
            */*) rest=${rest#*/} ;;
            *) rest= ;;
        esac
        walked=${walked:+$walked/}$part
        if [ -L "$1/$walked" ] && ! exists "compose.next/$walked" && ! placed "$1" "$walked"; then
            exit 3
        fi
    done
}

carry_children() {
    for child in "$1/$2"* "$1/$2".[!.]*; do
        carry "$1" "${child#"$1"/}"
    done
}

carry() {
    case "$2" in
        .git | .ferrodock.*) return 0 ;;
    esac
    if ! exists "$1/$2"; then
        return 0
    fi
    if ! exists "compose/$2" && ! placed "$1" "$2"; then
        mkdir -p "$(dirname "compose/$2")"
        mv "$1/$2" "compose/$2"
        return 0
    fi
    if [ ! -d "$1/$2" ] || [ -L "$1/$2" ] || [ -L "compose/$2" ]; then
        return 0
    fi
    if [ -d "compose/$2" ]; then
        chown "$(stat -c %u:%g "$1/$2")" "compose/$2"
        chmod "$(stat -c %a "$1/$2")" "compose/$2"
    elif exists "compose/$2"; then
        return 0
    fi
    carry_children "$1" "$2/"
}

keep() {
    if [ -n "$KEPT" ] && [ -d "$1/$KEPT" ] && [ -d "compose/$KEPT" ]; then
        rm -rf "compose/$KEPT"
        mv "$1/$KEPT" "compose/$KEPT"
    fi
}

if [ "$TRUSTED" != true ]; then
    for source in compose compose.failed.* compose.previous; do
        if [ -d "$source" ]; then
            for path in "$@"; do
                refuse_planted_links "$source" "$path"
            done
        fi
    done
fi

if exists compose; then
    if exists compose.previous; then
        mv compose "compose.failed.$(date +%s)"
    else
        mv compose compose.previous
    fi
fi
mv compose.next compose

for source in compose.failed.* compose.previous; do
    if [ -d "$source" ]; then
        keep "$source"
        for path in "$@"; do
            if [ -n "$path" ]; then
                carry "$source" "$path"
            else
                carry_children "$source" ""
            fi
        done
    fi
done
rm -rf compose.failed.*
