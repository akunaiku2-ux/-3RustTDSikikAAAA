# shellcheck shell=bash
# Native entries a TG Cloud APK may contain, per ABI, in sorted order. Compose 1.9+ ships a
# small androidx.graphics.path JNI library; anything else is a build regression.
expected_native_libs() {
    case $1 in
        arm64-v8a) printf '%s\n' lib/arm64-v8a/libandroidx.graphics.path.so \
                       lib/arm64-v8a/libjnidispatch.so lib/arm64-v8a/libtg_core.so ;;
        x86_64) printf '%s\n' lib/x86_64/libandroidx.graphics.path.so \
                      lib/x86_64/libjnidispatch.so lib/x86_64/libtg_core.so ;;
        *) echo "Unsupported ABI: $1" >&2; return 2 ;;
    esac
}
