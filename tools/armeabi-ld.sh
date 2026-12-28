#!/bin/sh
# Minimal arm-none-eabi link driver for rustc.
# Some arm-none-eabi distributions do not ship crt0/libnosys, while
# mhgu-forge-rt provides plugin_start itself. Call ld directly and pass
# through rustc's linker arguments.
set -eu
LD="${ARM_LD:-arm-none-eabi-ld}"
args=""
skip_next=0
for a in "$@"; do
    if [ "$skip_next" = 1 ]; then
        skip_next=0
        continue
    fi
    case "$a" in
        -flavor) skip_next=1 ;;
        -nostartfiles|-nostdlib|-nodefaultlibs|-static-libgcc) ;;
        -Wl,*)
            rest=${a#-Wl,}
            old=$IFS; IFS=,
            for p in $rest; do args="$args
$p"; done
            IFS=$old ;;
        *) args="$args
$a" ;;
    esac
done
old=$IFS; IFS='
'
set -- $args
IFS=$old
exec "$LD" "$@"
