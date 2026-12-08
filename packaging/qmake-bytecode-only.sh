#!/bin/sh
# Ocelado Hello build helper: make CXX-Qt compile QML to bytecode only.
#
# CXX-Qt always runs qmlcachegen with ahead-of-time compilation to C++.
# That C++ calls Qt's private QML API (QQmlPrivate::AOTCompiledContext,
# AOTLookupValidation),
# so the package requires e.g. libQt6Qml.so.6(Qt_6.12.0_PRIVATE_API): every
# Qt update in Tumbleweed blocks "zypper dup" until the package is rebuilt.
# With --only-bytecode there is no C++ from QML and no private API; Qt runs
# the bytecode (or recompiles the QML if the bytecode is from another Qt).
#
# CXX-Qt finds its tools through qmake -query, and does not let us pass
# options to qmlcachegen, so this creates a qmake wrapper whose
# QT_HOST_LIBEXECS points to a folder where qmlcachegen adds --only-bytecode.
#
#   usage: qmake-bytecode-only.sh REAL_QMAKE DIR    (prints the qmake to use)
set -e
real="$1"
dir="$2"
libexec="$("$real" -query QT_HOST_LIBEXECS)"
[ -x "$libexec/qmlcachegen" ] || { echo "qmlcachegen not found in $libexec" >&2; exit 1; }

mkdir -p "$dir"
for tool in "$libexec"/*; do
    ln -sfn "$tool" "$dir/$(basename "$tool")"
done
rm -f "$dir/qmlcachegen" "$dir/qmake"
# Qt >= 6.12 also writes code that validates the lookups of the AOT code
# (QQmlPrivate::AOTLookupValidation, private API too), even with
# --only-bytecode: --no-aot-validation drops it. Older qmlcachegen do not
# know the option and do not write that code.
extra=""
if "$libexec/qmlcachegen" --help 2>/dev/null | grep -q -- "--no-aot-validation"; then
    extra="--no-aot-validation"
fi
cat > "$dir/qmlcachegen" <<SH
#!/bin/sh
exec "$libexec/qmlcachegen" --only-bytecode $extra "\$@"
SH
cat > "$dir/qmake" <<SH
#!/bin/sh
case "\$1 \$2" in
    "-query QT_HOST_LIBEXECS"|"-query QT_HOST_LIBEXECS/get") echo "$dir"; exit 0 ;;
esac
exec "$real" "\$@"
SH
chmod 0755 "$dir/qmlcachegen" "$dir/qmake"
echo "$dir/qmake"
