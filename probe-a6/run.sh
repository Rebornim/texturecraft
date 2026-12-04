# a6 probe: BEFORE and AFTER trees in their own target folders, run alternately three times
set -eu
ROOT=$PWD; mkdir -p out
P=crates/render/tests/zz_probe_hdri-pass.rs
export RUSTFLAGS="--cap-lints=warn"
nproc > out/machine.txt; uname -a >> out/machine.txt; lscpu | grep "Model name" >> out/machine.txt; rustc --version >> out/machine.txt
ENV=$ROOT/../env; mkdir -p $ENV
while read stem md4; do
  curl -sSfL --retry 3 -o $ENV/${stem}_4k.hdr https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/${stem}_4k.hdr
  echo "$md4  $ENV/${stem}_4k.hdr" | md5sum -c - >> out/md5.txt
done <<'MAPS'
venice_sunset a3b4033c7b0cfd19c3e442feabef96db
satara_night 44de37408050dfc685b9d2c610a47ed9
hangar_interior 4da4ade8f69f89ee312f77014298ed3e
MAPS
CARGO_TARGET_DIR=$ROOT/../target-after cargo xtask studio-rigs $ENV three_point_studio > out/rig.log 2>&1
md5sum $ENV/*.hdr >> out/md5.txt
export PROBE_ENV_DIR=$ENV
git worktree add -f ../before $BEFORE
cp $P ../before/$P
build() { ( cd $1 && CARGO_TARGET_DIR=$ROOT/../target-$2 cargo test --release -p texturecraft-render --test zz_probe_hdri-pass --no-run --message-format=json 2>>$ROOT/out/build.log | jq -r 'select(.profile.test == true and .executable != null) | .executable' ) ; }
cp "$(build ../before before)" ../bin-before
cp "$(build . after)" ../bin-after
echo "before $BEFORE" >> out/builds.txt; echo "after $(git rev-parse HEAD^)" >> out/builds.txt
for round in 1 2 3; do
  for v in before after; do
    PROBE_VERSION=$v ../bin-$v --nocapture --test-threads=1 | grep "metric=" | sed "s/^.*metric=/metric=/; s/^/round=$round /" >> out/metrics.txt
  done
done
tail -3 out/metrics.txt
