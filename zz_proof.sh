set -x; mkdir -p out; export CARGO_TARGET_DIR=$PWD/target
rustup component add rustfmt clippy >/dev/null 2>&1; rustup target add wasm32-unknown-unknown >/dev/null 2>&1
cargo fmt --all -- --check > out/fmt.txt 2>&1; echo "fmt exit $?" >> out/summary.txt
(cargo test -p texturecraft-ui-egui --test it > out/ui-it.txt 2>&1; echo "ui-it exit $?" >> out/summary.txt)
(cargo test -p texturecraft-engine --test it > out/eng-it.txt 2>&1; echo "eng-it exit $?" >> out/summary.txt)
(cargo clippy -p texturecraft-engine -p texturecraft-ui-egui --all-targets > out/clippy.txt 2>&1; echo "clippy exit $?" >> out/summary.txt)
(cargo xtask wasm > out/wasm.txt 2>&1; echo "wasm exit $?" >> out/summary.txt)
sed -i 's/\x1b\[[0-9;]*m//g' out/*.txt
for f in out/ui-it.txt out/eng-it.txt; do echo "== $f" >> out/summary.txt; grep -h "FAILED\|test result\|^error" $f | head -40 >> out/summary.txt; done
echo "== clippy warnings at" >> out/summary.txt; grep -h -A1 "^warning\|^error" out/clippy.txt | grep -- "-->" | sort | uniq -c >> out/summary.txt
