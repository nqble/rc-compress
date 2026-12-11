#!/bin/sh
# Removes the `compresso` and `rc-compress` commands made by postinst.sh (made again when the
# package is upgraded)
for command in /usr/bin/compresso /usr/bin/rc-compress; do
  if [ -L "$command" ]; then
    rm -f "$command"
  fi
done
