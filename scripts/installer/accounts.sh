#!/usr/bin/env bash
# Target account boundary; native tools keep account/password lifecycle ownership.
configure_operator() {
    local user_record uid_record group_record gid_record temporary
    user_record=$(getent passwd "$TARGET_USERNAME" || :)
    uid_record=$(getent passwd "$TARGET_UID" || :)
    group_record=$(getent group "$TARGET_USERNAME" || :)
    gid_record=$(getent group "$TARGET_GID" || :)
    # Resolve all collisions before creating or modifying any account/group.
    [[ -z $uid_record || ${uid_record%%:*} == "$TARGET_USERNAME" ]] || return 3
    [[ -z $gid_record || ${gid_record%%:*} == "$TARGET_USERNAME" ]] || return 3
    [[ -z $group_record || $(cut -d: -f3 <<< "$group_record") == "$TARGET_GID" ]] || return 3
    [[ -z $user_record || $(cut -d: -f3-4,6-7 <<< "$user_record") == "$TARGET_UID:$TARGET_GID:$TARGET_HOME:$TARGET_SHELL" ]] || return 3
    [[ ! -L $TARGET_HOME ]] || return 3
    if [[ -e $TARGET_HOME ]]; then
        [[ -d $TARGET_HOME && ! -L $TARGET_HOME && $(stat -c '%u:%g' "$TARGET_HOME") == "$TARGET_UID:$TARGET_GID" ]] || return 3
    fi
    if [[ -z $group_record ]]; then groupadd -g "$TARGET_GID" "$TARGET_USERNAME"; fi
    if [[ -z $user_record ]]; then
        useradd -m -u "$TARGET_UID" -g "$TARGET_USERNAME" -d "$TARGET_HOME" -G wheel -s "$TARGET_SHELL" "$TARGET_USERNAME"
    fi
    [[ $(getent passwd "$TARGET_USERNAME" | cut -d: -f3-4,6-7) == "$TARGET_UID:$TARGET_GID:$TARGET_HOME:$TARGET_SHELL" ]] || return 3
    usermod -aG wheel "$TARGET_USERNAME"
    chmod 0700 "$TARGET_HOME"
    temporary=$(mktemp "$ROOT_STATE/operator-sudoers.XXXXXXXX")
    python3 "$SOURCE/scripts/installer/identity.py" sudoers 10-asyraf-nopasswd > "$temporary"
    visudo -cf "$temporary"
    install -m 0440 "$temporary" "/etc/sudoers.d/10-$TARGET_USERNAME-nopasswd"
    rm -f "$temporary"
}
