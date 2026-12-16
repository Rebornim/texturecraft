set -x; mkdir -p out; export CARGO_TARGET_DIR=$PWD/target
ENG="text::a_setting_that_is_not_a_name_is_refused_not_ignored"
UI="import_resources:: shelf_library:: shelf_second:: svg_menu:: text_settings::"
run() { tag=$1
  (cargo test -p texturecraft-engine --test it -- $ENG > out/$tag-eng-it.txt 2>&1; echo "$tag eng-it exit $?" >> out/summary.txt)
  (cargo test -p texturecraft-ui-egui --test it -- $UI > out/$tag-ui-it.txt 2>&1; echo "$tag ui-it exit $?" >> out/summary.txt)
}
cargo fmt --all -- --check > out/fmt.txt 2>&1; echo "fmt exit $?" >> out/summary.txt
run new
(cargo test -p texturecraft-engine --test session panic_hunt > out/new-panic.txt 2>&1; echo "new panic_hunt exit $?" >> out/summary.txt)
(rustup component add clippy >/dev/null 2>&1; cargo clippy -p texturecraft-engine -p texturecraft-ui-egui --all-targets -- -D warnings > out/clippy.txt 2>&1; echo "clippy exit $?" >> out/summary.txt)
(cargo xtask wasm > out/wasm.txt 2>&1; echo "wasm exit $?" >> out/summary.txt)
# OLD: the source fixes taken back, the new tests kept
git diff HEAD~2 HEAD~1 -- crates ':(exclude,glob)crates/*/tests/**' | git apply -R
git diff --stat > out/old-tree.txt
run old
git checkout -- crates
sed -i 's/\x1b\[[0-9;]*m//g' out/*.txt
for f in out/new-*.txt out/old-*.txt; do echo "== $f" >> out/summary.txt; grep -h "^test .* \(FAILED\|ok\)$\|test result\|^error" $f | head -60 >> out/summary.txt; done
