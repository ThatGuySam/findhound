_findhound() {
    local line=${COMP_LINE:0:COMP_POINT} option strip=
    local -a words
    # Readline treats ':' as a break by default. Reassemble the query but
    # replace only the fragment after the colon in that configuration.
    read -r -a words <<< "${line//[\"\']/}"
    [[ $line == *[[:space:]] ]] && words+=("")
    if [[ $COMP_WORDBREAKS == *:* && ${words[-1]} == *:* ]]; then
        strip=audit:
    fi
    COMPREPLY=()
    while IFS= read -r option; do
        COMPREPLY+=("${option#"$strip"}")
    done < <("${COMP_WORDS[0]}" complete "${words[@]:1}")
}
complete -F _findhound findhound findhound-dev finder
