complete -c opencode -f
complete -c opencode -n "__fish_is_first_arg" -a "all (for d in /srv/code/*; test -d \$d; and basename \$d; end) serve stop opencode-desktop"
