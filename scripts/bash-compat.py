"""Compare small deterministic scripts against a clean local GNU Bash.

All programs are checked-in literals. Each shell runs in a new directory with
no startup files, inherited functions, history, model profile or network need.
"""
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile

WEFT = runpy.run_path(str(Path(__file__).with_name("pty-test.py")))["EXE"]
BASH = shutil.which("bash", path="/usr/bin:/bin")
ARGS = ("two words", "", "--version", "literal *", "$var")
CASES = {
    "positional arguments": r'''printf '<%s>\n' "$0" "$#" "$@"''',
    "shift and slices": r'''shift; printf '%s\n' "${@:2:2}"''',
    "unset versus empty": r'''v=; printf '%s\n' "${v-default}" "${v:-other}" "${unset:=fallback}" "$unset"''',
    "word splitting": r'''IFS=:; words="a::b:c"; printf '[%s]\n' $words''',
    "pathname expansion": r'''printf '%s\n' sample/*.txt sample/?.txt''',
    "brace expansion": r'''printf '%s\n' p{a,b}{1,2} {03..01}''',
    "substitution": r'''x=$(printf 'alpha\nbeta\n\n'); printf '<%s>\n' "$x"''',
    "arithmetic": r'''n=0; for ((i=1; i<=4; i++)); do ((n+=i*i)); done; echo "$n"''',
    "indexed array": r'''a=("first word" "" last); a[4]=final; printf '%s\n' "${#a[@]}" "${a[@]}"''',
    "associative array": r'''declare -A h; h[red]=apple; h[green]='lime pie'; printf '%s\n' "${h[green]}" "${h[red]}"''',
    "dynamic local scope": r'''x=top; g(){ echo "$x"; }; f(){ local x=inner; g; }; f; g''',
    "subshell state": r'''v=outer; (v=inner; cd sample; echo "$v" *.txt); echo "$v" sample/*.txt''',
    "regex captures": r'''s=abc-123; [[ $s =~ ^([a-z]+)-([0-9]+)$ ]] && echo "${BASH_REMATCH[2]}"''',
    "case patterns": r'''for x in aa b9 zz; do case $x in a*) echo a;; ?[0-9]) echo digit;; *) echo other;; esac; done''',
    "function return": r'''f(){ return 13; }; f; echo "$?"; f''',
    "pipeline status": r'''false | true | false; echo "${PIPESTATUS[@]}"''',
    "pipefail": r'''set -o pipefail; false | true; echo "$?"; true | false''',
    "here string": r'''IFS=: read -r a b <<< 'one:two three'; printf '%s\n' "$b" "$a"''',
    "here document": """x=expanded
cat <<'END'
literal $x
END
cat <<END
value $x
END
""",
    "descriptor order": r'''{ echo out; echo err >&2; } >result 2>&1; cat result; echo diagnostic >&2''',
    "literal slash controls": r'''printf '%s\n' '/ask echo' '/plan cancel' '/around 3' ''',
    "loop and read": r'''while IFS= read -r row; do printf '[%s]\n' "$row"; done <rows''',
    "sourced definitions": r'''. ./functions; say "ok now"''',
    "tab stripped heredoc": "v=value\ncat <<-EOF\n\t$v\n\tEOF\n",
    "quoted heredoc tabs": "cat <<-'EOF'\n\t$HOME literal\n\tEOF\n",
    "herestring whitespace": r'''read -r line <<< 'one\ two'; printf '[%s]\n' "$line"''',
    "process substitution": r'''cat <(printf ab) <(printf cd)''',
    "nested command substitution": r'''printf '<%s>\n' "$(printf '%s' "$(printf 'a  b\n')")"''',
    "subshell isolation": r'''a=x; (a=y; echo "$a"); echo "$a"''',
    "associative key spaces": r'''declare -A a; a["key k"]="a b"; echo "${a[key k]}" "${#a[@]}"''',
    "array slice": r'''a=(first 'two words' third fourth); printf '<%s>\n' "${a[@]:1:2}"''',
    "array element length": r'''a=(first 'two words' third); echo "${#a[1]}" "${#a[@]}"''',
    "array append": r'''a=(a b); a+=('c d' e); printf '%s\n' "${a[@]}"''',
    "parameter assign and alternate": r'''x=''; echo "${x:-def}" "${x:=set}" "${x:+yes}" "$x"''',
    "parameter prefix": r'''x=a/b/c; echo "${x#*/}" "${x##*/}"''',
    "parameter suffix": r'''x=a/b/c; echo "${x%/*}" "${x%%/*}"''',
    "parameter substitution": r'''x=abba; echo "${x/a/b}" "${x//b/a}" "${#x}"''',
    "parameter indirect": r'''a=word; b=a; printf '%s\n' "${!b}"''',
    "IFS read": r'''IFS=: read -r a b c <<< '1:2:3:4'; printf '[%s]\n' "$a" "$b" "$c"''',
    "raw line": r'''IFS= read -r a <<< '  space\y '; printf '<%s>\n' "$a"''',
    "mapfile": r'''mapfile -t a < rows; printf '%s\n' "${#a[@]}" "${a[@]}"''',
    "readarray": r'''readarray -t -n 1 a < rows; printf '<%s>\n' "${a[@]}"''',
    "getopts": r'''set -- -x -y "two words" last; while getopts xy: opt; do echo "$opt:${OPTARG-}"; done; echo "$OPTIND"''',
    "return trap": r'''f(){ trap 'echo returning' RETURN; echo body; }; f''',
    "error trap": r'''trap 'echo "err $?"' ERR; false; echo after''',
    "strict pipeline": r'''set -euo pipefail; echo "${missing-ok}"; false | true; echo unreachable''',
    "nullglob": r'''shopt -s nullglob; files=(sample/*.absent); echo "${#files[@]}"''',
    "globstar": r'''shopt -s globstar; printf '%s\n' **/*.txt''',
    "extglob": r'''shopt -s extglob
printf '%s\n' sample/@(a|b).txt''',
    "cd back": r'''base=$PWD; cd sample; [[ $OLDPWD == "$base" ]] && echo old; cd - >/dev/null; [[ $PWD == "$base" ]] && echo home''',
    "directory stack": r'''base=$PWD; pushd sample >/dev/null; echo "${PWD##*/}"; popd >/dev/null; [[ $PWD == "$base" ]] && echo home''',
    "wait job spec": r'''(exit 9) & wait %1; echo "status=$?"''',
    "wait all": r'''(exit 8) & (exit 7) & wait; echo "status=$?"''',
    "background wait": r'''(exit 9) & pid=$!; wait "$pid"; echo "status=$?"''',
    "arithmetic evaluation": r'''i=2; (( i *= 3 )); echo "$i $((i << 1))"; (( i == 7 ))''',
    "arithmetic status": r'''i=0; (( i++ )); echo "$?:$i"; (( ++i )); echo "$?:$i"''',
    "nested functions": r'''f(){ local x="a $1"; g; }; g(){ printf '[%s]\n' "$x"; }; f b''',
    "conditional short circuit": r'''false && echo no; true || echo no; ! false; echo "$?"''',
    "arithmetic precedence": r'''echo $((1+2*3)) $((2**5)) $((9%4))''',
    "exit trap": r'''trap 'printf "exit %s\n" "$?"' EXIT; exit 7''',
}


