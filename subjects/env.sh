# Paths for the case studies. Source this before running one: . subjects/env.sh
export ASSAY_HOME=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export SUBJECTS=${SUBJECTS:-$HOME/.cache/assay/subjects}     # where the audited projects are cloned
# dr_wav only: the agent-translated baselines and the toolchain that built them
export BASELINES=${BASELINES:-}
export RUST_TOOLCHAIN=${RUST_TOOLCHAIN:-$(rustc --print sysroot 2>/dev/null)}
