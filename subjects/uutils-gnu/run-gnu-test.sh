#!/bin/bash
# Run ONE GNU coreutils test (e.g. sort/sort-month.sh) with the program in BIN first on PATH.
# Usage: run-gnu-test.sh TEST BIN.  Exit status is the test's own: 0 pass, 1 fail, 77 skip, 99 hard error
# (assay counts 77 and 99 as failures, so a skipped test never reaches the stand-ins).
#
# Env:
#   GNU_SRC          GNU coreutils 9.12 source tree, configured and built (`make`), with the uutils
#                    patches from $UUTILS_SRC/util/gnu-patches applied. Only src/getlimits, lib/config.h,
#                    the Makefile (for the list of built programs) and tests/ are used.
#   UUTILS_LOCPATH   optional: folder of locales compiled with localedef, for systems without them
#                    (see subjects/README.md). Passed to the tests as LOCPATH.
#
# This mirrors the TESTS_ENVIRONMENT of GNU's Makefile (with RUN_EXPENSIVE_TESTS and
# RUN_VERY_EXPENSIVE_TESTS on, as uutils CI does), except for PATH: BIN (the program under test) first,
# then a folder holding only GNU's getlimits helper, then the system. Every utility other than the one
# under test comes from the system. No test file is modified.
set -u
: "${GNU_SRC:?set GNU_SRC to the built GNU coreutils 9.12 tree}"
GNU=$(cd "$GNU_SRC" && pwd)
t=$1; bin=$(cd "$2" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/gnu-test.XXXXXX") || exit 99
trap 'chmod -R u+rwx "$work" 2>/dev/null; rm -rf "$work"' EXIT
mkdir "$work/src" && ln -s "$GNU/src/getlimits" "$work/src/getlimits"
mkdir -p "$work/$(dirname "tests/$t")"; cd "$work" || exit 99
built_programs=$(sed -n 's/^built_programs = //p' "$GNU/Makefile")
tst=tests/$t
env -i HOME="$work" LANG=C LC_ALL= TERM=dumb \
  PATH="$bin:$work/src:/usr/local/bin:/usr/bin:/bin" \
  TMPDIR=/tmp RUN_EXPENSIVE_TESTS=yes RUN_VERY_EXPENSIVE_TESTS=yes VERSION=9.12 \
  ${UUTILS_LOCPATH:+LOCPATH="$UUTILS_LOCPATH"} LOCALE_FR=fr_FR LOCALE_FR_UTF8=fr_FR.UTF-8 \
  abs_top_builddir="$GNU" abs_top_srcdir="$GNU" abs_srcdir="$GNU" \
  built_programs="$built_programs" fail=0 host_os=linux-gnu \
  srcdir="$GNU" top_srcdir="$GNU" CONFIG_HEADER="$GNU/lib/config.h" \
  CU_TEST_NAME="$(basename "$GNU"),$(echo "$tst" | sed 's,/,-,g')" \
  CC=gcc AWK=gawk EGREP="grep -E" EXEEXT= MAKE=make PACKAGE_VERSION=9.12 PERL=perl SHELL=/bin/bash \
  bash -c '. "$srcdir/tests/lang-default"; . "$srcdir/tests/envvar-check"
    case $1 in
      *.pl) exec perl -w -I"$srcdir/tests" -MCuSkip -MCoreutils -M"CuTmpdir qw($1)" "$srcdir/$1" ;;
      *)    exec /bin/bash "$srcdir/$1" ;;
    esac' run "$tst" </dev/null
