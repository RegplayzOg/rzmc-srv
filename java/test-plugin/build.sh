#!/bin/sh
set -e
here="$(cd "$(dirname "$0")" && pwd)"
api="$here/../../.cache/paper-api"
cp=""
for j in "$api"/paper-api-*.jar "$api"/libs/*.jar; do
  cp="$cp$(cygpath -m "$j");"
done
out="$here/build"
rm -rf "$out"
mkdir -p "$out/classes"
jdk="${JAVA_HOME:-/c/Program Files/Java/jdk-26.0.1}"
"$jdk/bin/javac" -nowarn -proc:none -cp "$cp" -d "$(cygpath -m "$out/classes")" $(find "$here/src" -name '*.java' | while read f; do cygpath -m "$f"; done)
cp "$here/plugin.yml" "$out/classes/plugin.yml"
"$jdk/bin/jar" --create --file "$(cygpath -m "$out/RzTest.jar")" -C "$(cygpath -m "$out/classes")" .
echo "$out/RzTest.jar"