def run(shell, program, mode):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / "sample").mkdir()
        for name in ["a.txt", "a b.txt", "b.txt", ".hidden.txt"]:
            (root / "sample" / name).touch()
        (root / "rows").write_text("  first  \nsecond\\word\n")
        (root / "functions").write_text('say(){ printf "called <%s>\\n" "$1"; }\n')
        invocation = [shell, "--noprofile", "--norc"]
        if shell == WEFT:
            invocation.append("--offline")
        stdin = b""
        if mode == "command":
            invocation.extend(["-c", program, "fixture", *ARGS])
        elif mode == "script":
            (root / "fixture").write_text(program + "\n")
            invocation.extend(["./fixture", *ARGS])
        else:
            invocation.extend(["-s", "--", *ARGS])
            stdin = (program + "\n").encode()
        child = subprocess.run(invocation, cwd=root, input=stdin, capture_output=True,
                               env=dict(PATH="/usr/bin:/bin", HOME=directory, LC_ALL="C"),
                               timeout=5, check=False)
        result = root / "result"
        return (child.returncode, child.stdout, child.stderr,
                result.read_bytes() if result.exists() else None)


# Pin both sides of each known Brush difference. Any other result is a
# regression, including a changed reference. Strict mode requires parity.
KNOWN = {
    "return trap": ((0, b"body\nreturning\n", b"", None),
                    (0, b"body\n", b"", None)),
    "background wait": ((0, b"status=9\n", b"", None),
                        (0, b"status=99\n",
                         b"error: wait: not yet implemented: wait with process IDs\n", None)),
}


def main():
    if not BASH:
        print("SKIP   no reference Bash in /usr/bin or /bin")
        return
    failed = []
    known = 0
    cases = [(label, code, "command") for label, code in CASES.items()]
    cases += [
        ("script arguments", CASES["positional arguments"], "script"),
        ("stdin arguments", r'''printf '<%s>\n' "$#" "$@"''', "stdin"),
    ]
    for label, code, mode in cases:
        expected = run(BASH, code, mode)
        observed = run(WEFT, code, mode)
        if (expected, observed) == KNOWN.get(label) and "--strict" not in sys.argv[1:]:
            print(f"KNOWN  {label} differs with embedded Brush (docs/testing.md)")
            known += 1
        elif expected != observed or label in KNOWN:
            print(f"DIFF   {label}\n  Bash {expected!r}\n  Weft {observed!r}")
            failed.append(label)
    if failed:
        raise SystemExit(f"{len(failed)} of {len(cases)} Bash comparisons differed")
    print(f"PASS   {len(cases) - known} Bash comparisons with {BASH} · {known} known differences")


if __name__ == "__main__":
    main()
