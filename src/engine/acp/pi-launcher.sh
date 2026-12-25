#!/bin/sh
# pi-acp starts this in place of pi, because it cannot pass these options on itself.
exec pi --extension "$OCTOMIND_PI_EXTENSION" --append-system-prompt "$OCTOMIND_PI_INSTRUCTIONS" "$@"
