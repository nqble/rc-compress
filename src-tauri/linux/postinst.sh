#!/bin/sh
# The `compresso` command (see `src/sys/cli_install.rs`): the command line tool is installed as
# /usr/bin/compresso-cli, as `compresso` would clash with the app on systems that ignore case.
# rc-compress: also linked as `rc-compress` (EXTRA_COMMAND in cli_install.rs); the app itself is
# /usr/bin/compressO, so the names don't clash
ln -sf /usr/bin/compresso-cli /usr/bin/compresso
ln -sf /usr/bin/compresso-cli /usr/bin/rc-compress
